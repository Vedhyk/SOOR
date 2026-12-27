# SOOR Community Vocabulary Packs

Community-maintained bilingual Khmer and English vocabulary packs for **SOOR**. Each pack is stored as clean JSON, validated against `packs/vocabulary/schema.json`, and exported to SOOR-compatible CSV files in `packs/vocabulary/dist/`.

## For SOOR Users: Import a Pack Today

1. Open `packs/vocabulary/dist/` and download any `.csv` file (or click **Raw** on GitHub and save as `.csv`).
2. Open **SOOR** -> **Settings** -> **Vocabulary** -> **Import CSV**.
3. Select the downloaded `.csv` file. SOOR merges new terms and `Sounds like` spellings automatically without overwriting your existing entries.

## For Contributors: Add Terms or a New Pack in 5 Minutes

You do **not** need Rust, Xcode, or Android Studio to contribute a vocabulary pack.

1. Fork this repository and edit an existing pack in `packs/vocabulary/<id>.json`, or copy one to create a new `<id>.json` file.
2. Follow these rules (enforced by CI):
   - `id` must be kebab-case and match the filename `<id>.json`.
   - Maximum `500` entries per pack, `64` characters per `term` or `sounds_like` spelling, and `16` `sounds_like` spellings per term.
   - Individual `sounds_like` items must not contain commas (SOOR splits CSV `Sounds like` on commas).
   - No duplicate terms (case-insensitive) and no emoji anywhere.
3. Regenerate the CSV and run the validator locally (requires Node.js 18+):
   ```bash
   node scripts/vocabulary-packs.mjs --export
   node scripts/vocabulary-packs.mjs --check
   ```
4. Open a Pull Request. The `validate-packs` GitHub Action will verify your JSON and CSV automatically.
