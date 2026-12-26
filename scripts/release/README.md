# A release

One file for each system, the editor extension, the packages for npm, the Homebrew formula, their sums, what is in them, and a signed statement of which workflow built them. [`release.yml`](../../.github/workflows/release.yml) makes it from a tag; a person publishes it; [`publish.yml`](../../.github/workflows/publish.yml) takes it to npm and Homebrew where the owner has switched that on.

| File | Does |
|---|---|
| `build.sh <target> <dir>` | builds the one binary for a target, tries it, packs it |
| `try.sh <spec-lang>` | the first five minutes with a binary: `init`, a green run, a call, an app printed, a mistake found |
| `first.sh <url>` | the first ten minutes of a stranger, by the install line below and what each command says comes next: a mistake told, the first lesson, README.md's own first app in every language that is asked for; how long each took |
| `editor.sh <dir>` | packs [`editors/vscode`](../../editors/README.md#vs-code) |
| `bundle.sh <release> <packages>` | the built files become a release: the installers, `sbom.sh`, `sums.sh`, `npm.ts`, `homebrew.ts`, `changelog.ts` |
| `install.sh`, `install.ps1` | what a user runs: the file for the machine, checked against its sum, put into place |
| `try-npm.sh`, `try-brew.sh` | installs what npm and Homebrew would get, from a registry and a tap on this machine |
| `publish-npm.sh <tag>` | puts the packages of a published release on npm, all or, where one is not right, none: `publish.yml` runs it, and [somebody the first time](#npm) |
| `version.sh`, `bump.ts <version>` | the version of this commit, from `src/Cargo.toml`; and setting it there and where it is repeated |
| `promises.ts`, `promised.json` | what people and programs go by, as the last release had it: codes, words, names, notes, options, tools, the keys of `--json` ([stability](../../docs/STABILITY.md)) |
| `promised.ts` | whether all of that is there still, and what is new; the leg `promises`. `ask.ts` has its questions, `replies.ts` takes the answers apart. Before 1.0 what is meant to go goes with `--write` |
| `keep.ts` | a program, a lock file, a ledger and a store of this version, for the later ones to read: [`src/kept/`](../../src/kept/README.md) |
| `licenses.ts`, `musl.txt` | `LICENSES.txt` in every archive and package: the crates inside, Rust's standard library and musl, each with its notices |
| `compare.ts` | what the same work costs with several binaries: [the allocator](#the-allocator-on-linux) |
| `platforms.ts` | the machines there is a release for, and what npm calls them |

| System | Target | Built and tried on |
|---|---|---|
| Linux, static | `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl` | Ubuntu 24.04 of each; the installer on Debian 13, Ubuntu 22.04, Fedora 43 and Alpine 3.22 |
| macOS | `x86_64-apple-darwin`, `aarch64-apple-darwin` | macOS 15 of each |
| Windows | `x86_64-pc-windows-msvc` | Windows Server 2025, in Git Bash, PowerShell 5 and 7: the tool itself. [Printed apps do not run there](../../docs/STABILITY.md#where-it-runs) |

## To make one

1. Write in [`CHANGELOG.md`](../../CHANGELOG.md) what has changed, under `## [<version>] - unreleased`. Its section becomes the notes.
2. `bun scripts/release/bump.ts <version>` writes the version into `src/Cargo.toml`, the lock file and the manifests of the editors, and today's date into the changelog; a test holds them together. Then it builds the toolchain, asks it for what it promises, writes `promised.json` and `src/kept/<version>/`, and says what is new, for the changelog. It ends with 1 where something is gone that this major version promised. Land it.
   For the first release also put the install line of step 5 at the head of "Try it" in [`README.md`](../../README.md), which has the way from the source until then. The rehearsal installs by the line it finds there.
3. Rehearse that commit, below.
4. Tag it `v<version>` and push the tag. The workflow refuses a tag that names another version, attests every file, and leaves a draft.
5. Read the draft, then publish it. From then on this works on Linux, macOS and in Git Bash:

```bash
curl -fsSL https://github.com/developerz-ai/spec-lang/releases/latest/download/install.sh | sh
```

and this in PowerShell: `irm https://github.com/developerz-ai/spec-lang/releases/latest/download/install.ps1 | iex`.

Whoever wants to know who built a file, or what is in it: `gh attestation verify spec-lang-<target>.tar.gz --repo developerz-ai/spec-lang`, with `--predicate-type https://cyclonedx.org/bom` for the second.

## When a release is broken

Until the draft is published nobody has it: delete the draft and the tag (`gh release delete v<version> --cleanup-tag`, which takes an administrator), mend, and tag again. A job that failed for the network is run again as it is, `gh run rerun <run> --failed`.

Once it is published, its files and its tag stay as they are, and so does its number, also when it is deleted. What is broken is mended by the next patch version, made as any other. Until that is out:

| Where | Nobody new gets it | Whoever has it |
|---|---|---|
| the install lines | `gh release edit v<before> --latest`. For the first release, which has none before it: `gh release edit v<version> --prerelease`, and the lines end with an error instead | the notes, which can still be changed, say at the top what is wrong |
| the site | `gh workflow run pages.yml --ref main`, after that | |
| `cargo binstall --git`, `cargo install --git` | they take what `main` says: the next version there | |
| npm | `npm dist-tag add @developerz.ai/spec-lang@<before> latest` | `npm deprecate @developerz.ai/spec-lang@<version> "<what is wrong>"`. To unpublish works for 72 hours, and frees no number |
| Homebrew | in the tap, `git revert` of its last commit | `brew upgrade` once the next one is out |
| VS Code Marketplace, Open VSX | the next version; "Unpublish" hides the extension as a whole | |

A fault of security gets an advisory too: Security, "Report a vulnerability", as [SECURITY.md](../../SECURITY.md) has it.

## A rehearsal

It builds, packs, installs and tries everything on every system and publishes nothing. No push starts one; somebody asks:

| Where | How |
|---|---|
| For the files as they stand | `bin/try --release`: publishes them on a branch `try/<name>` for as long as it runs |
| On a pull request | put the label `release-dry-run` on it: `gh pr edit <number> --add-label release-dry-run`. The run is of the pull request as it stands then. For another, take the label off and put it on again; that ends one that still runs |
| On a branch | `gh workflow run release.yml --ref <branch>`, or "Run workflow" on the page of the workflow |

`gh run watch` follows it. Its files are the artifacts `release` and `packages` of the run, for seven days.

## npm

`npx @developerz.ai/spec-lang init hello` runs it from there. `npm.ts` makes that package, a small program that starts the one of the machine, and one with the binary for each machine, `@developerz.ai/spec-lang-linux-x64` and so on, of which npm installs one. None runs anything when it is installed. The name stands in `npm.ts`, and a test finds where the docs repeat it.

**The first release goes up by hand**, once it is published on GitHub: npm trusts a workflow for one package at a time, and only for one that exists. Whoever does it is in the organisation `developerz.ai` on npmjs.com and has two-factor authentication:

```bash
npm login
scripts/release/publish-npm.sh v<version>
```

Before anything goes up it looks at all of it: `release.yml` has built each file from the commit of that tag, the files are the starter and the programs it names, each once and of that version ([`npm-set.cjs`](npm-set.cjs)), and npm has nothing else under one of these names and this version. Then it publishes the five programs, waits until npm serves them, which takes minutes, publishes the starter and waits for that. npm may ask for the second factor at each. One that broke off is run again and goes on, also when npm has taken a package and does not serve it yet.

**The ones after it go up by themselves** when a release is published, with provenance and without a password. To switch that on, on the day of the second release and not before, for npm drops a trust that no publish has used within two days:

```bash
for package in $(bun scripts/release/npm.ts --names); do
  npm trust github "$package" --repository developerz-ai/spec-lang --file publish.yml --environment npm --allow-publish --yes
done
```

That takes npm 11.15. Then make here, under Settings, an environment `npm` that takes tags `v*` alone, and the variable `PUBLISH_NPM` with the value `true`.

## Homebrew

`homebrew.ts` writes the formula from the sums. Once, and before the release that is to be the first there: make a public repository `homebrew-tap` in the organisation, with a README, for an empty one cannot be checked out. Give it a deploy key that may write, put its private half here into the secret `HOMEBREW_TAP_KEY` of an environment `homebrew`, and set the variable `HOMEBREW_TAP` to `developerz-ai/homebrew-tap`. Then `brew install developerz-ai/tap/spec-lang` follows each release. Until then the formula is a file of the release.

## Cargo

`cargo binstall --git https://github.com/developerz-ai/spec-lang spec-lang-cli` gets the file of the release instead of building it: `[package.metadata.binstall]` in [the crate](../../src/crates/cli/Cargo.toml) says where it is. `cargo install --locked --git ..` builds it, which the rehearsal does too. The crates are not on crates.io.

## In somebody else's workflow

```yaml
name: spec
on: [push, pull_request]
permissions:
  contents: read
jobs:
  test:
    runs-on: ubuntu-latest # or macos-latest, windows-latest
    steps:
      - uses: actions/checkout@v7
        with:
          fetch-depth: 0 # `land` reads what the change is made of
      - uses: developerz-ai/spec-lang/.github/actions/setup@v1.0.0 # or the full commit
      - run: spec-lang fmt --check .
      - run: spec-lang test --deny warnings
      - if: github.event_name == 'pull_request'
        shell: bash
        run: spec-lang land "origin/$GITHUB_BASE_REF" # red when the change weakens a rule, a law or a test and no commit says why
```

[The action](../../.github/actions/setup/action.yml) takes the release of the version it is used at, or `version:`, checks its sum and its attestation, and puts it on the `PATH`. Its output `version` is what `spec-lang --version` says.

## The allocator on Linux

The binary for Linux is static, on musl, so that it runs on every distribution. musl's own allocator has one lock for all threads, and `spec-lang test` uses every core. So the released binary holds [mimalloc](https://github.com/microsoft/mimalloc) 2: the feature `mimalloc` of `spec-lang-cli`, which `build.sh` switches on for musl alone. It is C, so what is built from the source goes without it and needs no C compiler.

`test pocs/<name>/src --no-cache` with 4 jobs on 4 cores, five runs of each binary in turns: the median, and from the least to the most.

| Program | Machine | glibc, s | mimalloc, s | glibc, MB | mimalloc, MB |
|---|---|---|---|---|---|
| `sheet` | x86-64 | 2.53 (2.52 to 2.53) | 2.39 (2.39 to 2.40) | 36 (35 to 37) | 41 (41 to 41) |
| `platformer` | x86-64 | 1.29 (1.29 to 1.30) | 1.19 (1.19 to 1.19) | 31 (30 to 31) | 31 (30 to 31) |
| `chess` | x86-64 | 0.59 (0.59 to 0.59) | 0.57 (0.57 to 0.57) | 33 (33 to 33) | 33 (33 to 33) |
| `sheet` | arm64 | 2.04 (2.03 to 2.06) | 1.91 (1.90 to 1.92) | 32 (32 to 33) | 38 (38 to 40) |
| `platformer` | arm64 | 1.08 (1.07 to 1.11) | 0.99 (0.98 to 1.01) | 25 (25 to 25) | 25 (25 to 25) |
| `chess` | arm64 | 0.62 (0.62 to 0.62) | 0.58 (0.58 to 0.59) | 27 (26 to 27) | 27 (26 to 27) |

The seconds are of the clock, the memory is what the process held at its peak: up to a fifth more than with glibc on `sheet`, the same on the other two. With musl's own allocator the same work took 3.9 to 5.4 times as long as with glibc on x86-64, and 6.4 to 11 times on arm64. That is from an earlier run with older sources, so it is no column here.

- **Its settings** (`v2`, `no_thp`): of six that were measured, the one with the least memory among those that stay within 5 % of the fastest on both machines. Version 3 with huge pages held up to 98 MB on `chess`.
- **Link-time optimisation**: released binaries are built with `lto = "fat"` and one codegen unit. On x86-64 with mimalloc that made the binary 27.9 MB instead of 40.4, the three programs 4 to 5 % faster with 4 jobs, and the build 3.6 minutes long instead of 2.2.
- **To measure again**: `bun scripts/release/compare.ts glibc=<spec-lang> released=<spec-lang>`. A rehearsal asks with `src/bin/same` whether the released binary and one built from the source say the same of every program, and is red when the released one takes more than 1.5 times as long on `sheet`.

## Limits

- The times above are of GitHub's machines, `ubuntu-24.04` (AMD EPYC) and `ubuntu-24.04-arm` (Neoverse-N2), of binaries without the link-time optimisation. The rehearsal compares x86-64 alone.

- No release is out, so what needs one has run against files made here: the tests have made-up binaries, the rehearsal has real ones on each system.
- The attestations, `publish.yml`, `publish-npm.sh` against the real npm and an install from GitHub's own addresses run for the first time with the first release.
- The statement of who built a file is asked for by the action, and by `install.sh` only with `SPEC_LANG_ATTESTED=1`, which needs `gh`; `install.ps1` checks the sum alone.
- Printed apps run on Linux and macOS. On Windows the app of `init` was tried in each of the four languages on 2026-12-25 and none ran: C++ and Rust did not compile, Ruby and TypeScript ended at the start. Their runtimes ask for `flock`, `fsync` of a folder and signals. `doctor` and `build` say so there. In WSL 2 with Ubuntu 24.04 the app of README.md runs, printed there as TypeScript, and each rehearsal asks that again; the other languages, and an app that lies on a drive of Windows, were not tried there.
- The binaries are signed for neither macOS nor Windows. What a browser downloads is held back there; what `curl`, npm, brew or the action gets is not.
