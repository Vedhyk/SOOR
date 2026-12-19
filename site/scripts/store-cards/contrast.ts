export const WCAG_AA_NORMAL = 4.5;
export const WCAG_AA_LARGE = 3.0;
export const WCAG_UI_ACCENT = 3.0;

export type RgbTuple = readonly [number, number, number];

/**
 * Parses a #rgb or #rrggbb hex color string into 8-bit RGB channels.
 */
export function parseHexColor(hex: string): RgbTuple {
  const cleaned = hex.trim().replace(/^#/, "");
  if (/^[0-9a-fA-F]{3}$/.test(cleaned)) {
    const r = Number.parseInt(cleaned[0] + cleaned[0], 16);
    const g = Number.parseInt(cleaned[1] + cleaned[1], 16);
    const b = Number.parseInt(cleaned[2] + cleaned[2], 16);
    return [r, g, b];
  }
  if (/^[0-9a-fA-F]{6}$/.test(cleaned)) {
    const r = Number.parseInt(cleaned.slice(0, 2), 16);
    const g = Number.parseInt(cleaned.slice(2, 4), 16);
    const b = Number.parseInt(cleaned.slice(4, 6), 16);
    return [r, g, b];
  }
  throw new Error(`Invalid hex color: "${hex}"`);
}

function linearizeChannel(channel: number): number {
  const srgb = channel / 255;
  return srgb <= 0.04045 ? srgb / 12.92 : ((srgb + 0.055) / 1.055) ** 2.4;
}

/**
 * Computes WCAG 2.x relative luminance in the range [0, 1].
 */
export function relativeLuminance(hex: string): number {
  const [r, g, b] = parseHexColor(hex);
  return (
    0.2126 * linearizeChannel(r) +
    0.7152 * linearizeChannel(g) +
    0.0722 * linearizeChannel(b)
  );
}

/**
 * Computes WCAG 2.x contrast ratio between two hex colors in [1, 21].
 */
export function contrastRatio(foregroundHex: string, backgroundHex: string): number {
  const l1 = relativeLuminance(foregroundHex);
  const l2 = relativeLuminance(backgroundHex);
  const lighter = Math.max(l1, l2);
  const darker = Math.min(l1, l2);
  return (lighter + 0.05) / (darker + 0.05);
}

/**
 * Returns true if the foreground/background pair meets WCAG AA text contrast
 * (4.5:1 for normal text, 3.0:1 for large text).
 */
export function passesAa(
  foregroundHex: string,
  backgroundHex: string,
  large = false,
): boolean {
  const threshold = large ? WCAG_AA_LARGE : WCAG_AA_NORMAL;
  return contrastRatio(foregroundHex, backgroundHex) >= threshold;
}

/**
 * Returns true if the accent/background pair meets WCAG non-text UI contrast (3.0:1).
 */
export function passesUiAccent(accentHex: string, backgroundHex: string): boolean {
  return contrastRatio(accentHex, backgroundHex) >= WCAG_UI_ACCENT;
}
