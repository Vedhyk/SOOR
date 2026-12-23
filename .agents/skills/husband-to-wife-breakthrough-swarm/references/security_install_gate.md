# Security & Quality Gate for Auto-Discovered MCPs / Plugins / Skills

When `donsetch` finds a missing MCP server, plugin, or skill online, NEVER install or execute it blindly. Pass all 3 checks first:

1. **Reputation & Freshness Check:**
   - Confirm active maintenance (recent commits/releases, real community usage/issues, legitimate publisher). Flag abandoned or brand-new unvetted repos.
2. **Source & Prompt Audit:**
   - Read `SKILL.md`, `package.json` / `Cargo.toml` / `pyproject.toml`, and executable `scripts/`.
   - Reject anything with obfuscated code, unexpected outbound exfiltration, credential harvesting, or destructive shell commands.
3. **Explicit User Approval:**
   - Present a short summary (name, repo URL, exact problem it solves, permissions/deps, install command) in the user's preferred language and wait for confirmation before installing.
