---
name: soor
description: Read SOOR's local Khmer/English dictation history and meeting transcripts, manage SOOR's Notion-style Skill Library (~/.config/soor/skills/*.md), or drive SOOR dictation, vocabulary, settings, and models from the command line. Use when asked what was said in a meeting, for bilingual Khmer/English transcripts or notes, to search past dictations, to add or edit custom AI skills for SOOR's floating selection pill, or to teach SOOR a name or Khmer term it mishears.
---

# SOOR

SOOR is a Khmer-first bilingual voice and AI productivity appliance for macOS (built on Hex): local & signature Khmer/English dictation, no-bot meeting transcription with multi-turn speaker diarization, floating selection-pill AI quick actions, a Notion-style Skill Library, and a read-only MCP server.

## Check status

```sh
soor --version
soor status --json
```

`soor status --json` reports SOOR's live state, active speech model, and OS capabilities. Read-only commands (`history`, `meetings`, `mcp`) work without a running app.

## Read meetings (with multi-turn diarization)

```sh
soor meetings list --since 7d --json          # ids, titles, times, durations
soor meetings show latest --md                # full transcript as Markdown
soor meetings show <id> --from 12:30 --to 18:00 --md
soor meetings chapters latest --json          # topics with time spans
soor meetings search 'release schedule'       # ranked passages across meetings
soor meetings search --meeting latest 'plan'
soor meetings show latest --srt > call.srt
```

- `latest` refers to the newest finished meeting.
- When Labs > Speaker diarization is enabled, rapid back-and-forth remote speaker turns are split automatically via Viterbi multi-turn diarization.
- Every command supports `--json` for stable structured output.

## Read dictation history

```sh
soor history --since 3d --json
soor history --since 7d --search 'khmer' --json
soor history --app 'Telegram' --grep 'meeting' --json
soor history stats --since 7d --json
```

History retains 7 days by default (up to 10,000 entries or 16 MiB) and stores text only. Do not run `soor history clear --yes` unless explicitly asked.

## Manage SOOR Skill Library (`~/.config/soor/skills/*.md`)

SOOR's floating selection pill and Skills sidebar tab load plain Markdown files from `~/.config/soor/skills/*.md` with minimal YAML frontmatter:

```markdown
---
name: Bilingual Executive Summary
description: Summarize Khmer or English text into crisp bullets
effort: low
pinned: true
---
Summarize <selection> into 3-5 concise bullet points in the same language (Khmer, English, or mixed).
Keep technical terms in English. Output ONLY the summary.
```

- `effort`: `low` (fast `gemini-4-hydrogen-low`) or `medium` (`gemini-4-hydrogen-medium`).
- `pinned`: `true` pins the skill directly in the floating selection pill menu.
- Long skills are automatically distilled into compact micro-prompts so fast models stay accurate on `<selection>`.

## Local HTTP API (output processing)

When SOOR's local API is enabled, you can run SOOR's Global mode output processing on existing text:

```sh
curl -sS -X POST "http://127.0.0.1:<port>/processing?process=global" \
  -H "Content-Type: application/json" \
  -d '{"text":"..."}'
```

## Manage vocabulary & settings

```sh
soor vocabulary list --json
soor settings get <key>
soor settings set <key> <value>
```

These commands go through the running SOOR app and persist cleanly to `settings.json`.
