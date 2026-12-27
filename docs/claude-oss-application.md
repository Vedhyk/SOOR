# Claude for Open Source Program — Readiness & Application Kit

Reference: [Anthropic Claude for Open Source](https://www.anthropic.com/claude-for-oss-terms) (6 months of complimentary Claude Ultra for qualifying open-source maintainers and contributors).

## 1. Eligibility & Honest Readiness Tracker

Check each criterion against live `Vedhyk/SOOR` metrics before submitting. Never inflate or fabricate numbers.

| Program Track | Anthropic Threshold | Current Status (as of 2026-12-27) | Action Needed |
| --- | --- | --- | --- |
| **Community builders** (Primary target) | 20+ unique external contributors with merged PRs in the last 12 months | 0 external contributors (just launched Community Vocabulary Packs & `good first issue` kit) | Recruit and merge PRs from 20+ distinct GitHub users via vocabulary packs, docs, and i18n |
| **Maintainers & library authors** | 500+ dependent repos, 100+ dependent packages, or 200k+ monthly downloads | Not yet met | Optional future track if publishing `sdk/typescript` or Khmer text cleanup crate |
| **Active contributors** | 100+ merged PRs into repos you don't own in the last 12 months | 0 external merged PRs | Optional parallel track |
| **Critical infrastructure** | OpenSSF criticality score >= 0.4 | Not yet met | N/A |
| **Ecosystem gap ("quietly depends on")** | Fallback track for vital niche infrastructure | Strong narrative fit (open-source Khmer voice-to-text & cleanup) | Apply once real community adoption and external contributors are visible |

## 2. Community Growth Playbook (Reaching 20+ Real External Contributors)

1. **Zero-barrier onboarding**: Keep `packs/vocabulary/` JSON + `--export` + `validate-packs` CI green so Khmer linguists, students, and developers can merge a PR in 5 minutes without compiling Rust.
2. **Issue rotation**: Keep 10+ clear `good first issue` tickets open at all times; when one is claimed or merged, open the next domain pack or Khmer i18n task.
3. **Fast, welcoming reviews**: Review community PRs within 24 hours, thank contributors, and credit them in release notes.
4. **Targeted outreach**:
   - Share SOOR and its `good first issue` board in Cambodian developer communities (Telegram, Facebook dev groups, university CS clubs, Khmer NLP groups).
   - Tag issues clearly (`good first issue`, `vocabulary-pack`, `documentation`) for global first-time contributor aggregators.
5. **Real user adoption**: Link `packs/vocabulary/dist/*.csv` in desktop onboarding and release notes so SOOR users import community packs and report missing terms as issues/PRs.

## 3. Application Form Draft Answers

Update every `[UPDATE BEFORE SUBMITTING]` placeholder with verified live numbers right before applying.

### Project's reach and impact

> SOOR (`Vedhyk/SOOR`, MIT-licensed) is an open-source, bilingual Khmer and English voice-to-text application for macOS, Windows, Linux, iOS, and Android. Khmer is an under-resourced language in speech technology: standard dictation tools either lack Khmer support or fail on everyday Khmer-English code-switching. SOOR fills this ecosystem gap by combining local Whisper/Parakeet speech models, a Khmer language detector, Khmer-Latin spacing and cleanup rules, and community-maintained bilingual vocabulary packs (`packs/vocabulary/`) that export directly to SOOR-compatible CSV dictionaries.
>
> Current traction: `[UPDATE BEFORE SUBMITTING: X GitHub stars, Y unique external contributors with merged PRs in the last 12 months, Z total release downloads across macOS/Windows/Linux, and N community vocabulary pack entries]`.

### How will you use the subscription for your project?

> I will use Claude Ultra to accelerate core open-source development and community maintenance on `Vedhyk/SOOR`:
> 1. Reviewing and triaging external contributor Pull Requests (vocabulary packs, Khmer i18n, and cross-platform bug fixes).
> 2. Expanding Khmer-English ASR post-processing, Thai/Lao bleed filtering, and automated validation benchmarks (`docs/soor-validation.md`).
> 3. Maintaining cross-platform desktop/mobile parity across Rust, Swift, Kotlin, and the TypeScript SDK.

### Other info

> Repository: `https://github.com/Vedhyk/SOOR` (MIT License)
> Community Vocabulary Packs & Contributor Guide: `https://github.com/Vedhyk/SOOR/blob/main/CONTRIBUTING.md`
> `[UPDATE BEFORE SUBMITTING: Link to GitHub Insights -> Contributors showing 20+ contributors, or notable community milestones]`
