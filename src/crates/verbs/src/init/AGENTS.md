# A spec-lang program

Rules, laws and tests are the source; `spec-lang build` prints the software from them. The language is in no training data, so read it before you write: `spec-lang explain language` is all of it in ten small programs.

## The loop

1. **Write** one thing: a type, a rule with a test of it, a law.
2. **Test**: `spec-lang test`. Nothing is built or started for it, so do it after every change. While you mend, `spec-lang test --fail-fast` ends at the first check that fails, the nearest to your change; what it did not run is not green, so at the end run all.
3. **Read** the first thing that is wrong. An error says what was expected and often the edit that mends it. A broken law comes with the calls that break it.
4. **Fix** it and go back to 2. A red check says that the rule or the check is wrong, not which: decide by what was asked for. A test or a law that asks for less, so that it is green, is the one wrong answer.

Before you say it is done: `spec-lang edges {decl}` shows what the program does at the limits of a rule, and `spec-lang ask` what nobody has decided. Put that to the person you work for. `spec-lang land <base>`, with the branch the change goes into, says whether it may: every check passes, and nothing is guaranteed less than there without a word on why.

## The tools

The same as commands and as the tools of `spec-lang mcp`, which this project has set up for the common agents.

| To | Do |
|---|---|
| look a word up, one of another language or the code of an error | `spec-lang explain <word>` |
| see what there is | `spec-lang view`: every declaration, a line each |
| read one, what names it and which checks reach it | `spec-lang view {decl}` |
| give it another name, everywhere | `spec-lang edit --rename {decl} --to {other}` |
| change a statement, a note, a case; add or take out a declaration | `spec-lang help edit` has each with an example |
| ask which mistake no check would notice | `spec-lang test --mutate {decl}` |

A file is a module, called by its path. `spec-lang.lock` says that this directory is the project and is written by the tool alone. Printed code lies in `out/` and is never edited.
