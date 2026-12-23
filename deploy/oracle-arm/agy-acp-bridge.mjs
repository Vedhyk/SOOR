#!/usr/bin/env node
/**
 * SOOR v1.0.0 Standalone `agy acp` WebSocket + HTTP JSON-RPC Bridge.
 *
 * Uses Google Antigravity CLI's official Agent Client Protocol
 * (`agy acp --stdio --process-per-session --sandbox`) with zero npm dependencies.
 * Designed for always-on Linux ARM64 hosts (e.g., Oracle Cloud Always Free) so
 * iOS (including unsigned IPA) and Android APK clients share desktop `agy` parity
 * without requiring a personal computer to pair.
 *
 * Usage:
 *   AGY_ACP_TOKEN=<secret> node deploy/oracle-arm/agy-acp-bridge.mjs [--port 8787] [--host 127.0.0.1] [--agy /path/to/agy] [--allowed-root /path] [--sandbox]
 *   node deploy/oracle-arm/agy-acp-bridge.mjs --selftest [--agy /path/to/agy]
 */
import { spawn } from "node:child_process";
import crypto from "node:crypto";
import http from "node:http";
import path from "node:path";
import readline from "node:readline";
import { pathToFileURL } from "node:url";

const DEFAULT_PORT = 8787;
const DEFAULT_HOST = "127.0.0.1";
const WS_GUID = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";
const LOOPBACK_HOSTS = new Set(["127.0.0.1", "localhost", "::1"]);

function parseArgs(argv) {
  const opts = {
    port: Number(process.env.AGY_ACP_PORT || DEFAULT_PORT),
    host: process.env.AGY_ACP_HOST || DEFAULT_HOST,
    agyBin: process.env.AGY_BIN || "agy",
    token: process.env.AGY_ACP_TOKEN || "",
    allowedRoot: process.env.AGY_ACP_ALLOWED_ROOT || "",
    sandbox: false,
    selftest: false,
  };
  for (let i = 0; i < argv.length; i += 1) {
    const arg = argv[i];
    if (arg === "--selftest") opts.selftest = true;
    else if (arg === "--sandbox") opts.sandbox = true;
    else if (arg === "--port" && argv[i + 1]) opts.port = Number(argv[++i]);
    else if (arg === "--host" && argv[i + 1]) opts.host = argv[++i];
    else if (arg === "--agy" && argv[i + 1]) opts.agyBin = argv[++i];
    else if (arg === "--token" && argv[i + 1]) opts.token = argv[++i];
    else if (arg === "--allowed-root" && argv[i + 1]) opts.allowedRoot = argv[++i];
  }
  return opts;
}

function isCwdAllowed(requestedCwd, allowedRoot) {
  if (!allowedRoot) return true;
  if (typeof requestedCwd !== "string" || !requestedCwd) return false;
  const root = path.resolve(allowedRoot);
  const target = path.resolve(requestedCwd);
  return target === root || target.startsWith(root + path.sep);
}

/** Spawns a persistent `agy acp` child speaking newline-delimited JSON-RPC. */
export function createAcpProcess({ agyBin = "agy", sandbox = false, cwd = process.cwd() } = {}) {
  const args = ["acp", "--stdio", "--process-per-session"];
  if (sandbox) args.push("--sandbox");

  const child = spawn(agyBin, args, {
    cwd,
    stdio: ["pipe", "pipe", "pipe"],
    env: process.env,
  });

  const pending = new Map();
  const listeners = new Set();
  const stderrLines = [];
  let closed = false;

  const rl = readline.createInterface({ input: child.stdout });
  rl.on("line", (line) => {
    const trimmed = line.trim();
    if (!trimmed) return;
    let msg;
    try {
      msg = JSON.parse(trimmed);
    } catch {
      return;
    }
    if (msg && Object.hasOwn(msg, "id") && pending.has(msg.id)) {
      const entry = pending.get(msg.id);
      pending.delete(msg.id);
      clearTimeout(entry.timer);
      entry.resolve(msg);
      return;
    }
    for (const cb of listeners) cb(msg);
  });

  const errRl = readline.createInterface({ input: child.stderr });
  errRl.on("line", (line) => {
    stderrLines.push(line);
    if (stderrLines.length > 50) stderrLines.shift();
  });

  function failAll(reason) {
    if (closed) return;
    closed = true;
    for (const [, entry] of pending) {
      clearTimeout(entry.timer);
      entry.reject(new Error(reason));
    }
    pending.clear();
  }

  child.on("exit", (code, signal) => failAll(`agy acp exited (code=${code}, signal=${signal})`));
  child.on("error", (err) => failAll(`agy acp spawn error: ${err.message}`));

  function sendRaw(obj) {
    if (closed || child.stdin.destroyed) {
      throw new Error("agy acp process is not running");
    }
    child.stdin.write(`${JSON.stringify(obj)}\n`);
  }

  function request(obj, timeoutMs = 60_000) {
    return new Promise((resolve, reject) => {
      if (closed) {
        reject(new Error("agy acp process is closed"));
        return;
      }
      const id = obj.id ?? crypto.randomUUID();
      const timer = setTimeout(() => {
        pending.delete(id);
        reject(new Error(`ACP request timeout after ${timeoutMs}ms (method=${obj.method})`));
      }, timeoutMs);
      pending.set(id, { resolve, reject, timer });
      try {
        sendRaw({ ...obj, id });
      } catch (err) {
        clearTimeout(timer);
        pending.delete(id);
        reject(err);
      }
    });
  }

  function onMessage(cb) {
    listeners.add(cb);
    return () => listeners.delete(cb);
  }

  function close() {
    failAll("bridge closing");
    rl.close();
    errRl.close();
    if (!child.killed) child.kill("SIGTERM");
  }

  return {
    sendRaw,
    request,
    onMessage,
    close,
    get isClosed() { return closed; },
    get stderrTail() { return stderrLines.slice(-10); },
  };
}

