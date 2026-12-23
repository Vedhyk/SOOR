# Phase 0: Prompt Improvement & Boundary Classification

Never jump straight into edits. Rewrite the raw request into this compact spec first:

1. **Core Goal:** Exact behavior or fix required (one crisp sentence).
2. **Repo Contract:** Read `AGENTS.md` (if present). Note exact check wrapper, test runner, and prohibited commands.
3. **Constraints:** Language, runtime, OS, performance target, backward compatibility, and non-goals.
4. **Task Type:** Pick one for `score_candidates.py` Hard Veto rules:
   - `code_only` — pure logic/refactor/build (unit/integration tests suffice)
   - `media` — audio/video/TTS/codec/subtitle (`ffprobe` or real playback check required)
   - `ui` — frontend/desktop UI (real browser/app render check required)
   - `network` — API/WebSocket/scraper/proxy (real endpoint E2E check required)
5. **Constraint Boundary Classifier:**
   - **Internal Code Bug:** Logic, state, typing, concurrency, or query bug inside our repo.
   - **External Boundary:** Upstream host deprecation, protocol/header change (`Range:`, `Referer`), WAF/TLS block (`403/412/567`), CDN ACL, decryption token, or dead 3rd-party API (`401`).
   - *Rule:* Never "fix" an External Boundary with `retry`, `sleep`, `backoff`, or `cooldown`.
6. **Measurable Success Criteria:** Exact command and Before → After threshold that proves completion.
7. **Capability Gap Check:** Verify MCP stack (`semble`/`gitnexus`, `rust-analyzer-mcp`/`rustdocs-mcp`/`context7`, `donsetch`). If a critical MCP/skill is missing, search via `donsetch` and run `./security_install_gate.md` before installing.
8. **Tier Routing:**
   - **Tier 1 (Simple):** Single file, clear internal cause, low blast radius → Fix directly, verify, report.
   - **Tier 2 (Breakthrough Swarm):** Multi-file, unknown cause, 2-strike repeat, or external boundary → Initialize `.agents/scratch/swarm_memory.md` and run full Swarm.
