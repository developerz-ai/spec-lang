# AI-first scorecard

> This card is the repository's own — established by the developerz.ai maintainer agent for the maintainers of this repository; each onboarding run rewrites the file whole, the latest run wins, and the same card is stored on the platform.

- Run: `run_47af02690f314de2931b3852ca1e870d`
- Computed: 2026-12-26T10:37:09.835Z
- Proof: **unprovable** — `bin/check` did not run green at head on this box. Nothing in the repository’s own code was changed to force it; the excerpt below is the record.
- Score: 10 of 15 items ok

## `policy` — ok

- .dz/maintainer/maintainer.yml already present, left alone
- .dz/maintainer/reviewer.md already present, left alone

## `brain` — ok

- CLAUDE.md already present, left alone

## `roster` — ok

- .claude/agents already present, left alone

## `skills` — ok

- .claude/skills already present, left alone

## `scripts` — unprovable

- bin/setup already present, left alone
- Development entry point: `site/bin/serve` serves the built site in the foreground.
- bin/check already present, left alone
- Stop the foreground server with Ctrl+C; no root service wrappers are provided.
- ./bin/setup at head: red, exit 1 (0.0s)

## `wiring` — ok

- .mcp.json already present, left alone

## `commands` — ok

- .claude/commands already present, left alone

## `access` — gap

- landed 0 of 3 asked
- still missing: GITHUB_TOKEN, GITHUB_API_URL, HOMEBREW_TAP_KEY

## `smoke_test` — unprovable

- src/crates/cli/tests/fail_fast.rs in the repository
- ./bin/check at head: red, exit 1 (25.3s)

## `env_example` — ok

- .env.example established

## `agents_md` — ok

- AGENTS.md already present, left alone

## `per_workspace_brains` — ok

- src/CLAUDE.md already present, left alone
- scripts/CLAUDE.md established
- editors/CLAUDE.md established
- editors/zed/CLAUDE.md established
- play/CLAUDE.md established
- site/CLAUDE.md established
- pocs/chess/CLAUDE.md already present, left alone
- …and 7 more

## `docs_readme` — ok

- docs/README.md already present, left alone

## `gate_proved` — unprovable

- ./bin/check at head: red, exit 1 (25.3s)
