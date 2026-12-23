// Accept the uncompressed mono PCM format emitted by both mobile clients.
// Walk RIFF chunks since encoders may add LIST, JUNK or extended fmt headers.
export function parseSmartWav(bytes: Uint8Array): Uint8Array | null {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const u32 = (offset: number) => view.getUint32(offset, true);
  const u16 = (offset: number) => view.getUint16(offset, true);
  const tag = (offset: number) => view.getUint32(offset, false);
  if (bytes.length < 12 || tag(0) !== 0x52494646 || tag(8) !== 0x57415645) return null;
  if (u32(4) !== bytes.length - 8) return null;

  let formatSeen = false;
  let pcm: Uint8Array | null = null;
  for (let offset = 12; offset < bytes.length;) {
    if (offset + 8 > bytes.length) return null;
    const size = u32(offset + 4);
    const start = offset + 8;
    const end = start + size;
    const next = end + (size & 1);
    if (next > bytes.length) return null;
    switch (tag(offset)) {
      case 0x666d7420: // fmt
        if (
          formatSeen || size < 16 || u16(start) !== 1 || u16(start + 2) !== 1 ||
          u32(start + 4) !== 16000 || u32(start + 8) !== 32000 ||
          u16(start + 12) !== 2 || u16(start + 14) !== 16
        ) return null;
        formatSeen = true;
        break;
      case 0x64617461: // data
        if (!formatSeen || pcm || size === 0 || size % 2 !== 0) return null;
        pcm = bytes.subarray(start, end);
        break;
    }
    offset = next;
  }
  return pcm;
}

// Low-cost preflight for a buffered utterance. This heuristic looks for
// sustained voice-band energy, not speaker identity or individual words.
export function hasSmartSpeech(pcm: Uint8Array): boolean {
  if (pcm.length % 2 !== 0) return false;
  const view = new DataView(pcm.buffer, pcm.byteOffset, pcm.byteLength);
  const frame = 320; // 20 ms
  let consecutive = 0;
  let minEnergy = Infinity;
  let maxEnergy = 0;
  for (let offset = 0; offset + 2 * frame <= pcm.length; offset += 2 * frame) {
    let energy = 0;
    let differences = 0;
    let previous = view.getInt16(offset, true);
    for (let i = 0; i < frame; i++) {
      const sample = view.getInt16(offset + i * 2, true);
      energy += sample * sample;
      differences += (sample - previous) ** 2;
      previous = sample;
    }
    // Normalized first-difference energy is near 0 for DC/mains hum,
    // near 2 for white noise, and intermediate for voiced speech.
    if (energy < frame * 24 ** 2 || differences < energy * 0.0015 || differences > energy * 1.1) {
      consecutive = 0;
      minEnergy = Infinity;
      maxEnergy = 0;
      continue;
    }
    minEnergy = Math.min(minEnergy, energy);
    maxEnergy = Math.max(maxEnergy, energy);
    if (++consecutive >= 4 && maxEnergy > minEnergy * 1.5) return true;
  }
  return false;
}

export function correctSmartKhmer(text: string): string {
  // Only correct the observed Lao substitution inside a Khmer phrase.
  return text.replace(/([\u1780-\u17d3][ \t]*)ຢູ່(?=[ \t]*[\u1780-\u17d3])/gu, "$1នៅ");
}
