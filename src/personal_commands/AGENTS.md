# SOOR Custom Transformations

<!-- SOOR writes this file and replaces it when it changes. -->

This folder configures custom text transformations for SOOR. Edit `soor.config.ts` (or `soor.config.js`; keep only one). Existing `hex.config.ts` or `hex.config.js` files still work. Edit the existing file in place. SOOR manages the type declarations for `@soor/commands`.

SOOR runs the config in an embedded QuickJS engine and hot-reloads after local `.ts`/`.js`/`.json` edits (type annotations are erased in place; enums, namespaces, parameter properties, and `import x = require()` are unsupported). No Node, Bun, or npm packages are used.

- Allowed imports: `@soor/commands`, `node:child_process` (`exec`, `execFile`), `node:util` (`promisify`), and relative files (`./lib.ts`, `./data.json`).
- `fetch` and `node:child_process` run only after you approve the config in SOOR's Output pane (pass dictated text via `execFile` args/`input`, never a shell string).
- Check types locally with `npx -y -p typescript tsc`. Full contract, limits, and examples: https://anoma.ly/hex/docs/transforms

```ts
import { defineSoorConfig } from "@soor/commands"

export default defineSoorConfig({
  transformations: {
    "trim-whitespace": {
      name: "Trim whitespace",
      description: "Remove leading and trailing whitespace",
      transform: (text) => text.trim(),
    },
  },
})
```

Do not reuse built-in IDs (`lowercase`, `spongebob-case`, `no-trailing-punctuation`).
