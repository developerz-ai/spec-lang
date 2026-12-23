# A release

One file for each system, the editor extension, their sums, and a signed statement of which workflow built them. [`release.yml`](../../.github/workflows/release.yml) makes it from a tag; a person publishes it.

| File | Does |
|---|---|
| `build.sh <target> <dir>` | builds the one binary for a target, tries it, packs it |
| `try.sh <spec-lang>` | the first five minutes with a binary: `init`, a green run, a call, an app printed, a mistake found |
| `editor.sh <dir>` | packs [`editors/vscode`](../../editors/README.md#vs-code) |
| `sums.sh <dir>` | `SHA256SUMS` over a folder, with the installer in it |
| `install.sh` | what a user runs: the file for the machine, checked against its sum, put into `~/.local/bin` |
| `version.sh` | the version of this commit, from `src/Cargo.toml` |
| `release.test.ts` | the installer against releases it must take and must refuse |

| System | Target | Built and tried on |
|---|---|---|
| Linux, static | `x86_64-unknown-linux-musl`, `aarch64-unknown-linux-musl` | Ubuntu 24.04 of each |
| macOS | `x86_64-apple-darwin`, `aarch64-apple-darwin` | macOS 15 of each |
| Windows | `x86_64-pc-windows-msvc` | Windows Server 2025 |

## To make one

1. Set `version` in `src/Cargo.toml` and in `editors/vscode/package.json`; a test holds them together. Land it.
2. Ask for a dry run of that commit, below.
3. Tag the commit `v<version>` and push the tag. The workflow refuses a tag that names another version, attests every file, and leaves a draft.
4. Read the draft, then publish it. From then on this works on Linux, macOS and in Git Bash on Windows:

```bash
curl -fsSL https://github.com/developerz-ai/spec-lang/releases/latest/download/install.sh | sh
```

Whoever wants to know who built a file: `gh attestation verify spec-lang-<target>.tar.gz --repo developerz-ai/spec-lang`.

## A dry run

It builds, packs, installs and tries everything on the five systems and publishes nothing. No push starts one; somebody asks:

| Where | How |
|---|---|
| On a pull request | put the label `release-dry-run` on it: `gh pr edit <number> --add-label release-dry-run`. The run is of the pull request as it stands then. For another, take the label off and put it on again; that ends one that still runs |
| On a branch, once the workflow is on `main` | `gh workflow run release.yml --ref <branch>`, or "Run workflow" on the page of the workflow |

`gh run watch` follows it. Its files are the artifact `release` of the run, for seven days.

## In somebody else's workflow

```yaml
- uses: developerz-ai/spec-lang/.github/actions/setup@<commit>
- run: spec-lang test --deny warnings
```

[The action](../../.github/actions/setup/action.yml) takes the release of the version at that commit, or `version:`, checks its sum and its attestation, and puts it on the `PATH`.

## Limits

- No release is out, so what needs one has run against files made here: `release.test.ts` has made-up binaries, the dry run has real ones on each system.
- The statement of who built a file is asked for by the action, and by `install.sh` only with `SPEC_LANG_ATTESTED=1`, which needs `gh`.
- The binaries are signed for neither macOS nor Windows. What a browser downloads is held back there; what `curl` or the action gets is not.
