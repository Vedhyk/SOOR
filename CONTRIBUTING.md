# Contributing to SOOR

Thank you for helping improve bilingual Khmer and English voice-to-text for everyone.

## 5-Minute Contributions (No Rust Required)

You do not need to install Rust, Xcode, or Android Studio to make a meaningful contribution to SOOR.

### 1. Community Vocabulary Packs

SOOR uses vocabulary packs to fix common speech-to-text mistakes for Khmer terms, Cambodian place names, banking acronyms, and technical jargon.

- Browse existing packs in [packs/vocabulary/](packs/vocabulary/) and read [packs/vocabulary/README.md](packs/vocabulary/README.md).
- Pick an open `good first issue` with the `vocabulary-pack` label, or propose a new domain using the **Vocabulary Pack Request** issue template.
- Edit or add a JSON pack in `packs/vocabulary/<id>.json`, then regenerate and verify the CSV export with Node.js 18+:

```bash
node scripts/vocabulary-packs.mjs --export
node scripts/vocabulary-packs.mjs --check
```

- Open a Pull Request. The `validate-packs` CI workflow checks your JSON and CSV automatically.

#### របៀបចូលរួមចំណែកដោយមិនបាច់ compile Rust (Khmer Quickstart)

អ្នកអាចចូលរួមបន្ថែមពាក្យខ្មែរ ឬពាក្យបច្ចេកទេសដែល ASR ច្រើនស្តាប់ច្រឡំ ទៅក្នុង `packs/vocabulary/<id>.json` រួចរត់ `node scripts/vocabulary-packs.mjs --export` និង `node scripts/vocabulary-packs.mjs --check` ដើម្បីបង្កើតឯកសារ CSV ហើយបើក Pull Request បានភ្លាមៗដោយមិនចាំបាច់ build Rust ឡើយ។

### 2. Documentation & Khmer UI Copy

- Fix typos, clarify setup steps, or improve Khmer translations in `docs/` and `src/desktop/i18n/`.
- Follow the terminology and design rules in [docs/design-system.md](docs/design-system.md) and [docs/soor-khmer.md](docs/soor-khmer.md).

## Code Contributions (Rust / TypeScript SDK / Mobile)

If you are modifying Rust core, desktop UI, the TypeScript SDK, or mobile clients:

1. Read [AGENTS.md](AGENTS.md) for architecture invariants and rules.
2. Build and test using the repository wrapper rather than raw `cargo test`:
   ```bash
   scripts/check
   ```
3. See [README.md](README.md#development) and [docs/test-builds.md](docs/test-builds.md) for platform-specific setup (macOS, Windows, Linux, iOS, Android).

## Pull Request Checklist

- Keep changes focused on one topic per Pull Request.
- For vocabulary pack changes, include both the updated `.json` file and the generated `packs/vocabulary/dist/<id>.csv`.
- Do not include emoji in source files, vocabulary packs, documentation, or commit messages.
- Verify relevant checks pass locally before requesting review.

## Code of Conduct

Be respectful, constructive, and welcoming to contributors of all experience levels. Harassment, discrimination, or bad-faith behavior is not tolerated.