/** RFC 6455 text frame encoder (server -> client, unmasked). */
function encodeWsTextFrame(text) {
  const payload = Buffer.from(text, "utf8");
  const len = payload.length;
  let header;
  if (len < 126) {
    header = Buffer.alloc(2);
    header[0] = 0x81;
    header[1] = len;
  } else if (len < 65536) {
    header = Buffer.alloc(4);
    header[0] = 0x81;
    header[1] = 126;
    header.writeUInt16BE(len, 2);
  } else {
    header = Buffer.alloc(10);
    header[0] = 0x81;
    header[1] = 127;
    header.writeBigUInt64BE(BigInt(len), 2);
  }
  return Buffer.concat([header, payload]);
}

/** RFC 6455 client frame decoder (masked text/ping/close, capped at 2 MiB). */
function attachWsDecoder(socket, onText, onClose) {
  const MAX_FRAME = 2 * 1024 * 1024;
  let buf = Buffer.alloc(0);
  socket.on("data", (chunk) => {
    buf = Buffer.concat([buf, chunk]);
    while (buf.length >= 2) {
      const opcode = buf[0] & 0x0f;
      const masked = (buf[1] & 0x80) !== 0;
      let payloadLen = buf[1] & 0x7f;
      let offset = 2;
      if (payloadLen === 126) {
        if (buf.length < 4) return;
        payloadLen = buf.readUInt16BE(2);
        offset = 4;
      } else if (payloadLen === 127) {
        if (buf.length < 10) return;
        payloadLen = Number(buf.readBigUInt64BE(2));
        offset = 10;
      }
      if (payloadLen > MAX_FRAME) {
        socket.end();
        onClose();
        return;
      }
      const maskOffset = offset;
      if (masked) offset += 4;
      if (buf.length < offset + payloadLen) return;

      const payload = Buffer.from(buf.subarray(offset, offset + payloadLen));
      if (masked) {
        const mask = buf.subarray(maskOffset, maskOffset + 4);
        for (let i = 0; i < payload.length; i += 1) payload[i] ^= mask[i & 3];
      }
      buf = buf.subarray(offset + payloadLen);

      if (opcode === 0x08) {
        socket.end();
        onClose();
        return;
      }
      if (opcode === 0x09) {
        socket.write(Buffer.concat([Buffer.from([0x8a, payload.length]), payload]));
        continue;
      }
      if (opcode === 0x01) {
        onText(payload.toString("utf8"));
      }
    }
  });
  socket.on("close", onClose);
  socket.on("error", onClose);
}

function isAuthorized(req, urlObj, expectedToken) {
  if (!expectedToken) return true;
  const authHeader = req.headers.authorization || "";
  if (authHeader.startsWith("Bearer ")) {
    const provided = authHeader.slice(7).trim();
    return provided.length === expectedToken.length &&
      crypto.timingSafeEqual(Buffer.from(provided), Buffer.from(expectedToken));
  }
  const queryToken = urlObj.searchParams.get("token") || "";
  return queryToken.length === expectedToken.length &&
    crypto.timingSafeEqual(Buffer.from(queryToken), Buffer.from(expectedToken));
}

