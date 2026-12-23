# Host Adapter: Antigravity Execution Wiring

Keep host-specific tool names isolated here so `SKILL.md` stays portable.

## 1. Real Sub-Agent Dispatch (No "Fake Swarm" in One Context)
Use Antigravity's native orchestration tools for Tier 2 tasks instead of role-playing all agents in a single prompt:
- **`define_subagent` / `invoke_subagent`:** Dispatch Researcher, Analyst, Candidate Builder, and Independent Validator as separate invocations.
  - **`Workspace: "branch"`** — Use for isolated candidate prototypes so edits never collide and losing approaches can be deleted cleanly.
  - **`Workspace: "share"`** — Use for read-only Analysts/Researchers or final winner promotion.
- **`run_workflow`:** Use when running parallel research + analysis stages before synthesis.
- **Single-Writer Blackboard:** Because `.agents/scratch/` is gitignored (invisible across branches) and concurrent writes in `Workspace: "share"` can clobber files, sub-agents return structured briefs directly to Parent. Only Parent updates `.agents/scratch/swarm_memory.md`.
- **Losing Branch Cleanup:** After `score_candidates.py` locks a winner (or on Loop 3 `ESCALATED`), delete/discard losing prototype branches and remove `tmp/` spikes without touching pre-existing uncommitted work.

## 2. Sub-Agent Briefing Template (CRITICAL)
In Antigravity, spawned sub-agents / workers do **NOT** automatically inherit MCP configs, `AGENTS.md`, or loaded skills. Every `invoke_subagent` prompt (or `agy-fast` worker call) MUST explicitly pass:

```markdown
## Sub-Agent Briefing
- **Role:** <Analyst | Researcher | Candidate Builder | Independent Validator>
- **Goal & Success Criteria:** <1-2 lines from Phase 0 spec>
- **Repo Root & Resolved `<SKILL_DIR>`:** <exact repo root path> | <exact skill dir path>
- **Repo Invariants (from AGENTS.md):** <exact check wrapper, forbidden commands>
- **Allowed / Required Tools:** <explicitly list MCPs needed, e.g., gitnexus, rust-analyzer-mcp, donsetch, context7, chrome-devtools-mcp>
- **Constraint Boundary:** <Internal | External>
- **Hard Rules:** English internal artifacts; do NOT edit `.agents/scratch/swarm_memory.md` directly (return structured brief to Parent); zero silent downgrades/fallbacks; report exact tool errors; stop at Strike 2 on repeated error signature.
- **Expected Output Format:** <compact JSON or structured bullet brief with evidence paths/links/commit dates>
```

## 3. Optional Speed & Verification MCPs
- **`agy-fast_fast`:** Useful for batched fast file search/edit/check passes on well-scoped work.
- **`chrome-devtools-mcp` / `lightpanda`:** Preferred for real browser/UI/paywall verification on `ui` and `network` tasks (catches broken web sources or blank renders unit tests miss).
