#!/usr/bin/env node

import fs from "node:fs";
import path from "node:path";
import process from "node:process";
import { fileURLToPath } from "node:url";

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const ROOT_DIR = path.resolve(__dirname, "..");
const PACKS_DIR = path.join(ROOT_DIR, "packs", "vocabulary");
const DIST_DIR = path.join(PACKS_DIR, "dist");

// Exact SOOR vocabulary constants from src/dictation/vocabulary.rs and csv.rs
const MAX_TERM_CHARS = 64;
const MAX_ENTRIES = 500;
const MAX_SOUNDS_LIKE = 16;
const MAX_IMPORT_BYTES = 1024 * 1024;
const CSV_HEADER =
  "Term (required),Sounds like,Long form of the term (for acronyms),Definition and context";

const ID_RE = /^[a-z0-9]+(?:-[a-z0-9]+)*$/;
const LANG_RE = /^[a-z]{2,3}(?:-[A-Za-z0-9]{2,8})*$/;
const GH_HANDLE_RE = /^[A-Za-z0-9](?:[A-Za-z0-9-]{0,37}[A-Za-z0-9])?$/;
const EMOJI_RE = /\p{Extended_Pictographic}/u;

const ALLOWED_TOP_KEYS = new Set([
  "$schema",
  "id",
  "name",
  "description",
  "language",
  "category",
  "maintainers",
  "entries",
]);

const ALLOWED_ENTRY_KEYS = new Set([
  "term",
  "sounds_like",
  "long_form",
  "context",
]);

function charCount(value) {
  return [...value].length;
}

function containsEmoji(value) {
  return EMOJI_RE.test(value);
}

