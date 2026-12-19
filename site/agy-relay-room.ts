import { DurableObject } from "cloudflare:workers";
import {
  isValidAudioFrame,
  parseControlMessage,
  parseRelayRole,
  type RelayControlMessage,
  type RelayRole,
} from "./src/agy-relay-protocol";

/**
 * Stateless per-account WebSocket relay between a user's mobile SOOR keyboard
 * and their desktop SOOR AGY connector. Never persists audio or transcript text.
 * Uses WebSocket hibernation so idle pairs cost next to nothing.
 */
export class AgyRelayRoom extends DurableObject {
  async fetch(request: Request): Promise<Response> {
    if (request.headers.get("Upgrade")?.toLowerCase() !== "websocket") {
      return new Response("Expected Upgrade: websocket", { status: 426 });
    }

    const url = new URL(request.url);
    const role = parseRelayRole(url.searchParams.get("role"));
    if (!role) {
      return new Response("Invalid role", { status: 400 });
    }

    const pair = new WebSocketPair();
    const [client, server] = Object.values(pair);

    // Replace any stale socket with the same role for desktop so only one host owns the room.
    if (role === "desktop") {
      for (const existing of this.ctx.getWebSockets("desktop")) {
        try {
          existing.close(1000, "replaced");
        } catch {
          // Ignore already-closed sockets.
        }
      }
    }

    this.ctx.acceptWebSocket(server, [role]);

    if (role === "mobile") {
      const desktopConnected = this.ctx.getWebSockets("desktop").length > 0;
      this.sendJson(server, {
        type: "status",
        status: desktopConnected ? "ready" : "desktop_offline",
        engine: "agy-cli",
      });
    } else {
      // Notify connected mobile clients that the desktop host is now online.
      this.broadcast("mobile", {
        type: "status",
        status: "ready",
        engine: "agy-cli",
      });
    }

    return new Response(null, { status: 101, webSocket: client });
  }

  async webSocketMessage(ws: WebSocket, message: string | ArrayBuffer): Promise<void> {
    const role = this.roleOf(ws);
    if (!role) return;

    const target: RelayRole = role === "mobile" ? "desktop" : "mobile";

    // Binary frames carry raw 16 kHz mono 16-bit PCM audio from phone -> desktop only.
    if (typeof message !== "string") {
      if (role !== "mobile" || !isValidAudioFrame(message)) return;
      for (const peer of this.ctx.getWebSockets("desktop")) {
        try {
          peer.send(message);
        } catch {
          // Ignore failed sends.
        }
      }
      return;
    }

    const parsed = parseControlMessage(message);
    if (!parsed) {
      this.sendJson(ws, {
        type: "error",
        code: "invalid_message",
        message: "Malformed relay frame",
      });
      return;
    }

    if (parsed.type === "ping") {
      this.sendJson(ws, { type: "pong" });
      return;
    }

    const peers = this.ctx.getWebSockets(target);
    if (peers.length === 0) {
      if (role === "mobile") {
        this.sendJson(ws, {
          type: "status",
          status: "desktop_offline",
          engine: "agy-cli",
        });
      }
      return;
    }

    const serialized = JSON.stringify(parsed);
    for (const peer of peers) {
      try {
        peer.send(serialized);
      } catch {
        // Ignore closed peers; webSocketClose cleans up.
      }
    }
  }

  async webSocketClose(ws: WebSocket): Promise<void> {
    const role = this.roleOf(ws);
    if (role === "desktop") {
      this.broadcast("mobile", {
        type: "status",
        status: "desktop_offline",
        engine: "agy-cli",
      });
    }
  }

  private roleOf(ws: WebSocket): RelayRole | null {
    const tags = this.ctx.getTags(ws);
    if (tags.includes("desktop")) return "desktop";
    if (tags.includes("mobile")) return "mobile";
    return null;
  }

  private sendJson(ws: WebSocket, payload: RelayControlMessage): void {
    try {
      ws.send(JSON.stringify(payload));
    } catch {
      // Ignore closed socket.
    }
  }

  private broadcast(role: RelayRole, payload: RelayControlMessage): void {
    const serialized = JSON.stringify(payload);
    for (const peer of this.ctx.getWebSockets(role)) {
      try {
        peer.send(serialized);
      } catch {
        // Ignore closed socket.
      }
    }
  }
}
