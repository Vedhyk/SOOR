---
name: husband-to-wife-breakthrough-swarm
description: >
  Use when solving hard, multi-file, flaky, or stuck engineering tasks
  (repeated errors, external API/WebSocket failures, anti-bot/WAF blocks,
  architecture pivots, or performance bottlenecks) where symptom patching failed
  and a measured >=90% breakthrough is needed. Combines Phase 0 Prompt
  Improvement, Baseline-First benchmarking, Constraint Boundary classification,
  2-Strike Pivot, 5-Whys/What-If Swarm research (semble/gitnexus,
  rust-analyzer-mcp/rustdocs-mcp/context7, donsetch), Orthogonal 3-Layer
  analysis with 1-3 isolated prototypes, and Hard-Veto script gating. Do NOT use
  for trivial typos, one-line renames, pure translations, or simple syntax Q&A.
---

# Husband-to-Wife Breakthrough Swarm (v4.1)

> **Path Rule:** Resolve `<SKILL_DIR>` to the folder containing this `SKILL.md` (e.g., `~/.gemini/antigravity/skills/husband-to-wife-breakthrough-swarm` or `.agents/skills/husband-to-wife-breakthrough-swarm`). Because `run_command` executes from the target repo root (`cwd`), always invoke helper scripts via `<SKILL_DIR>/scripts/...`, never bare `./scripts/...`.

## 1. Strict Language & Honesty Boundary
- **Human Output Only:** Match the user's global voice rule (default: warm Phnom Penh Khmer; **AI = `អូន`, user = `បង`; never self-refer as `បង`**) while keeping ALL technical terms, crates, symbols, file paths, CLI commands, and error logs in exact **English**.
- **Internal Artifacts (100% English):** Code, comments, git commits, `.agents/scratch/swarm_memory.md`, sub-agent briefings, and JSON artifacts stay in clean English.
- **Radical Honesty:** Report failed tests, compiler errors, vetoes, and uncertainty directly. Never hide errors or fake success.

## 2. Phase 0: Mandatory Startup (Always First)
1. **Read Repo Contract First:** Inspect the target repo's `AGENTS.md` (or equivalent docs) for repo-specific check wrappers, test runners, and invariants. Never assume raw commands (e.g., `cargo test` vs wrapper scripts).
2. **Sharpen Prompt & Classify Boundary:** Load [`./references/phase0_prompt_improver.md`](./references/phase0_prompt_improver.md) to produce `[Core Goal]`, `[Constraints]`, `[Measurable Success Criteria]`, `[Task Type: code_only|media|ui|network]`, and `[Constraint Boundary: Internal Bug vs External Boundary]`.
3. **Environment & Fallback Check:** Run `bash "<SKILL_DIR>/scripts/check_env.sh"`. Optional repo tools are reported as `[INFO]` / `[OPTIONAL]`, never hard failures.
   - `rust-analyzer-mcp` unavailable → fallback to `cargo check --message-format=json` (or repo wrapper).
   - `semble` / `gitnexus` unavailable → fallback to `rg` + `git log`.
4. **Missing MCP / Skill Self-Extension:** If a critical capability is missing, use `donsetch` to find top-rated maintained options and **pass all 3 checks in [`./references/security_install_gate.md`](./references/security_install_gate.md)** before installing anything.
5. **Tier Routing:**
   - **Tier 1 (Simple):** Single-file, clear root cause, low blast radius → Fix directly, verify with repo check wrapper, report. **Do NOT load `subagents.md` or spawn Swarm.**
   - **Tier 2 (Hard / Breakthrough):** Multi-file, stuck after 2 strikes, unknown root cause, external API/anti-bot block, or architecture pivot → Run `bash "<SKILL_DIR>/scripts/init_memory.sh"`, load [`./references/subagents.md`](./references/subagents.md) and [`./references/host_adapters/antigravity.md`](./references/host_adapters/antigravity.md), and execute Section 3.

## 3. Tier 2: Breakthrough Swarm Pipeline
All scratch files live in `.agents/scratch/` (never at repo root). **Single-Writer Blackboard:** ONLY the Parent Orchestrator writes `.agents/scratch/swarm_memory.md`; sub-agents return structured briefs to Parent.

1. **Check Existing Playbooks & Story History First:**
   - Check `docs/research/comfort-zone-breakthrough-stories.md` (if present in repo).
   - For API/WebSocket/proxy issues → load [`./references/playbooks/external_api_ws.md`](./references/playbooks/external_api_ws.md).
   - For downloader/403/412/567/paywall/DRM issues → load [`./references/playbooks/media_downloader_antibot.md`](./references/playbooks/media_downloader_antibot.md).
