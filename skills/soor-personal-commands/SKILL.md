---
name: soor-personal-commands
description: Configure SOOR personal deterministic transcript transformations in `~/.config/soor/soor.config.ts`. Use when the user wants to add or change custom text transformations for the SOOR voice app.
license: MIT
---

# SOOR Personal Transformations

SOOR runs `~/.config/soor/soor.config.ts` itself, in an embedded JavaScript
engine. There is no package to install and no build step.

1. Check for `~/.config/soor/soor.config.ts` (or `soor.config.js`). Edit any existing legacy `hex.config.ts` or `hex.config.js` in place. If no config exists, ask the user to open SOOR's Modes pane and choose Create Config,
   or run `soor commands init` if the `soor` CLI is available.
2. Read `~/.config/soor/AGENTS.md` for the current API and limits, and
   `soor.d.ts` (legacy `hex.d.ts`) for exact types. SOOR owns both and rewrites them; do not edit
   them.
3. Edit only the config and files it imports. Relative modules, `@soor/commands`,
   `node:util` and `node:child_process` are available. Fetch and subprocess
   access require approval for the exact config contents. Avoid shell strings.
4. Use `defineSoorConfig` from `@soor/commands` and declare pure `transformations`
   entries (`{ id, name, description?, transform(text, context) }`).
5. Transformations must be selected in the mode's Transformations section.
   They run after mode corrections and optional AI rewriting, not for meetings.
6. Run `soor commands check` (macOS) after editing. It loads the config as SOOR
   does and prints what it registers or the error with file, line, and column.
   Optionally type-check with `npx -y -p typescript tsc` in `~/.config/soor`. A
   running SOOR reloads the config on save and shows load errors in Modes'
   Transformations section.

Completion criterion: the requested behavior is represented in the config,
`soor commands check` succeeds (or, without the CLI, the reload succeeded in
SOOR), and any verification gap is reported.