function validateAllowedRoot(msg, allowedRoot) {
  if (!allowedRoot || msg?.method !== "session/new") return null;
  if (!isCwdAllowed(msg.params?.cwd, allowedRoot)) {
    return {
      jsonrpc: "2.0",
      id: msg.id ?? null,
      error: { code: -32602, message: "Requested cwd is outside AGY_ACP_ALLOWED_ROOT" },
    };
  }
  return null;
}

export function startBridgeServer(opts) {
  if (!LOOPBACK_HOSTS.has(opts.host) && !opts.token) {
    throw new Error("Refusing to bind non-loopback host without AGY_ACP_TOKEN");
  }
  const acp = createAcpProcess({ agyBin: opts.agyBin, sandbox: opts.sandbox });

  const server = http.createServer(async (req, res) => {
    const urlObj = new URL(req.url || "/", `http://${req.headers.host || "localhost"}`);
    if (req.method === "GET" && urlObj.pathname === "/health") {
      res.writeHead(200, { "content-type": "application/json" });
      res.end(JSON.stringify({
        ok: !acp.isClosed,
        protocol: "acp-jsonrpc-ws",
        version: "1.0.0",
        sandbox: opts.sandbox,
      }));
      return;
    }
    if (!isAuthorized(req, urlObj, opts.token)) {
      res.writeHead(401, { "content-type": "application/json" });
      res.end(JSON.stringify({ error: "unauthorized" }));
      return;
    }
    if (req.method === "POST" && urlObj.pathname === "/v1/rpc") {
      let body = "";
      for await (const chunk of req) {
        body += chunk;
        if (body.length > 1_048_576) {
          res.writeHead(413, { "content-type": "application/json" });
          res.end(JSON.stringify({ error: "payload too large" }));
          return;
        }
      }
      let msg;
      try {
        msg = JSON.parse(body);
      } catch {
        res.writeHead(400, { "content-type": "application/json" });
        res.end(JSON.stringify({ error: "invalid JSON" }));
        return;
      }
      const rootErr = validateAllowedRoot(msg, opts.allowedRoot);
      if (rootErr) {
        res.writeHead(403, { "content-type": "application/json" });
        res.end(JSON.stringify(rootErr));
        return;
      }
      try {
        const reply = await acp.request(msg);
        res.writeHead(200, { "content-type": "application/json" });
        res.end(JSON.stringify(reply));
      } catch (err) {
        res.writeHead(502, { "content-type": "application/json" });
        res.end(JSON.stringify({ error: err.message }));
      }
      return;
    }
    res.writeHead(404, { "content-type": "application/json" });
    res.end(JSON.stringify({ error: "not found" }));
  });

  server.on("upgrade", (req, socket) => {
    const urlObj = new URL(req.url || "/", `http://${req.headers.host || "localhost"}`);
    if (urlObj.pathname !== "/v1/ws" || !isAuthorized(req, urlObj, opts.token)) {
      socket.write("HTTP/1.1 401 Unauthorized\r\n\r\n");
      socket.destroy();
      return;
    }
    const key = req.headers["sec-websocket-key"];
    if (typeof key !== "string") {
      socket.write("HTTP/1.1 400 Bad Request\r\n\r\n");
      socket.destroy();
      return;
    }
    const accept = crypto.createHash("sha1").update(key + WS_GUID).digest("base64");
    socket.write(
      "HTTP/1.1 101 Switching Protocols\r\n" +
      "Upgrade: websocket\r\n" +
      "Connection: Upgrade\r\n" +
      `Sec-WebSocket-Accept: ${accept}\r\n\r\n`,
    );

    const unsubscribe = acp.onMessage((msg) => {
      if (!socket.destroyed) socket.write(encodeWsTextFrame(JSON.stringify(msg)));
    });
    attachWsDecoder(
      socket,
      async (text) => {
        let msg;
        try {
          msg = JSON.parse(text);
        } catch {
          return;
        }
        const rootErr = validateAllowedRoot(msg, opts.allowedRoot);
        if (rootErr) {
          if (!socket.destroyed) socket.write(encodeWsTextFrame(JSON.stringify(rootErr)));
          return;
        }
        if (Object.hasOwn(msg, "id") && Object.hasOwn(msg, "method")) {
          try {
            const reply = await acp.request(msg);
            if (!socket.destroyed) socket.write(encodeWsTextFrame(JSON.stringify(reply)));
          } catch (err) {
            if (!socket.destroyed) {
              socket.write(encodeWsTextFrame(JSON.stringify({
                jsonrpc: "2.0",
                id: msg.id,
                error: { code: -32603, message: err.message },
              })));
            }
          }
        } else {
          acp.sendRaw(msg);
        }
      },
      () => unsubscribe(),
    );
  });

  return { server, acp };
}