2. **Measure Baseline First:** Save real pre-fix numbers (latency, pass/fail, throughput, resolution) to `.agents/scratch/baseline.json` (example: [`./examples/baseline.example.json`](./examples/baseline.example.json)).
3. **Constraint Boundary & 2-Strike Stop Rule:**
   - Classify **Internal Code Bug** vs **External Boundary** (host migration, protocol/header, WAF, CDN ACL, decryption token, dead 3rd-party API).
   - If the same error hits **2 strikes** (or boundary is external), **STOP symptom patching immediately** — no extra `retry`, `sleep`, `backoff`, or `cooldown`. Run 5 Whys + What If? in `swarm_memory.md`.
4. **Parallel Discovery (Impact + Fresh External Deep-Read):**
   - **Internal:** Use `gitnexus` `impact` / `semble` (flag `HIGH`/`CRITICAL`/`UNKNOWN` blast radius) + `rust-analyzer-mcp` / `rustdocs-mcp` / `context7`.
   - **External:** Use `donsetch` across GitHub Issues/Discussions, Hacker News, Reddit, and official docs. Always check **commit/issue dates** (freshness) and apply **Selective Deep-Read**: verify relevance first, then inspect actual source code — never stop at `README.md`.
5. **3-Layer Orthogonal Analysis + 1–3 Isolated Prototypes (Token-Aware):**
   - Always analyze all 3 orthogonal layers (`tactical`, `structural`, `breakthrough`) in `swarm_memory.md`.
   - Prototype in isolated branches (`Workspace: "branch"` per [`./references/host_adapters/antigravity.md`](./references/host_adapters/antigravity.md)) or `tmp/` spikes using **Single-Variable Ablation**.
   - **Fast-Track Budget:** When upstream evidence identifies a clear single breakthrough fix (e.g., official host migration), you may prototype that candidate first; if it passes `benchmark_diff.py` (`IMPROVED`) + `score_candidates.py` Hard Vetoes with an explicit `fast_track_reason`, skip building throwaway prototypes. Otherwise compare 2–3 orthogonal prototypes.
6. **Real Benchmark Diff & Hard-Veto >=90% Gate (Independent Validator):**
   - Run:
     `python3 "<SKILL_DIR>/scripts/benchmark_diff.py" --baseline .agents/scratch/baseline.json --candidate .agents/scratch/candidate.json --output .agents/scratch/benchmark_diff.json`
     (example: [`./examples/candidate.example.json`](./examples/candidate.example.json)).
   - Validator (never the Builder) populates `.agents/scratch/candidates_eval.json` (example: [`./examples/candidates_eval.example.json`](./examples/candidates_eval.example.json)) and runs:
     `python3 "<SKILL_DIR>/scripts/score_candidates.py" .agents/scratch/candidates_eval.json --benchmark-diff .agents/scratch/benchmark_diff.json`
   - **Hard Vetoes (reject even if weighted >= 90):** `tests_passed < 100` (scoped), `diagnostics_clean < 100`, `has_baseline_comparison == false`, `benchmark_verdict` in `REGRESSED`/`MIXED_WITH_REGRESSION` (or mismatch against `--benchmark-diff`), `silent_downgrade_detected == true`, unresolved tool errors, or `real_e2e_verified == false` for `media`/`ui`/`network` tasks.
   - **Exit `2` (`TRIGGER_REANALYSIS_LOOP`):** Log failure root cause in `swarm_memory.md`, increment loop counter (max 3 loops), pivot via fresh 5 Whys + What If?.
7. **Circuit Breaker Escalation & Rollback (After Loop 3 Failure):**
   - Delete/revert failed prototype branches and `tmp/` spikes cleanly (never disturb pre-existing uncommitted work).
   - Mark `STATUS: ESCALATED` in `.agents/scratch/swarm_memory.md`.
   - Report concisely to the user: exact baseline, what 3 loops proved/disproved, remaining blocker, and the best decision fork.
8. **Winner Promotion: Pattern-Sweep, Prune & Ship Gate:**
   - **Correctness before speed:** Once 100% correct, layer performance optimizations (caching, pooling, prefetch).
   - **Pattern-Sweep:** Use `gitnexus`/`semble` + `rg` to push the winning default across all callers/entrypoints (add safe fallback net where needed).
   - **Prune:** Remove dead mirrors, unused workarounds, and losing prototype branches.
   - **Verify:** Run `gitnexus` `detect_changes` (if available) + repo's `AGENTS.md` check wrapper.
   - **Record:** Mark `STATUS: FINALIZED` in `swarm_memory.md` and append a Git-verified story if it was a real breakthrough.
