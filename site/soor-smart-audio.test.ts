import { describe, expect, test } from "bun:test";
import { correctSmartKhmer, hasSmartSpeech, parseSmartWav } from "./src/soor-smart-audio";

function samples(sample: (i: number) => number): Uint8Array {
  const pcm = new Uint8Array(16000);
  const view = new DataView(pcm.buffer);
  for (let i = 0; i < pcm.length / 2; i++) view.setInt16(i * 2, sample(i), true);
  return pcm;
}

function wav(extraChunk = false) {
  const dataOffset = extraChunk ? 46 : 36;
  const bytes = new Uint8Array(dataOffset + 12);
  const view = new DataView(bytes.buffer);
  const tag = (offset: number, name: string) => bytes.set(new TextEncoder().encode(name), offset);
  tag(0, "RIFF");
  view.setUint32(4, bytes.length - 8, true);
  tag(8, "WAVEfmt ");
  view.setUint32(16, 16, true);
  view.setUint16(20, 1, true);
  view.setUint16(22, 1, true);
  view.setUint32(24, 16000, true);
  view.setUint32(28, 32000, true);
  view.setUint16(32, 2, true);
  view.setUint16(34, 16, true);
  if (extraChunk) {
    tag(36, "JUNK");
    view.setUint32(40, 1, true);
  }
  tag(dataOffset, "data");
  view.setUint32(dataOffset + 4, 4, true);
  bytes.set([1, 2, 3, 4], dataOffset + 8);
  return bytes;
}

describe("SMART WAV", () => {
  test("returns only the PCM bytes from a sliced buffer with optional RIFF padding", () => {
    for (const extra of [true, false]) {
      const buffer = new Uint8Array([123, ...wav(extra), 123]);
      expect(parseSmartWav(buffer.subarray(1, -1))).toEqual(new Uint8Array([1, 2, 3, 4]));
    }
  });

  test("rejects bad signatures, formats, channel counts, rates and chunk sizes", () => {
    for (const index of [0, 4, 8, 12, 16, 20, 22, 24, 28, 32, 34, 36, 40]) {
      const malformed = wav();
      malformed[index] = 255;
      expect(parseSmartWav(malformed)).toBeNull();
    }
    const bytes = wav(true);
    for (let i = 0; i < bytes.length; i++) expect(parseSmartWav(bytes.subarray(0, i))).toBeNull();
  });
});

describe("SMART speech preflight", () => {
  test("rejects silence, DC, mains hum, stationary tone, click and seeded white noise", () => {
    let seed = 42;
    const inputs = [
      new Uint8Array(0),
      samples(() => 0),
      samples(() => 200),
      samples((i) => 600 * Math.sin(2 * Math.PI * 60 * i / 16000)),
      samples((i) => 600 * Math.sin(2 * Math.PI * 440 * i / 16000)),
      samples((i) => i === 300 ? 30000 : 0),
      samples(() => ((seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0) / 2 ** 32 - 0.5) * 4000),
    ];
    for (const input of inputs) expect(hasSmartSpeech(input)).toBe(false);
  });

  test("preserves quiet, voiced, amplitude-varying audio", () => {
    const input = samples((i) => (50 + 0.02 * i) * Math.sin(2 * Math.PI * 180 * i / 16000));
    expect(hasSmartSpeech(input)).toBe(true);
    expect(hasSmartSpeech(input.subarray(0, 1919))).toBe(false);
  });
});

test("corrects only the specific Lao token with Khmer context on both sides", () => {
  expect(correctSmartKhmer("ជួបគ្នាຢູ່ភ្នំពេញ។ GitHub")).toBe("ជួបគ្នានៅភ្នំពេញ។ GitHub");
  expect(correctSmartKhmer("ខ្ញុំ ຢູ່ ខេត្ត")).toBe("ខ្ញុំ នៅ ខេត្ត");
  for (const text of ["ຢູ່ລາວ", "GitHub ຢູ່ Cambodia", "ខ្ញុំនៅទីនេះ", "ខ្ញុំຢູ່ Laos", "ខ្ញុំ\nຢູ່ ខេត្ត"]) {
    expect(correctSmartKhmer(text)).toBe(text);
  }
});
