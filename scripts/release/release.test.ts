// The installer against releases made here: what is right is put in place, what is not leaves nothing.

import { afterAll, expect, test } from "bun:test";
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const here = import.meta.dir;
const work = mkdtempSync(join(tmpdir(), "spec-lang-release-"));
afterAll(() => rmSync(work, { recursive: true }));

const machine = { x64: "x86_64", arm64: "aarch64" }[process.arch as "x64" | "arm64"];
const system = process.platform === "darwin" ? "apple-darwin" : "unknown-linux-musl";
const file = `spec-lang-${machine}-${system}.tar.gz`;

/** A folder with the files of a release whose binary runs `script`. */
async function release(name: string, script = "echo spec-lang 9.9.9"): Promise<string> {
  const dir = join(work, name);
  mkdirSync(join(dir, "in"), { recursive: true });
  const bin = join(dir, "in/spec-lang");
  writeFileSync(bin, `#!/bin/sh\n${script}\n`);
  chmodSync(bin, 0o755);
  await Bun.$`tar -czf ${join(dir, file)} -C ${join(dir, "in")} spec-lang`.quiet();
  rmSync(join(dir, "in"), { recursive: true });
  await Bun.$`${join(here, "sums.sh")} ${dir}`.quiet();
  return dir;
}

async function install(from: string) {
  const into = `${from}-bin`;
  const env = { ...process.env, SPEC_LANG_FROM: `file://${from}`, SPEC_LANG_DIR: into };
  const out = await Bun.$`sh ${join(from, "install.sh")}`.env(env).quiet().nothrow();
  return { code: out.exitCode, said: out.stdout.toString(), why: out.stderr.toString(), bin: join(into, "spec-lang") };
}

test("a release is put in place, and once more over the one before it", async () => {
  const from = await release("good");
  for (const _ of [1, 2]) {
    const { code, said, bin } = await install(from);
    expect([code, existsSync(bin)]).toEqual([0, true]);
    expect(said).toContain(`spec-lang 9.9.9 is ${bin}`);
    expect(said).toContain("on your PATH, then spec-lang init hello");
  }
});

test("a file that is not the one of the sums is refused", async () => {
  const from = await release("changed");
  const other = await release("other", "echo mine");
  await Bun.$`cp ${join(other, file)} ${join(from, file)}`;
  const { code, why, bin } = await install(from);
  expect([code, existsSync(bin)]).toEqual([1, false]);
  expect(why).toContain(`${file} is not what was released`);
});

test("a file without a sum, one that is not there and one that does not run are refused", async () => {
  const unnamed = await release("unnamed");
  writeFileSync(join(unnamed, "SHA256SUMS"), "0  other.tar.gz\n");
  const missing = await release("missing");
  rmSync(join(missing, file));
  const broken = await release("broken", "exit 3");
  for (const [from, says] of [
    [unnamed, "does not name"],
    [missing, "cannot get"],
    [broken, "does not run on this machine"],
  ] as const) {
    const { code, why, bin } = await install(from);
    expect([code, existsSync(bin)]).toEqual([1, false]);
    expect(why).toContain(says);
  }
});

test("a download that broke off runs nothing", () => {
  const lines = readFileSync(join(here, "install.sh"), "utf8").trimEnd().split("\n");
  expect(lines.at(-1)).toBe("main");
  const outside = lines.slice(0, -1).filter((line) => /^[a-z]/.test(line) && !line.endsWith("() {"));
  expect(outside).toEqual(["set -eu"]);
});

test("the extension and the toolchain are one version", async () => {
  const version = (await Bun.$`${join(here, "version.sh")}`.text()).trim();
  expect(version).toMatch(/^\d+\.\d+\.\d+$/);
  const extension = await Bun.file(join(here, "../../editors/vscode/package.json")).json();
  expect(extension.version).toBe(version);
});

test("on a pull request nothing starts but by the label, and what comes later waits for it", async () => {
  const text = readFileSync(join(here, "../../.github/workflows/release.yml"), "utf8");
  const flow = Bun.YAML.parse(text) as { on: Record<string, unknown>; jobs: Record<string, { if?: string; needs?: string | string[] }> };
  expect(flow.on).toEqual({ push: { tags: ["v*"] }, pull_request: { types: ["labeled"] }, workflow_dispatch: null });
  for (const [name, job] of Object.entries(flow.jobs)) {
    if (job.needs === undefined) {
      expect([name, job.if]).toEqual([name, "github.event_name != 'pull_request' || github.event.label.name == 'release-dry-run'"]);
    }
    // Any of these would run a job though the ones it needs were skipped.
    expect([name, /always\(|failure\(|cancelled\(/.test(job.if ?? "")]).toEqual([name, false]);
  }
});
