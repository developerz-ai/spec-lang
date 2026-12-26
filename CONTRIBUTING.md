# Contributing

From a clone to a merged change. Written for people and for coding agents; an agent reads [AGENTS.md](AGENTS.md) too, which has the same rules shorter.

## What helps most

| | |
|---|---|
| A program that gets a wrong answer | [report it](https://github.com/developerz-ai/spec-lang/issues/new?template=wrong-answer.yml). A silent wrong answer is the worst defect here, and a small program that shows one is worth more than a patch |
| A form of the language you miss | [say what you wanted to write](https://github.com/developerz-ai/spec-lang/issues/new?template=missing-form.yml). Look at [what runs](docs/idea/README.md#what-runs) first: it may be designed and refused today |
| A page that is wrong or cannot be followed | [say where](https://github.com/developerz-ai/spec-lang/issues/new?template=docs.yml), or send the mend |
| Code | start with a [good first issue](https://github.com/developerz-ai/spec-lang/labels/good%20first%20issue). For something large, open an issue before you write it |

A vulnerability goes to [SECURITY.md](SECURITY.md), not to an issue.

## Set up

```bash
git clone https://github.com/developerz-ai/spec-lang && cd spec-lang
bin/setup          # names each tool that is missing and the line that brings it; builds nothing
bin/toolchain      # builds spec-lang once and prints where it is
bin/check docs     # one area; `bin/check --list` says what each leg proves
```

`bin/setup` ends with an error while Bun, uv, Rust, cargo-nextest, a C compiler, clang-format or ShellCheck is missing (`✗`): run the lines it gives, and it again. What only some legs need, Ruby, CMake, raylib's headers, it names too (`!`); go on without, and `bin/check` leaves those legs to CI. Prose needs Bun and uv alone.

From a bare Debian 13 with git to the first test took two minutes: 17 s for the lines of `bin/setup`, 84 for `bin/toolchain`, 3 for `bin/check docs`, 13 for `bin/test engine timer`. The whole gate, without `same`, took 35 minutes there, and 89 on Ubuntu 24.04 with every tool that `bin/setup` names but Docker. That was once, on 2026-12-25, on a machine of GitHub with four cores and its network; [a workflow](.github/workflows/clone.yml) does it every week there and on Ubuntu 24.04. On macOS and Windows nobody has tried to work on the repository.

## Make a change

| You change | Read first | Ask while you work |
|---|---|---|
| the toolchain, `src/` | [its rules and its map](src/CLAUDE.md) | `bin/test <crate> <filter>`, then `src/bin/corpus <program>` |
| what a message says | [the codes](src/crates/diag/codes.md), then [how a case is written](src/golden/README.md): the message stands in `src/crates/`, in words you can search for | `GOLDEN=<CODE> bin/test cli golden`, then `bin/check docs rust-lint`. CI asks the rest, which takes long: every leg that runs the toolchain reads it |
| what a form means | [the language card](docs/idea/01-language-card.md): it is changed first, then the docs that use it | `src/bin/corpus <program>` |
| a printed language | the README of its printer, `src/crates/emit-*/` | `src/bin/corpus <program> --target rust` |
| a library, `libs/` | [how a library is made](libs/README.md) | `src/bin/corpus <a program that uses it>` |
| a proof of concept, `pocs/` | the `CLAUDE.md` in its folder | its `bin/check` |
| prose | [the rules](CLAUDE.md#rules) | `bin/check docs` |

`bin/watch` runs on every save what reads the file you saved.

What a change must have:

- **Something that fails without it.** For a form of the language that is a program in [`src/corpus/`](src/corpus/README.md), which asks the interpreter and every printer. For a message it is a case in [`src/golden/`](src/golden/README.md).
- **No guess.** A form that is not built is refused with `E-UNSUPPORTED` at its place. Where the docs allow two behaviours, choose one and write it under "Open choices" in [src/README.md](src/README.md#open-choices-the-engine-made).
- **The docs with it**: [the status table](docs/idea/README.md#what-runs) when a form begins to run, and what else it makes untrue.
- **No number without its method**, and nothing private: no home directory, host, client or address. The gate looks for these.

A new form of the grammar, or another choice that is hard to take back, needs a [decision record](docs/decisions/README.md) in the same pull request. A domain never gets grammar of its own; it gets a library.

## Send it

1. `bin/check` runs every leg that reads a file you changed since `main`, and `bin/check --fix` first mends layouts and printed code. It says before it begins how long about. After a change of the toolchain that is most of them, so name those you need meanwhile. `bin/check --force` runs all: more than an hour on four cores.
2. Open a pull request from a branch or a fork. The title says what and why, like `fix(emit-ruby): a map keeps its order after a removal`.
3. CI runs the same legs, those whose inputs changed. The job `check` is the one that must be green.
4. [developerz.ai](README.md#maintained-by-developerzai) reviews it within the pull request. Mend what is right, and answer what is not with the reason; a finding is no order. `bin/pr threads` and `bin/pr failures` list what is open.
5. The owner merges, as one commit.

Changes written by a model are welcome and are judged the same. Whoever opens the pull request has read it and answers for it.

What you send is under the [MIT licence](LICENSE) of the project.

## Who decides

[@sebyx07](https://github.com/sebyx07) owns the project, decides what lands and makes the releases. Reviews, from people and from developerz.ai, are advice to that decision. Choices about the language are made in the open: by the [card](docs/idea/01-language-card.md), else by a [decision record](docs/decisions/README.md) that says what was turned away and when to ask again. If more people come to carry the project, this paragraph changes first.