function formatCsvField(value) {
  if (/[,"\r\n]/.test(value)) {
    return `"${value.replace(/"/g, '""')}"`;
  }
  return value;
}

function renderCsv(entries) {
  const lines = [CSV_HEADER];
  for (const entry of entries) {
    const term = entry.term.trim();
    const soundsLike = Array.isArray(entry.sounds_like)
      ? entry.sounds_like.map((s) => s.trim()).join(", ")
      : "";
    const longForm = typeof entry.long_form === "string" ? entry.long_form.trim() : "";
    const context = typeof entry.context === "string" ? entry.context.trim() : "";

    lines.push(
      [
        formatCsvField(term),
        formatCsvField(soundsLike),
        formatCsvField(longForm),
        formatCsvField(context),
      ].join(",")
    );
  }
  return `${lines.join("\n")}\n`;
}

function validateNonEmptyString(obj, key, errors, ctx, maxLen) {
  const val = obj[key];
  if (typeof val !== "string" || val.trim().length === 0) {
    errors.push(`${ctx}: "${key}" must be a non-empty string.`);
    return null;
  }
  if (containsEmoji(val)) {
    errors.push(`${ctx}: "${key}" must not contain emoji.`);
  }
  if (maxLen !== undefined && charCount(val.trim()) > maxLen) {
    errors.push(
      `${ctx}: "${key}" exceeds ${maxLen} characters (got ${charCount(val.trim())}).`
    );
  }
  return val.trim();
}

function validatePack(filePath) {
  const errors = [];
  const fileName = path.basename(filePath);
  const expectedId = fileName.replace(/\.json$/i, "");

  let raw;
  try {
    raw = fs.readFileSync(filePath, "utf8");
  } catch (err) {
    return { errors: [`${fileName}: failed to read file (${err.message}).`], pack: null };
  }

  if (containsEmoji(raw)) {
    errors.push(`${fileName}: file must not contain emoji anywhere.`);
  }

  let data;
  try {
    data = JSON.parse(raw);
  } catch (err) {
    return { errors: [`${fileName}: invalid JSON (${err.message}).`], pack: null };
  }

  if (typeof data !== "object" || data === null || Array.isArray(data)) {
    return { errors: [`${fileName}: root must be a JSON object.`], pack: null };
  }

  for (const key of Object.keys(data)) {
    if (!ALLOWED_TOP_KEYS.has(key)) {
      errors.push(`${fileName}: unknown top-level property "${key}".`);
    }
  }

  const id = validateNonEmptyString(data, "id", errors, fileName, 64);
  if (id !== null) {
    if (!ID_RE.test(id) || id.length < 2) {
      errors.push(`${fileName}: "id" must be kebab-case (2..64 chars), got "${id}".`);
    }
    if (id !== expectedId) {
      errors.push(
        `${fileName}: "id" ("${id}") must match filename "${expectedId}".`
      );
    }
  }

  const name = validateNonEmptyString(data, "name", errors, fileName, 100);
  if (name !== null && charCount(name) < 2) {
    errors.push(`${fileName}: "name" must be at least 2 characters.`);
  }

  const description = validateNonEmptyString(data, "description", errors, fileName, 300);
  if (description !== null && charCount(description) < 10) {
    errors.push(`${fileName}: "description" must be at least 10 characters.`);
  }

  if (!Array.isArray(data.language) || data.language.length === 0 || data.language.length > 8) {
    errors.push(`${fileName}: "language" must be a non-empty array (max 8) of BCP-47 tags.`);
  } else {
    const seenLang = new Set();
    for (const lang of data.language) {
      if (typeof lang !== "string" || !LANG_RE.test(lang)) {
        errors.push(`${fileName}: invalid BCP-47 language tag "${String(lang)}".`);
      } else if (seenLang.has(lang)) {
        errors.push(`${fileName}: duplicate language tag "${lang}".`);
      } else {
        seenLang.add(lang);
      }
    }
  }

  const category = validateNonEmptyString(data, "category", errors, fileName, 64);
  if (category !== null && charCount(category) < 2) {
    errors.push(`${fileName}: "category" must be at least 2 characters.`);
  }

  if (
    !Array.isArray(data.maintainers) ||
    data.maintainers.length === 0 ||
    data.maintainers.length > 16
  ) {
    errors.push(`${fileName}: "maintainers" must be a non-empty array (max 16) of GitHub handles.`);
  } else {
    const seenMaint = new Set();
    for (const handle of data.maintainers) {
      if (typeof handle !== "string" || !GH_HANDLE_RE.test(handle)) {
        errors.push(
          `${fileName}: invalid maintainer GitHub handle "${String(handle)}" (omit leading @).`
        );
      } else if (seenMaint.has(handle.toLowerCase())) {
        errors.push(`${fileName}: duplicate maintainer "${handle}".`);
      } else {
        seenMaint.add(handle.toLowerCase());
      }
    }
  }

  if (!Array.isArray(data.entries) || data.entries.length === 0) {
    errors.push(`${fileName}: "entries" must be a non-empty array.`);
  } else {
    if (data.entries.length > MAX_ENTRIES) {
      errors.push(
        `${fileName}: "entries" has ${data.entries.length} items, exceeding SOOR limit of ${MAX_ENTRIES}.`
      );
    }

    const seenTerms = new Set();
    data.entries.forEach((entry, idx) => {
      const eCtx = `${fileName} entries[${idx}]`;
      if (typeof entry !== "object" || entry === null || Array.isArray(entry)) {
        errors.push(`${eCtx}: entry must be an object.`);
        return;
      }

      for (const key of Object.keys(entry)) {
        if (!ALLOWED_ENTRY_KEYS.has(key)) {
          errors.push(`${eCtx}: unknown entry property "${key}".`);
        }
      }

      const term = validateNonEmptyString(entry, "term", errors, eCtx, MAX_TERM_CHARS);
      if (term !== null) {
        const key = term.toLowerCase();
        if (seenTerms.has(key)) {
          errors.push(`${eCtx}: duplicate term "${term}" (case-insensitive).`);
        } else {
          seenTerms.add(key);
        }
      }

      if (entry.sounds_like !== undefined) {
        if (!Array.isArray(entry.sounds_like)) {
          errors.push(`${eCtx}: "sounds_like" must be an array of strings.`);
        } else {
          if (entry.sounds_like.length > MAX_SOUNDS_LIKE) {
            errors.push(
              `${eCtx}: "sounds_like" has ${entry.sounds_like.length} items, exceeding limit of ${MAX_SOUNDS_LIKE}.`
            );
          }
          const seenSpellings = new Set();
          entry.sounds_like.forEach((spelling, sIdx) => {
            if (typeof spelling !== "string" || spelling.trim().length === 0) {
              errors.push(`${eCtx} sounds_like[${sIdx}]: must be a non-empty string.`);
              return;
            }
            const trimmed = spelling.trim();
            if (charCount(trimmed) > MAX_TERM_CHARS) {
              errors.push(
                `${eCtx} sounds_like[${sIdx}]: "${trimmed}" exceeds ${MAX_TERM_CHARS} characters.`
              );
            }
            if (trimmed.includes(",")) {
              errors.push(
                `${eCtx} sounds_like[${sIdx}]: "${trimmed}" must not contain commas (SOOR splits Sounds like on commas).`
              );
            }
            const lower = trimmed.toLowerCase();
            if (term !== null && lower === term.toLowerCase()) {
              errors.push(
                `${eCtx} sounds_like[${sIdx}]: "${trimmed}" must not match "term" case-insensitively.`
              );
            }
            if (seenSpellings.has(lower)) {
              errors.push(
                `${eCtx} sounds_like[${sIdx}]: duplicate spelling "${trimmed}".`
              );
            } else {
              seenSpellings.add(lower);
            }
          });
        }
      }

      if (entry.long_form !== undefined) {
        if (typeof entry.long_form !== "string") {
          errors.push(`${eCtx}: "long_form" must be a string.`);
        } else if (charCount(entry.long_form.trim()) > 200) {
          errors.push(`${eCtx}: "long_form" exceeds 200 characters.`);
        }
      }

      if (entry.context !== undefined) {
        if (typeof entry.context !== "string") {
          errors.push(`${eCtx}: "context" must be a string.`);
        } else if (charCount(entry.context.trim()) > 400) {
          errors.push(`${eCtx}: "context" exceeds 400 characters.`);
        }
      }
    });
  }

  let csv = null;
  if (errors.length === 0) {
    csv = renderCsv(data.entries);
    const bytes = Buffer.byteLength(csv, "utf8");
    if (bytes > MAX_IMPORT_BYTES) {
      errors.push(
        `${fileName}: exported CSV is ${bytes} bytes, exceeding SOOR limit of ${MAX_IMPORT_BYTES} bytes.`
      );
    }
  }

  return { errors, pack: data, csv };
}

function main() {
  const args = process.argv.slice(2);
  const doExport = args.includes("--export");
  const doCheck = args.includes("--check") || !doExport;

  if (!fs.existsSync(PACKS_DIR)) {
    console.error(`Error: packs directory not found at ${PACKS_DIR}`);
    process.exit(1);
  }

  const packFiles = fs
    .readdirSync(PACKS_DIR)
    .filter((name) => name.endsWith(".json") && name !== "schema.json")
    .sort();

  if (packFiles.length === 0) {
    console.error("Error: no vocabulary pack JSON files found.");
    process.exit(1);
  }

  const allErrors = [];
  const results = [];

  for (const file of packFiles) {
    const fullPath = path.join(PACKS_DIR, file);
    const { errors, pack, csv } = validatePack(fullPath);
    allErrors.push(...errors);
    if (errors.length === 0) {
      results.push({ file, pack, csv });
    }
  }

  if (allErrors.length > 0) {
    console.error(`Validation failed with ${allErrors.length} error(s):`);
    for (const err of allErrors) {
      console.error(`  - ${err}`);
    }
    process.exit(1);
  }

  if (doExport) {
    fs.mkdirSync(DIST_DIR, { recursive: true });
    const expectedCsvNames = new Set(results.map((r) => `${r.pack.id}.csv`));

    for (const existing of fs.readdirSync(DIST_DIR)) {
      if (existing.endsWith(".csv") && !expectedCsvNames.has(existing)) {
        fs.unlinkSync(path.join(DIST_DIR, existing));
      }
    }

    for (const { pack, csv } of results) {
      const outPath = path.join(DIST_DIR, `${pack.id}.csv`);
      fs.writeFileSync(outPath, csv, "utf8");
    }

    console.log(`Exported ${results.length} vocabulary pack(s) to ${path.relative(ROOT_DIR, DIST_DIR)}:`);
    for (const { pack, csv } of results) {
      const bytes = Buffer.byteLength(csv, "utf8");
      console.log(`  - ${pack.id}: ${pack.entries.length} entries (${bytes} bytes)`);
    }
  }

  if (doCheck) {
    if (!fs.existsSync(DIST_DIR)) {
      console.error(
        `Check failed: ${path.relative(ROOT_DIR, DIST_DIR)} does not exist. Run: node scripts/vocabulary-packs.mjs --export`
      );
      process.exit(1);
    }

    const syncErrors = [];
    const expectedCsvNames = new Set(results.map((r) => `${r.pack.id}.csv`));

    for (const existing of fs.readdirSync(DIST_DIR)) {
      if (existing.endsWith(".csv") && !expectedCsvNames.has(existing)) {
        syncErrors.push(`Orphan CSV in dist/: ${existing} has no matching pack JSON.`);
      }
    }

    for (const { pack, csv } of results) {
      const csvPath = path.join(DIST_DIR, `${pack.id}.csv`);
      if (!fs.existsSync(csvPath)) {
        syncErrors.push(`Missing dist CSV for "${pack.id}". Run --export.`);
        continue;
      }
      const actual = fs.readFileSync(csvPath, "utf8");
      if (actual !== csv) {
        syncErrors.push(
          `Out-of-date dist CSV for "${pack.id}". Run: node scripts/vocabulary-packs.mjs --export`
        );
      }
    }

    if (syncErrors.length > 0) {
      console.error("Sync check failed:");
      for (const err of syncErrors) {
        console.error(`  - ${err}`);
      }
      process.exit(1);
    }

    console.log(
      `OK: ${results.length} vocabulary pack(s) validated and synced (${results.reduce(
        (sum, r) => sum + r.pack.entries.length,
        0
      )} total entries).`
    );
  }
}

main();
