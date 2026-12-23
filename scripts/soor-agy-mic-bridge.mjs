#!/usr/bin/env node
/**
 * SOOR Mobile -> AGY CLI Native Microphone Bridge (`ANTIGRAVITY_MIC`).
 *
 * Uses Antigravity CLI's official loopback mic protocol (32 kB/s raw 16 kHz mono
 * 16-bit signed little-endian PCM over TCP 127.0.0.1:<port>) — zero virtual
 * microphone drivers, zero CoreAudio HAL installs, works on macOS/Windows/Linux.
 *
 * Usage:
 *   node scripts/soor-agy-mic-bridge.mjs --relay wss://<worker>/v1/relay?role=desktop&account=<id>&token=<tok> [--port 24713] [--headless-agy] [--agy-bin /path/to/agy]
 *   node scripts/soor-agy-mic-bridge.mjs --selftest
 */
import { spawn } from "node:child_process";
import { readFileSync } from "node:fs";
import net from "node:net";
import path from "node:path";
import readline from "node:readline";
import { fileURLToPath, pathToFileURL } from "node:url";

const SCRIPT_DIR = path.dirname(fileURLToPath(import.meta.url));

const SAMPLE_RATE = 16_000;
const BYTES_PER_SAMPLE = 2; // s16le mono
const BYTES_PER_SEC = SAMPLE_RATE * BYTES_PER_SAMPLE; // 32,000 B/s
const MAX_BUFFER_BYTES = BYTES_PER_SEC * 4; // cap at 4s to prevent unbounded growth
const RECONNECT_BASE_MS = 1_000;
const RECONNECT_MAX_MS = 30_000;
const DRAFT_RESTART_MS = 1_500;
const DRAFT_SIGNIN_RETRY_MS = 30_000;

/**
 * Exponential backoff with jitter (1s -> 2s -> 4s -> ... -> 30s cap) so
 * concurrent beta clients don't thundering-herd the Cloudflare Worker.
 */
export function nextReconnectDelayMs(attempt, random = Math.random) {
  const exp = Math.min(RECONNECT_MAX_MS, RECONNECT_BASE_MS * 2 ** Math.max(0, attempt));
  const jitter = Math.floor(random() * Math.min(1_000, exp * 0.25));
  return Math.min(RECONNECT_MAX_MS, exp + jitter);
}

function parseArgs(argv) {
  const opts = {
    port: 24713,
    host: "127.0.0.1",
    relay: null,
    soorDraft: null,
    headlessAgy: false,
    agyBin: null,
    pythonBin: process.env.PYTHON || "python3",
    selftest: false,
  };
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === "--selftest") opts.selftest = true;
    else if (arg === "--headless-agy") opts.headlessAgy = true;
    else if (arg === "--port" && argv[i + 1]) opts.port = Number(argv[++i]);
    else if (arg === "--relay" && argv[i + 1]) opts.relay = argv[++i];
    else if (arg === "--relay-file" && argv[i + 1]) {
      // Keep pairing credentials out of process arguments and child environments.
      const value = readFileSync(argv[++i], "utf8").trim();
      if (!URL.canParse(value) || !value.startsWith("wss://") ||
          new URL(value).searchParams.get("role") !== "desktop") {
        throw new Error("Expected a desktop WSS pairing URL in the relay file");
      }
      opts.relay = value;
    }
    else if (arg === "--soor-draft" && argv[i + 1]) opts.soorDraft = argv[++i];
    else if (arg === "--agy-bin" && argv[i + 1]) opts.agyBin = argv[++i];
    else if (arg === "--python" && argv[i + 1]) opts.pythonBin = argv[++i];
  }
  return opts;
}

/**
 * Starts a loopback TCP server matching `ANTIGRAVITY_MIC=127.0.0.1:<port>`.
 * Any connected `agy` CLI receives raw 16 kHz s16le mono PCM frames pushed via `writePcm`.
 */