async function runSelftest(opts) {
  const start = Date.now();
  const { server, acp } = startBridgeServer({
    ...opts,
    port: 0,
    host: "127.0.0.1",
    token: "selftest-token",
    sandbox: true,
    allowedRoot: "/tmp",
  });
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  const { port } = server.address();
  const baseUrl = `http://127.0.0.1:${port}`;

  try {
    const health = await fetch(`${baseUrl}/health`).then((r) => r.json());
    if (!health.ok) throw new Error(`health check failed: ${JSON.stringify(health)}`);

    const unauth = await fetch(`${baseUrl}/v1/rpc`, { method: "POST", body: "{}" });
    if (unauth.status !== 401) throw new Error(`expected 401 without token, got ${unauth.status}`);

    const blockedCwd = await fetch(`${baseUrl}/v1/rpc`, {
      method: "POST",
      headers: { "content-type": "application/json", authorization: "Bearer selftest-token" },
      body: JSON.stringify({ jsonrpc: "2.0", id: 9, method: "session/new", params: { cwd: "/etc" } }),
    });
    if (blockedCwd.status !== 403) throw new Error(`expected 403 for disallowed cwd, got ${blockedCwd.status}`);

    const initRes = await fetch(`${baseUrl}/v1/rpc`, {
      method: "POST",
      headers: { "content-type": "application/json", authorization: "Bearer selftest-token" },
      body: JSON.stringify({
        jsonrpc: "2.0",
        id: 1,
        method: "initialize",
        params: {
          protocolVersion: 1,
          clientCapabilities: {},
          clientInfo: { name: "soor-mobile-selftest", version: "1.0.0" },
        },
      }),
    });
    const initJson = await initRes.json();
    if (!initRes.ok || !initJson.result) {
      throw new Error(`ACP initialize failed: HTTP ${initRes.status} ${JSON.stringify(initJson)} stderr=${JSON.stringify(acp.stderrTail)}`);
    }

    const ws = new WebSocket(`ws://127.0.0.1:${port}/v1/ws?token=selftest-token`);
    const wsReply = await new Promise((resolve, reject) => {
      const timer = setTimeout(() => reject(new Error("WebSocket ACP timeout")), 10_000);
      ws.addEventListener("open", () => {
        ws.send(JSON.stringify({
          jsonrpc: "2.0",
          id: 2,
          method: "initialize",
          params: {
            protocolVersion: 1,
            clientCapabilities: {},
            clientInfo: { name: "soor-mobile-ws-selftest", version: "1.0.0" },
          },
        }));
      });
      ws.addEventListener("message", (event) => {
        const data = JSON.parse(String(event.data));
        if (data.id === 2) {
          clearTimeout(timer);
          resolve(data);
        }
      });
      ws.addEventListener("error", (err) => {
        clearTimeout(timer);
        reject(new Error(`WebSocket error: ${err.message || err}`));
      });
    });
    ws.close();

    console.log(JSON.stringify({
      ok: true,
      selftest: "agy-acp-http-ws-v1.0.0",
      elapsedMs: Date.now() - start,
      agentInfo: initJson.result.agentInfo ?? null,
      protocolVersion: initJson.result.protocolVersion ?? null,
      allowedRootEnforced: true,
      wsHandshakeOk: Boolean(wsReply?.result),
    }, null, 2));
  } finally {
    acp.close();
    server.close();
  }
}

if (import.meta.url === pathToFileURL(process.argv[1]).href) {
  const opts = parseArgs(process.argv.slice(2));
  if (opts.selftest) {
    runSelftest(opts).catch((err) => {
      console.error(JSON.stringify({ ok: false, error: err.message }));
      process.exit(1);
    });
  } else {
    const { server, acp } = startBridgeServer(opts);
    server.listen(opts.port, opts.host, () => {
      console.log(`SOOR agy-acp bridge v1.0.0 listening on http://${opts.host}:${opts.port} (ws: /v1/ws, rpc: /v1/rpc)`);
    });
    const shutdown = () => {
      acp.close();
      server.close(() => process.exit(0));
    };
    process.on("SIGINT", shutdown);
    process.on("SIGTERM", shutdown);
  }
}
