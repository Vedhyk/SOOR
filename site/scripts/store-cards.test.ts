import { describe, expect, it } from "bun:test";
import deck from "./store-cards/deck.json";
import {
  contrastRatio,
  parseHexColor,
  passesAa,
  passesUiAccent,
  relativeLuminance,
} from "./store-cards/contrast";
import {
  ALL_DEVICE_IDS,
  DEVICE_TARGETS,
  formatDimensions,
  formatOutputPath,
} from "./store-cards/devices";
import {
  inspectPngHeader,
  isPlayStoreReady,
  resolveLocaleCopy,
} from "./store-cards/png-rgb";

function buildSyntheticPngHeader(opts: {
  width: number;
  height: number;
  bitDepth: number;
  colorType: number;
}): Uint8Array {
  const bytes = new Uint8Array(33);
  // PNG signature
  bytes.set([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a], 0);
  const view = new DataView(bytes.buffer);
  // IHDR chunk length = 13
  view.setUint32(8, 13, false);
  // Chunk type = "IHDR"
  bytes.set([0x49, 0x48, 0x44, 0x52], 12);
  // Width / Height
  view.setUint32(16, opts.width, false);
  view.setUint32(20, opts.height, false);
  // Bit depth / Color type
  bytes[24] = opts.bitDepth;
  bytes[25] = opts.colorType;
  return bytes;
}

describe("store-cards devices", () => {
  it("defines exact SOOR target dimensions", () => {
    expect(ALL_DEVICE_IDS).toEqual([
      "android-phone",
      "feature-graphic",
      "iphone-6.9",
      "ipad-13",
      "mac",
      "github-social",
    ]);

    expect(formatDimensions(DEVICE_TARGETS["android-phone"])).toBe("1080x1920");
    expect(formatDimensions(DEVICE_TARGETS["feature-graphic"])).toBe("1024x500");
    expect(formatDimensions(DEVICE_TARGETS["iphone-6.9"])).toBe("1320x2868");
    expect(formatDimensions(DEVICE_TARGETS["ipad-13"])).toBe("2064x2752");
    expect(formatDimensions(DEVICE_TARGETS.mac)).toBe("2880x1800");
    expect(formatDimensions(DEVICE_TARGETS["github-social"])).toBe("1280x640");
  });

  it("formats deterministic output paths", () => {
    expect(
      formatOutputPath({
        device: "android-phone",
        locale: "km",
        index: 1,
        slug: "voice-typing",
      }),
    ).toBe("android/android-phone/1080x1920/km/01-voice-typing.png");

    expect(
      formatOutputPath({
        device: "feature-graphic",
        locale: "en",
        index: 2,
        slug: "Khmer Keyboard",
      }),
    ).toBe("android/feature-graphic/1024x500/en/02-khmer-keyboard.png");

    expect(
      formatOutputPath({
        device: "github-social",
        locale: "en",
        index: 3,
        slug: "privacy-local",
      }),
    ).toBe("github/github-social/1280x640/en/03-privacy-local.png");
  });

  it("rejects invalid index or empty slug", () => {
    expect(() =>
      formatOutputPath({ device: "mac", locale: "en", index: 0, slug: "test" }),
    ).toThrow();
    expect(() =>
      formatOutputPath({ device: "mac", locale: "en", index: 1, slug: "   " }),
    ).toThrow();
  });
});

describe("store-cards contrast", () => {
  it("parses 3-digit and 6-digit hex colors", () => {
    expect(parseHexColor("#fff")).toEqual([255, 255, 255]);
    expect(parseHexColor("#191f2a")).toEqual([25, 31, 42]);
    expect(() => parseHexColor("not-a-color")).toThrow();
  });

  it("computes reference luminance and contrast values", () => {
    expect(relativeLuminance("#000000")).toBeCloseTo(0, 6);
    expect(relativeLuminance("#ffffff")).toBeCloseTo(1, 6);
    expect(contrastRatio("#000000", "#ffffff")).toBeCloseTo(21, 5);
  });

  it("validates SOOR Angkor Basalt palette against WCAG AA and UI accent thresholds", () => {
    const basalt = "#191f2a";
    const gold = "#d4a843";
    const offWhite = "#f4f1ea";

    expect(contrastRatio(offWhite, basalt)).toBeGreaterThan(14);
    expect(passesAa(offWhite, basalt)).toBe(true);

    expect(contrastRatio(gold, basalt)).toBeGreaterThan(7);
    expect(passesAa(gold, basalt)).toBe(true);
    expect(passesUiAccent(gold, basalt)).toBe(true);

    expect(passesAa("#222938", basalt)).toBe(false);
    expect(passesAa("#222938", basalt, true)).toBe(false);
  });
});

