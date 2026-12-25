# spec-lang for coding agents

A Claude Code plugin, and the same skill for every agent that reads [Agent Skills](https://agentskills.io/specification). It needs `spec-lang` 1.0.0 or later on the `PATH`, or one built from this checkout: see [install](../../README.md#try-it).

```text
/plugin install spec-lang --marketplace developerz-ai/spec-lang
```

| Part | Does |
|---|---|
| [`skills/slg/SKILL.md`](skills/slg/SKILL.md) | the loop, and what is written otherwise than in other languages; `/spec-lang:slg`, or by itself when a `.slg` file is met |
| `.mcp.json` | starts [`spec-lang mcp`](../../src/README.md#tools-for-an-agent) in the project |
| `.lsp.json` | definition, references and hover of `.slg` files from [`spec-lang lsp`](../../editors/README.md) |
| `hooks/`, `scripts/test-on-save.sh` | after `Write` or `Edit` of a `.slg` file `spec-lang test --fail-fast` runs; the errors, or the first check that fails and how many were not run, go back to the model, green says nothing |

## Another agent

A project that `spec-lang init` made has the server set up for Claude Code, Copilot, Cursor, Codex and Gemini CLI, and an `AGENTS.md` with the loop. The skill is a folder: put `skills/slg/` into `.agents/skills/` of a project, or into the folder your agent reads. This repository has it so: `.agents/skills/slg` and `.claude/skills/slg` are links to the one here.

## Limits

- It was checked with `claude plugin validate`, and its parts one by one; no session of a model has been measured with and without it.
- The hook shows one failure at a time, the nearest to the change; the next one shows after the next change. Where none fails it runs every check that the change can have broken. Where that takes longer than a minute it is ended and says nothing.
- The hook does not see what a shell command or the tool `edit` writes. `edit` tells the outcome itself.
- A project below the directory in which the session began is tested by the hook, and not served by the tools: start in the project.
- The files are for a shell; on Windows the hook needs Git Bash.
