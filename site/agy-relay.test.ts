import { describe, expect, test } from "bun:test";
import {
  createPairingCredentials,
  deriveRoomToken,
  generateAccountId,
  isValidAccountId,
  isValidAudioFrame,
  parseControlMessage,
  parsePairingRequest,
  parseRelayRole,
  verifyRoomToken,
} from "./src/agy-relay-protocol";

describe("soor agy relay protocol", () => {
  test("validates account IDs and roles", () => {
    expect(isValidAccountId("acct_12345678")).toBe(true);
    expect(isValidAccountId("short")).toBe(false);
    expect(isValidAccountId("bad/account")).toBe(false);
    expect(parseRelayRole("desktop")).toBe("desktop");
    expect(parseRelayRole("mobile")).toBe("mobile");
    expect(parseRelayRole("admin")).toBeNull();
  });

  test("parses valid control frames and rejects malformed ones", () => {
    expect(parseControlMessage(JSON.stringify({ type: "start", lang: "km" }))).toEqual({
      type: "start",
      lang: "km",
    });
    expect(parseControlMessage(JSON.stringify({ type: "status", status: "desktop_offline" }))).toEqual({
      type: "status",
      status: "desktop_offline",
    });
    expect(parseControlMessage(JSON.stringify({ type: "live", text: "សួស្តី" }))).toEqual({
      type: "live",
      text: "សួស្តី",
    });
    expect(parseControlMessage("not-json")).toBeNull();
    expect(parseControlMessage(JSON.stringify({ type: "unknown" }))).toBeNull();
    expect(parseControlMessage(JSON.stringify({ type: "status", status: "hacked" }))).toBeNull();
  });

  test("bounds PCM audio frames", () => {
    expect(isValidAudioFrame(new Uint8Array(3200))).toBe(true);
    expect(isValidAudioFrame(new Uint8Array(0))).toBe(false);
    expect(isValidAudioFrame(new Uint8Array(70_000))).toBe(false);
  });

  test("verifies room tokens with derived secret", async () => {
    const secret = "test-secret-key-at-least-16-chars";
    const token = await deriveRoomToken("acct_12345678", secret);
    expect(await verifyRoomToken("acct_12345678", token, secret)).toBe(true);
    expect(await verifyRoomToken("acct_other999", token, secret)).toBe(false);
    expect(await verifyRoomToken("acct_12345678", "wrong", secret)).toBe(false);
    expect(await verifyRoomToken("acct_12345678", token, "short")).toBe(false);
  });

  test("generates valid unique account IDs", () => {
    const first = generateAccountId();
    const second = generateAccountId();
    expect(first).toMatch(/^acct_[0-9a-f]{24}$/);
    expect(isValidAccountId(first)).toBe(true);
    expect(isValidAccountId(second)).toBe(true);
    expect(first).not.toBe(second);
  });

  test("parses pairing requests strictly", () => {
    expect(parsePairingRequest("")).toEqual({});
    expect(parsePairingRequest("   ")).toEqual({});
    expect(parsePairingRequest("{}")).toEqual({});
    expect(parsePairingRequest(JSON.stringify({ account: "acct_12345678" }))).toEqual({
      account: "acct_12345678",
    });
    expect(parsePairingRequest("not-json")).toBeNull();
    expect(parsePairingRequest("[]")).toBeNull();
    expect(parsePairingRequest(JSON.stringify({ account: 123 }))).toBeNull();
    expect(parsePairingRequest(JSON.stringify({ account: "bad/id" }))).toBeNull();
    expect(parsePairingRequest(JSON.stringify({ account: "short" }))).toBeNull();
  });

  test("creates pairing credentials that verify against verifyRoomToken", async () => {
    const secret = "test-secret-key-at-least-16-chars";
    const fresh = await createPairingCredentials(undefined, secret);
    expect(fresh).not.toBeNull();
    expect(fresh!.account).toMatch(/^acct_[0-9a-f]{24}$/);
    expect(fresh!.token).not.toContain(secret);
    expect(await verifyRoomToken(fresh!.account, fresh!.token, secret)).toBe(true);
    expect(await verifyRoomToken("acct_other999", fresh!.token, secret)).toBe(false);

    const existing = await createPairingCredentials("acct_12345678", secret);
    expect(existing).toEqual({
      account: "acct_12345678",
      token: await deriveRoomToken("acct_12345678", secret),
    });

    expect(await createPairingCredentials(undefined, undefined)).toBeNull();
    expect(await createPairingCredentials(undefined, "short")).toBeNull();
    expect(await createPairingCredentials("bad/id", secret)).toBeNull();
  });
});