export function createMicServer({ host = "127.0.0.1", port = 24713 } = {}) {
  const clients = new Set();
  let pending = [];
  let pendingBytes = 0;

  const server = net.createServer((socket) => {
    socket.setNoDelay(true);
    clients.add(socket);

    // Flush any audio buffered while `agy` was connecting.
    for (const chunk of pending) {
      if (!socket.destroyed) socket.write(chunk);
    }
    pending = [];
    pendingBytes = 0;

    socket.on("close", () => clients.delete(socket));
    socket.on("error", () => clients.delete(socket));
  });

  function writePcm(chunk) {
    if (!chunk || chunk.length === 0) return;
    if (clients.size === 0) {
      pending.push(chunk);
      pendingBytes += chunk.length;
      while (pendingBytes > MAX_BUFFER_BYTES && pending.length > 0) {
        const dropped = pending.shift();
        pendingBytes -= dropped.length;
      }
      return;
    }
    for (const socket of clients) {
      if (!socket.destroyed) socket.write(chunk);
    }
  }

  function clearBuffer() {
    pending = [];
    pendingBytes = 0;
  }

  return {
    server,
    writePcm,
    clearBuffer,
    clientCount: () => clients.size,
    listen: () =>
      new Promise((resolve, reject) => {
        server.once("error", reject);
        server.listen(port, host, () => {
          server.removeListener("error", reject);
          const addr = server.address();
          resolve(typeof addr === "object" && addr ? addr.port : port);
        });
      }),
    close: () =>
      new Promise((resolve) => {
        for (const s of clients) s.destroy();
        clients.clear();
        server.close(() => resolve());
      }),
  };
}

async function runSelftest() {
  const mic = createMicServer({ port: 0 });
  const boundPort = await mic.listen();

  // Buffer 100 ms of 16 kHz s16le mono PCM (3,200 bytes) before `agy` connects.
  const testFrame = Buffer.alloc(3_200);
  for (let i = 0; i < testFrame.length; i += 2) {
    testFrame.writeInt16LE((i * 13) % 32767, i);
  }
  mic.writePcm(testFrame);

  const received = await new Promise((resolve, reject) => {
    const chunks = [];
    let total = 0;
    const client = net.connect(boundPort, "127.0.0.1");
    client.on("error", reject);
    client.on("data", (buf) => {
      chunks.push(buf);
      total += buf.length;
      if (total >= testFrame.length * 2) {
        client.end();
        resolve(Buffer.concat(chunks));
      }
    });
    // Send a second live frame once connected.
    client.on("connect", () => setTimeout(() => mic.writePcm(testFrame), 20));
  });

  await mic.close();

  const expected = Buffer.concat([testFrame, testFrame]);
  if (!received.equals(expected)) {
    throw new Error(`PCM mismatch: got ${received.length} bytes, expected ${expected.length}`);
  }

  // Verify exponential backoff + jitter stays within [base*2^attempt, 30s].
  const backoffSamples = [0, 1, 2, 5, 10].map((attempt) => {
    const low = nextReconnectDelayMs(attempt, () => 0);
    const high = nextReconnectDelayMs(attempt, () => 0.999);
    const expectedBase = Math.min(RECONNECT_MAX_MS, RECONNECT_BASE_MS * 2 ** attempt);
    if (low !== expectedBase || high < expectedBase || high > RECONNECT_MAX_MS) {
      throw new Error(`Backoff out of bounds for attempt=${attempt}: low=${low}, high=${high}`);
    }
    return { attempt, low, high };
  });

  // Verify headless PTY driver handles 2 consecutive warm turns end-to-end.
  const ptyScript = path.join(SCRIPT_DIR, "soor-agy-pty.py");
  const ptyTurns = await new Promise((resolve, reject) => {
    const child = spawn("python3", [ptyScript, "--mock"], {
      stdio: ["pipe", "pipe", "inherit"],
    });
    const rl = readline.createInterface({ input: child.stdout });
    const events = [];
    let turn = 0;
    const timer = setTimeout(() => {
      child.kill("SIGTERM");
      reject(new Error(`Headless PTY selftest timed out. Events: ${JSON.stringify(events)}`));
    }, 10_000);

    rl.on("line", (line) => {
      events.push(line);
      if (line === "ready") {
        turn += 1;
        if (turn <= 2) {
          child.stdin.write("start\n");
        } else {
          child.stdin.write("cancel\n");
        }
      } else if (line === "recording") {
        setTimeout(() => child.stdin.write("stop\n"), 50);
      }
    });

    child.on("error", (err) => {
      clearTimeout(timer);
      reject(err);
    });
    child.on("exit", (code) => {
      clearTimeout(timer);
      rl.close();
      if (code !== 0) {
        reject(new Error(`Headless PTY selftest exited with code=${code}. Events: ${JSON.stringify(events)}`));
        return;
      }
      resolve(events);
    });
  });

  const finals = ptyTurns
    .filter((l) => l.startsWith('"'))
    .map((l) => JSON.parse(l));
  if (finals.length !== 2 || finals[0] !== "ខ្មែរ SOOR ស្ត្រី" || finals[1] !== "Hello SOOR ២") {
    throw new Error(`Unexpected headless PTY finals: ${JSON.stringify(finals)}`);
  }

  console.log(
    JSON.stringify({
      ok: true,
      selftest: "antigravity-mic-tcp+headless-pty",
      port: boundPort,
      bytesVerified: received.length,
      expectedBytesPerSec: BYTES_PER_SEC,
      backoffSamples,
      headlessPtyFinals: finals,
    }),
  );
}

