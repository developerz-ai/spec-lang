# A release

One file for each system, the editor extension, the packages for npm, the Homebrew formula, their sums, what is in them, and a signed statement of which workflow built them. [`release.yml`](../../.github/workflows/release.yml) makes it from a tag; a person publishes it; [`publish.yml`](../../.github/workflows/publish.yml) takes it to npm and Homebrew where the owner has switched that on.

| File | Does |
|---|---|
| `build.sh <target> <dir>` | builds the one binary for a target, tries it, packs it |
| `try.sh <spec-lang>` | the first five minutes with a binary: `init`, a green run, a call, an app printed, a mistake found |
| `editor.sh <dir>` | packs [`editors/vscode`](../../editors/README.md#vs-code) |
| `bundle.sh <release> <packages>` | the built files become a release: the installers, `sbom.sh`, `sums.sh`, `npm.ts`, `homebrew.ts`, `changelog.ts` |
| `install.sh`, `install.ps1` | what a user runs: the file for the machine, checked against its sum, put into place |
| `try-npm.sh`, `try-brew.sh` | installs what npm and Homebrew would get, from a registry and a tap on this machine |
| `version.sh`, `bump.ts <version>` | the version of this commit, from `src/Cargo.toml`; and setting it there and where it is repeated |
| `promises.ts`, `promised.json` | the codes and tools that programs go by, as the last release had them: a test asks that none is gone within a major version |
| `licenses.ts`, `musl.txt` | `LICENSES.txt` in every archive and package: the crates inside, Rust's standard library and musl, each with its notices |
| `platforms.ts` | the machines there is a release for, and what npm calls them |

| System | Target | Built and tried on |
|---|---|---|
| Linux, static | `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl` | Ubuntu 24.04 of each; the installer on Debian 13, Ubuntu 22.04, Fedora 43 and Alpine 3.22 |
| macOS | `x86_64-apple-darwin`, `aarch64-apple-darwin` | macOS 15 of each |
| Windows | `x86_64-pc-windows-msvc` | Windows Server 2025, in Git Bash, PowerShell 5 and 7 |

## To make one

1. Write in [`CHANGELOG.md`](../../CHANGELOG.md) what has changed, under `## [<version>] - unreleased`. Its section becomes the notes.
2. `bun scripts/release/bump.ts <version>` writes the version into `src/Cargo.toml`, the lock file and the manifests of the editors, and today's date into the changelog. A test holds them together. Land it.
3. Rehearse that commit, below.
4. Tag it `v<version>` and push the tag. The workflow refuses a tag that names another version, attests every file, and leaves a draft.
5. Read the draft, then publish it. From then on this works on Linux, macOS and in Git Bash:

```bash
curl -fsSL https://github.com/developerz-ai/spec-lang/releases/latest/download/install.sh | sh
```

and this in PowerShell: `irm https://github.com/developerz-ai/spec-lang/releases/latest/download/install.ps1 | iex`.

Whoever wants to know who built a file, or what is in it: `gh attestation verify spec-lang-<target>.tar.gz --repo developerz-ai/spec-lang`, with `--predicate-type https://cyclonedx.org/bom` for the second.

## A rehearsal

It builds, packs, installs and tries everything on every system and publishes nothing. No push starts one; somebody asks:

| Where | How |
|---|---|
| For the files as they stand | `bin/try --release`: publishes them on a branch `try/<name>` for as long as it runs |
| On a pull request | put the label `release-dry-run` on it: `gh pr edit <number> --add-label release-dry-run`. The run is of the pull request as it stands then. For another, take the label off and put it on again; that ends one that still runs |
| On a branch | `gh workflow run release.yml --ref <branch>`, or "Run workflow" on the page of the workflow |

`gh run watch` follows it. Its files are the artifacts `release` and `packages` of the run, for seven days.

## npm

`npm.ts` makes `spec-lang`, a small program that starts the one of the machine, and a package with the binary for each machine, `@spec-lang/linux-x64` and so on, of which npm installs one. None runs anything when it is installed. Once, by the owner of the names:

1. Make the organisation `spec-lang` on npmjs.com, and publish the first version by hand from the draft's `.tgz` files, the ones with a machine in their name first: `npm publish ./<file> --access public`. npm knows a package only then.
2. For each of the six packages, on npmjs.com, "Trusted publishing": GitHub Actions, this repository, workflow `publish.yml`, environment `npm`.
3. Here, under Settings: an environment `npm`, and the variable `PUBLISH_NPM` with the value `true`.

From then on publishing a release publishes them, with provenance and without a password.

## Homebrew

`homebrew.ts` writes the formula from the sums. Once: make a repository `homebrew-tap` in the organisation, give it a deploy key that may write, put its private half here into the secret `HOMEBREW_TAP_KEY` of an environment `homebrew`, and set the variable `HOMEBREW_TAP` to `developerz-ai/homebrew-tap`. Then `brew install developerz-ai/tap/spec-lang` follows each release. Until then the formula is a file of the release.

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

## Limits

- No release is out, so what needs one has run against files made here: the tests have made-up binaries, the rehearsal has real ones on each system.
- The attestations, `publish.yml` and an install from GitHub's own addresses run for the first time with the first release.
- The statement of who built a file is asked for by the action, and by `install.sh` only with `SPEC_LANG_ATTESTED=1`, which needs `gh`; `install.ps1` checks the sum alone.
- The binaries are signed for neither macOS nor Windows. What a browser downloads is held back there; what `curl`, npm, brew or the action gets is not.
