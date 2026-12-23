# AI-first scorecard

> This card is the repository's own — established by the developerz.ai maintainer agent for the maintainers of this repository; each onboarding run rewrites the file whole, the latest run wins, and the same card is stored on the platform.

- Run: `run_9274353f53ac4289a5c97af5d89630c3`
- Computed: 2026-12-23T22:43:30.654Z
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

## `scripts` — ok

- bin/setup already present, left alone
- bin/dev established
- bin/check already present, left alone
- bin/stop established
- down: ./bin/stop (bin)
- ./bin/setup exited 0 at head (1.1s)

## `wiring` — ok

- .mcp.json already present, left alone

## `commands` — ok

- .claude/commands already present, left alone

## `access` — gap

- asked for 0 credentials

## `layout` — gap

- migration to the house layout filed as tasks
- packages/cli: 1 move(s) planned as one task
- packages/control: 1 move(s) planned as one task
- packages/core: 1 move(s) planned as one task
- packages/desktop: 1 move(s) planned as one task
- packages/embedded: 1 move(s) planned as one task
- packages/errors: 1 move(s) planned as one task
- …and 14 more

## `smoke_test` — unprovable

- src/crates/lir/tests/agree.rs in the repository
- ./bin/check at head: red, exit 1 (23.2s)

## `env_example` — gap

- nothing recorded

## `agents_md` — ok

- AGENTS.md already present, left alone

## `per_workspace_brains` — ok

- src/CLAUDE.md already present, left alone
- pocs/CLAUDE.md established
- editors/CLAUDE.md established
- play/CLAUDE.md established

## `docs_readme` — ok

- docs/README.md already present, left alone

## `gate_proved` — unprovable

- ./bin/check at head: red, exit 1 (23.2s)
