# Security

## Reporting

[Report it privately on GitHub](https://github.com/developerz-ai/spec-lang/security/advisories/new). Please open no public issue for it. Say which version (`spec-lang --version`), and give the smallest program or steps that show it.

Nobody promises a time to answer. The report goes to the owner of the repository; a fix is a new version, and the advisory names you unless you ask it not to.

## What counts

| Where | A vulnerability is |
|---|---|
| **The interpreter** | a program that reaches outside while it is only checked: `test`, `run`, `repl`, `prove`, `view`, `lsp` or the playground reads or writes a file that is neither the project's, a library's nor the cache's, runs a command of the machine, or uses the network. Somebody else's program must be safe to check |
| **A printed app** | one that lets something through which the program refuses, or shows what it hides: an `@access`, a `@guard`, a claim of a type, a label such as `@secret`; one that loses or mixes up what it stored |
| **A false "proven"** | `spec-lang prove` prints `proven` for a claim that some input breaks |
| **The servers** | `spec-lang mcp` or `spec-lang lsp` changes a file outside the project it serves |
| **What we hand out** | the installer, the release workflow or its attestations, the setup action, a workflow of this repository that a pull request can misuse |

Some commands call others on purpose. `diff` and `--since` call `git`, and `build` for C++ calls `clang-format`. `test --on <language>`, `bench` and the `bin/build` of a printed app call that language's compiler and run the printed code, which calls whatever a `foreign` body names.

A wrong answer that lets nobody do anything is a bug and belongs in [a public issue](https://github.com/developerz-ai/spec-lang/issues/new?template=wrong-answer.yml). So does a program that makes a check take long or run out of memory.

## Which versions get fixes

The newest one. [Stability](docs/STABILITY.md#security-fixes) has the table for the time after 1.0.0.

## Limits

No outside audit of the toolchain, the prover's kernel or the printed code has been made.
