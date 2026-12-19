const PNG_SIGNATURE = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a] as const;
const MIN_IHDR_BYTES = 33; // 8 signature + 4 length + 4 "IHDR" + 13 payload + 4 CRC

export interface PngHeaderInfo {
  width: number;
  height: number;
  bitDepth: number;
  colorType: number;
  hasAlpha: boolean;
}

export interface ExpectedDimensions {
  width: number;
  height: number;
}

/**
 * Pure-TS PNG IHDR parser. Validates the PNG signature and IHDR chunk layout
 * without decoding pixel data or requiring external dependencies.
 */
export function inspectPngHeader(bytes: Uint8Array): PngHeaderInfo {
  if (bytes.byteLength < MIN_IHDR_BYTES) {
    throw new Error(
      `Invalid PNG: expected at least ${MIN_IHDR_BYTES} bytes, got ${bytes.byteLength}`,
    );
  }
  for (let i = 0; i < PNG_SIGNATURE.length; i += 1) {
    if (bytes[i] !== PNG_SIGNATURE[i]) {
      throw new Error("Invalid PNG: signature mismatch");
    }
  }

  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const chunkLength = view.getUint32(8, false);
  const chunkType = String.fromCharCode(bytes[12], bytes[13], bytes[14], bytes[15]);
  if (chunkType !== "IHDR" || chunkLength !== 13) {
    throw new Error(
      `Invalid PNG: expected 13-byte IHDR chunk, got ${chunkType} (${chunkLength} bytes)`,
    );
  }

  const width = view.getUint32(16, false);
  const height = view.getUint32(20, false);
  const bitDepth = bytes[24];
  const colorType = bytes[25];
  // PNG color types: 4 = grayscale+alpha, 6 = truecolor+alpha (RGBA)
  const hasAlpha = colorType === 4 || colorType === 6;

  return { width, height, bitDepth, colorType, hasAlpha };
}

/**
 * Verifies that a PNG header is opaque 24-bit RGB (colorType 2, bitDepth 8, no alpha)
 * and matches the exact expected pixel dimensions for Google Play / opaque store slots.
 */
export function isPlayStoreReady(
  info: PngHeaderInfo,
  expected: ExpectedDimensions,
): boolean {
  return (
    info.colorType === 2 &&
    info.bitDepth === 8 &&
    !info.hasAlpha &&
    info.width === expected.width &&
    info.height === expected.height
  );
}

/**
 * Resolves localized copy for Khmer (`km`) or English (`en`) with BCP-47 subtag
 * normalization (e.g. "km-KH" -> "km") and deterministic fallback.
 */
export function resolveLocaleCopy(
  map: Readonly<Record<string, string | undefined>>,
  locale: string,
  fallback = "en",
): string {
  const normalized = locale.trim().toLowerCase();
  const base = normalized.split("-")[0];
  const fallbackNorm = fallback.trim().toLowerCase();
  const fallbackBase = fallbackNorm.split("-")[0];

  const candidates = [normalized, base, fallbackNorm, fallbackBase];
  for (const key of candidates) {
    const value = map[key];
    if (typeof value === "string" && value.trim().length > 0) {
      return value;
    }
  }
  throw new Error(
    `Missing localized copy for locale "${locale}" (fallback "${fallback}")`,
  );
}