async function runBridge({ host, port, relay, soorDraft, headlessAgy, agyBin, pythonBin }) {
  if (!relay) {
    console.error("Missing --relay wss://<worker>/v1/relay?role=desktop&account=<id>&token=<tok>");
    process.exit(1);
  }
  if (typeof WebSocket !== "function") {
    console.error("Node 22+ (global WebSocket) is required.");
    process.exit(1);
  }

  const draftEnabled = Boolean(soorDraft || headlessAgy);
  const mic = createMicServer({ host, port });
  const boundPort = await mic.listen();
  const micAddr = `${host}:${boundPort}`;
  console.log(`ANTIGRAVITY_MIC=${micAddr} listening (32 kB/s s16le mono PCM)`);
  if (headlessAgy) {
    console.log("Mode: --headless-agy (warm PTY driver via scripts/soor-agy-pty.py)");
  } else if (!soorDraft) {
    console.log("Launch agy CLI against this mic bridge:");
    console.log(`  bash/zsh:   ANTIGRAVITY_MIC=${micAddr} agy`);
    console.log(`  PowerShell: $env:ANTIGRAVITY_MIC="${micAddr}"; agy`);
  }

  let ws;
  let draftChild = null;
  let draftReady = false;
  let pendingStart = false;
  let reconnectAttempt = 0;
  let reconnectTimer = null;
  let draftRestartTimer = null;
  let shuttingDown = false;

  const sendRelay = (payload) => {
    if (ws && ws.readyState === WebSocket.OPEN) {
      ws.send(JSON.stringify(payload));
    }
  };

  const stopDraft = () => {
    pendingStart = false;
    draftReady = false;
    if (draftChild) {
      try {
        draftChild.kill("SIGTERM");
      } catch {
        // Ignore already-exited child.
      }
      draftChild = null;
    }
  };

  const launchDraft = () => {
    if (!draftEnabled || draftChild || shuttingDown) return;
    draftReady = false;
    let cmd;
    let args;
    if (soorDraft) {
      cmd = soorDraft;
      args = ["--widget"];
    } else {
      cmd = pythonBin;
      args = [path.join(SCRIPT_DIR, "soor-agy-pty.py")];
      if (agyBin) args.push("--agy-bin", agyBin);
    }
    const child = spawn(cmd, args, {
      stdio: ["pipe", "pipe", "inherit"],
      env: { ...process.env, ANTIGRAVITY_MIC: micAddr },
    });
    draftChild = child;

    const rl = readline.createInterface({ input: child.stdout });
    rl.on("line", (line) => {
      if (line === "ready") {
        draftReady = true;
        sendRelay({ type: "status", status: "ready", engine: "agy-cli" });
        if (pendingStart && child.stdin.writable) {
          pendingStart = false;
          child.stdin.write("start\n");
        }
      } else if (line === "signin") {
        sendRelay({ type: "status", status: "signin_required", engine: "agy-cli" });
      } else if (line === "recording") {
        sendRelay({ type: "status", status: "recording", engine: "agy-cli" });
      } else if (line.startsWith("live:")) {
        try {
          const text = JSON.parse(line.slice("live:".length));
          if (typeof text === "string") sendRelay({ type: "live", text });
        } catch {
          // Ignore malformed live line.
        }
      } else if (line.startsWith("\"")) {
        try {
          const text = JSON.parse(line);
          if (typeof text === "string") {
            // Match desktop punctuation spacing without changing Khmer word breaks.
            const final = text.replace(/([\u1780-\u17d3]) +([។៕ៗ])/gu, "$1$2");
            sendRelay({ type: "final", text: final, engine: "agy-cli" });
          }
        } catch {
          // Ignore malformed final line.
        }
      }
    });

    child.on("exit", (code) => {
      rl.close();
      if (draftChild === child) {
        draftChild = null;
        draftReady = false;
      }
      if (!draftEnabled || shuttingDown) return;
      // Avoid a 1.5s hot restart loop when `agy` is missing or needs sign-in (exit code 3).
      const delayMs = code === 3 ? DRAFT_SIGNIN_RETRY_MS : DRAFT_RESTART_MS;
      if (code === 3) {
        console.log(`AGY driver needs sign-in or binary (code=3); backing off ${(delayMs / 1000).toFixed(0)}s`);
      }
      if (draftRestartTimer) clearTimeout(draftRestartTimer);
      draftRestartTimer = setTimeout(() => {
        draftRestartTimer = null;
        launchDraft();
      }, delayMs);
    });
  };

  const connect = () => {
    ws = new WebSocket(relay);
    ws.binaryType = "arraybuffer";

    ws.addEventListener("open", () => {
      reconnectAttempt = 0;
      if (reconnectTimer) {
        clearTimeout(reconnectTimer);
        reconnectTimer = null;
      }
      console.log("Connected to SOOR AGY relay");
      sendRelay({ type: "status", status: "ready", engine: "agy-cli" });
      if (draftEnabled) launchDraft();
    });

    ws.addEventListener("message", (event) => {
      if (typeof event.data === "string") {
        let msg;
        try {
          msg = JSON.parse(event.data);
        } catch {
          return;
        }
        if (msg.type === "start") {
          mic.clearBuffer();
          console.log(`Dictation start (lang=${msg.lang || "km"}) -> ${micAddr}`);
          if (draftEnabled) {
            if (draftChild && draftReady && draftChild.stdin.writable) {
              draftReady = false;
              draftChild.stdin.write("start\n");
            } else {
              pendingStart = true;
              launchDraft();
            }
          }
        } else if (msg.type === "stop") {
          console.log("Dictation stop");
          if (draftChild && draftChild.stdin.writable) {
            draftChild.stdin.write("stop\n");
          } else {
            mic.clearBuffer();
          }
        } else if (msg.type === "cancel") {
          console.log("Dictation cancel");
          mic.clearBuffer();
          if (draftEnabled) stopDraft();
        }
        return;
      }
      // Binary frame: raw 16 kHz s16le mono PCM from mobile keyboard -> agy CLI.
      mic.writePcm(Buffer.from(event.data));
    });

    ws.addEventListener("close", () => {
      if (shuttingDown) return;
      const delayMs = nextReconnectDelayMs(reconnectAttempt++);
      console.log(`Relay disconnected; retrying in ${(delayMs / 1000).toFixed(1)}s (attempt ${reconnectAttempt})...`);
      reconnectTimer = setTimeout(connect, delayMs);
    });

    ws.addEventListener("error", () => {
      // Close handler triggers retry.
    });
  };

  connect();

  const shutdown = async () => {
    shuttingDown = true;
    if (reconnectTimer) {
      clearTimeout(reconnectTimer);
      reconnectTimer = null;
    }
    if (draftRestartTimer) {
      clearTimeout(draftRestartTimer);
      draftRestartTimer = null;
    }
    stopDraft();
    if (ws && ws.readyState === WebSocket.OPEN) ws.close(1000, "shutdown");
    await mic.close();
    process.exit(0);
  };
  process.on("SIGINT", shutdown);
  process.on("SIGTERM", shutdown);
}

const isMain = Boolean(process.argv[1]) && import.meta.url === pathToFileURL(process.argv[1]).href;
if (isMain) {
  const opts = parseArgs(process.argv.slice(2));
  if (opts.selftest) {
    runSelftest().catch((err) => {
      console.error(err);
      process.exit(1);
    });
  } else {
    runBridge(opts).catch((err) => {
      console.error(err);
      process.exit(1);
    });
  }
}