describe("store-cards png-rgb", () => {
  it("parses 24-bit RGB PNG headers and accepts exact dimensions", () => {
    const bytes = buildSyntheticPngHeader({
      width: 1080,
      height: 1920,
      bitDepth: 8,
      colorType: 2,
    });
    const info = inspectPngHeader(bytes);
    expect(info).toEqual({
      width: 1080,
      height: 1920,
      bitDepth: 8,
      colorType: 2,
      hasAlpha: false,
    });
    expect(isPlayStoreReady(info, { width: 1080, height: 1920 })).toBe(true);
    expect(isPlayStoreReady(info, { width: 1024, height: 500 })).toBe(false);
  });

  it("rejects RGBA and non-24-bit RGB headers for Play Store slots", () => {
    const rgba = inspectPngHeader(
      buildSyntheticPngHeader({
        width: 1024,
        height: 500,
        bitDepth: 8,
        colorType: 6,
      }),
    );
    expect(rgba.hasAlpha).toBe(true);
    expect(isPlayStoreReady(rgba, { width: 1024, height: 500 })).toBe(false);

    const grayAlpha = inspectPngHeader(
      buildSyntheticPngHeader({
        width: 1024,
        height: 500,
        bitDepth: 8,
        colorType: 4,
      }),
    );
    expect(grayAlpha.hasAlpha).toBe(true);
    expect(isPlayStoreReady(grayAlpha, { width: 1024, height: 500 })).toBe(false);

    const rgb16 = inspectPngHeader(
      buildSyntheticPngHeader({
        width: 1024,
        height: 500,
        bitDepth: 16,
        colorType: 2,
      }),
    );
    expect(isPlayStoreReady(rgb16, { width: 1024, height: 500 })).toBe(false);
  });

  it("rejects truncated or non-PNG byte buffers", () => {
    expect(() => inspectPngHeader(new Uint8Array(10))).toThrow();
    const bad = buildSyntheticPngHeader({
      width: 10,
      height: 10,
      bitDepth: 8,
      colorType: 2,
    });
    bad[0] = 0x00;
    expect(() => inspectPngHeader(bad)).toThrow();
  });

  it("resolves km and en locale copy with BCP-47 fallback", () => {
    const copy = {
      km: "សួស្តី SOOR",
      en: "Hello SOOR",
    };
    expect(resolveLocaleCopy(copy, "km")).toBe("សួស្តី SOOR");
    expect(resolveLocaleCopy(copy, "km-KH")).toBe("សួស្តី SOOR");
    expect(resolveLocaleCopy(copy, "en")).toBe("Hello SOOR");
    expect(resolveLocaleCopy(copy, "fr")).toBe("Hello SOOR");
    expect(resolveLocaleCopy({ en: "Fallback" }, "km")).toBe("Fallback");
    expect(() => resolveLocaleCopy({ km: "   " }, "en")).toThrow();
  });
});

describe("store-cards deck.json", () => {
  it("uses SOOR branding, valid bilingual km/en copy, and WCAG AA tokens", () => {
    expect(deck.brand).toBe("SOOR");
    expect(deck.locales).toEqual(["km", "en"]);
    expect(deck.slides.map((s) => s.slug)).toEqual([
      "voice-typing",
      "khmer-keyboard",
      "privacy-local",
    ]);

    expect(deck.tokens.background).toBe("#191f2a");
    expect(deck.tokens.accent).toBe("#d4a843");
    expect(deck.tokens.textPrimary).toBe("#f4f1ea");

    expect(passesAa(deck.tokens.textPrimary, deck.tokens.background)).toBe(true);
    expect(passesAa(deck.tokens.textMuted, deck.tokens.background)).toBe(true);
    expect(passesUiAccent(deck.tokens.accent, deck.tokens.background)).toBe(true);

    for (const slide of deck.slides) {
      for (const locale of ["km", "en"] as const) {
        const eyebrow = resolveLocaleCopy(slide.eyebrow, locale);
        const title = resolveLocaleCopy(slide.title, locale);
        const subtitle = resolveLocaleCopy(slide.subtitle, locale);

        expect(eyebrow.length).toBeGreaterThan(0);
        expect(title.length).toBeGreaterThan(0);
        expect(subtitle.length).toBeGreaterThan(0);

        const joined = `${eyebrow} ${title} ${subtitle}`;
        expect(joined.toLowerCase()).not.toContain("hex");
      }
    }
  });
});
