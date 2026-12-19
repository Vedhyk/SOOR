export type StorePlatform = "android" | "ios" | "macos" | "github";

export type DeviceId =
  | "android-phone"
  | "feature-graphic"
  | "iphone-6.9"
  | "ipad-13"
  | "mac"
  | "github-social";

export type LocaleCode = "km" | "en";

export interface DeviceSpec {
  id: DeviceId;
  platform: StorePlatform;
  width: number;
  height: number;
  requireOpaqueRgb: boolean;
  label: string;
}

export const DEVICE_TARGETS: Readonly<Record<DeviceId, DeviceSpec>> = {
  "android-phone": {
    id: "android-phone",
    platform: "android",
    width: 1080,
    height: 1920,
    requireOpaqueRgb: true,
    label: "Android Phone (9:16)",
  },
  "feature-graphic": {
    id: "feature-graphic",
    platform: "android",
    width: 1024,
    height: 500,
    requireOpaqueRgb: true,
    label: "Google Play Feature Graphic",
  },
  "iphone-6.9": {
    id: "iphone-6.9",
    platform: "ios",
    width: 1320,
    height: 2868,
    requireOpaqueRgb: true,
    label: "iPhone 6.9-inch Display",
  },
  "ipad-13": {
    id: "ipad-13",
    platform: "ios",
    width: 2064,
    height: 2752,
    requireOpaqueRgb: true,
    label: "iPad 13-inch Display",
  },
  mac: {
    id: "mac",
    platform: "macos",
    width: 2880,
    height: 1800,
    requireOpaqueRgb: true,
    label: "Mac App Store Display",
  },
  "github-social": {
    id: "github-social",
    platform: "github",
    width: 1280,
    height: 640,
    requireOpaqueRgb: false,
    label: "GitHub Social Preview",
  },
};

export const ALL_DEVICE_IDS: readonly DeviceId[] = Object.keys(
  DEVICE_TARGETS,
) as DeviceId[];

export function formatDimensions(device: Pick<DeviceSpec, "width" | "height">): string {
  return `${device.width}x${device.height}`;
}

export interface OutputPathInput {
  device: DeviceId;
  locale: LocaleCode | string;
  index: number;
  slug: string;
}

function sanitizeSegment(value: string, fieldName: string): string {
  const normalized = value
    .trim()
    .toLowerCase()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "");
  if (!normalized) {
    throw new Error(`Invalid ${fieldName}: "${value}"`);
  }
  return normalized;
}

/**
 * Computes the deterministic export path matching the export-plan convention:
 * `<platform>/<device>/<WxH>/<locale>/<index>-<slug>.png`
 */
export function formatOutputPath(input: OutputPathInput): string {
  const spec = DEVICE_TARGETS[input.device];
  if (!spec) {
    throw new Error(`Unknown device target: "${String(input.device)}"`);
  }
  if (!Number.isInteger(input.index) || input.index < 1) {
    throw new Error(`Invalid slide index: ${String(input.index)} (must be integer >= 1)`);
  }
  const locale = sanitizeSegment(input.locale, "locale");
  const slug = sanitizeSegment(input.slug, "slug");
  const paddedIndex = String(input.index).padStart(2, "0");
  return `${spec.platform}/${spec.id}/${formatDimensions(spec)}/${locale}/${paddedIndex}-${slug}.png`;
}
