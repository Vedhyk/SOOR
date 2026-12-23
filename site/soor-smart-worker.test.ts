import { test, expect } from "bun:test";
import worker from "./soor-smart-worker";
import { transcribeSmart } from "./src/soor-smart-live";

function fixture(voice: boolean) {
  const data = new Uint8Array(6444);
  const view = new DataView(data.buffer);
  const tag = (offset: number, name: string) => data.set(new TextEncoder().encode(name), offset);
  tag(0, "RIFF");
  view.setUint32(4, data.length - 8, true);
  tag(8, "WAVEfmt ");
  view.setUint32(16, 16, true);
  view.setUint16(20, 1, true);
  view.setUint16(22, 1, true);
  view.setUint32(24, 16000, true);
  view.setUint32(28, 32000, true);
  view.setUint16(32, 2, true);
  view.setUint16(34, 16, true);
  tag(36, "data");
  view.setUint32(40, data.length - 44, true);
  if (voice) for (let i = 0; i < 3200; i++) view.setInt16(44 + 2*i, (200+i)*Math.sin(i/10), true);
  return { audioBase64: btoa(String.fromCharCode(...data)), mimeType: "audio/wav", provider: "gemini-smart", lang: "km-en" } as const;
}

test("SMART is closed without a configured invite, rejects other engines, suppresses silence", async () => {
  const post = (provider: string, codes?: string) => worker.fetch(new Request("https://example.test/v1/transcribe", {
    method: "POST", headers: { "X-Invite-Code": "fixture" },
    body: JSON.stringify({ ...fixture(false), provider }),
  }), { TRANSCRIBE_INVITE_CODES: codes });
  expect((await post("gemini-smart")).status).toBe(401);
  expect((await post("gemini-smart", "other")).status).toBe(401);
  expect((await post("gemini", "fixture")).status).toBe(400);
  expect(await (await post("gemini-smart", "fixture")).json()).toMatchObject({
    engine: "gemini-smart", model: "gemini-transcribe-live-1", text: "",
  });
});

test("one delimited turn, no interim insertion, last cumulative revision wins", async () => {
  const socket = new EventTarget() as WebSocket;
  const sent: any[] = [];
  const reply = (value: unknown) => socket.dispatchEvent(new MessageEvent("message", {data: JSON.stringify(value)}));
  socket.send = message => {
    sent.push(JSON.parse(String(message)));
    if (sent.length === 1) reply({setupComplete:{}});
    if (sent.at(-1).realtimeInput?.activityEnd) {
      reply({serverContent:{interimInputTranscription:{text:"ignore"}}});
      reply({serverContent:{inputTranscription:{text:"first"}}});
      reply({serverContent:{inputTranscription:{text:"ខ្ញុំຢູ່ភ្នំពេញ"},generationComplete:true}});
    }
  };
  socket.close = () => {};
  const result = await transcribeSmart(fixture(true), "fixture", async () => socket);
  expect(sent[0].setup.inputAudioTranscription.mode).toBe("SMART");
  expect(sent[1].realtimeInput.activityStart).toEqual({});
  expect(sent.filter(x => x.realtimeInput?.audio)).toHaveLength(2);
  expect(result).toMatchObject({ok:true,text:"ខ្ញុំនៅភ្នំពេញ"});
});

test("on connection failure report an error rather than using another model", async () => {
  const result = await transcribeSmart(fixture(true), "fixture", async () => {throw Error("private");});
  expect(result).toMatchObject({ok:false,status:503});
  expect(JSON.stringify(result)).not.toContain("private");
});
