// What a release has beside its files: the packages for npm, installed here from a registry of their own; the formula; the notes.
import { afterAll, describe, expect, it } from "bun:test";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { ROOT } from "../lib/files.ts";
import { locked, repeated } from "./bump.ts";
import { CHANGELOG, notes, sections } from "./changelog.ts";
import { middle, tooSlow } from "./compare.ts";
import { formula, sums } from "./homebrew.ts";
import { library, linked, page } from "./licenses.ts";
import { lacks, NAME, nameOf, packages } from "./npm.ts";
import { archive, binary, PLATFORMS } from "./platforms.ts";
import { registry } from "./registry.ts";
import { version } from "./version.ts";

const work = mkdtempSync(join(tmpdir(), "spec-lang-packages-"));
afterAll(() => rmSync(work, { recursive: true }));

/** A folder with a file for every platform, whose program says its arguments and ends as it is told. */
async function files(): Promise<string> {
  const dir = join(work, "release");
  mkdirSync(join(dir, "in"), { recursive: true });
  writeFileSync(join(dir, "in/LICENSES.txt"), "- notify 9.0.1: CC0-1.0");
  for (const platform of PLATFORMS) {
    const program = join(dir, "in", binary(platform));
    writeFileSync(program, `#!/bin/sh\necho "${platform.target}: $*"\n[ "$1" != fail ] || exit 3\n[ "$1" != wait ] || exec sleep 60\n`, {
      mode: 0o755,
    });
    await Bun.$`tar -czf ${join(dir, archive(platform))} -C ${join(dir, "in")} ${binary(platform)} LICENSES.txt`.quiet();
  }
  rmSync(join(dir, "in"), { recursive: true });
  return dir;
}

const system = (await import("node:process")).platform;
const here = PLATFORMS.find((p) => p.os === system && p.cpu.includes(process.arch as "x64"));

describe("the packages for npm", () => {
  it("give the program of this machine and no other, which gets the arguments and whose end is theirs", async () => {
    const out = join(work, "npm");
    await packages(await files(), out);
    const server = await registry(out);
    const app = join(work, "app");
    mkdirSync(app);
    writeFileSync(join(app, "package.json"), "{}");
    const env = { ...process.env, BUN_CONFIG_REGISTRY: server.url.origin, BUN_INSTALL_CACHE_DIR: join(work, "bun") };
    try {
      await Bun.$`bun add ${NAME}@${version()}`.cwd(app).env(env).quiet();
      const installed = [...new Bun.Glob(`node_modules/${NAME}-*`).scanSync({ cwd: app, onlyFiles: false })];
      expect(installed).toEqual([`node_modules/${nameOf(here as (typeof PLATFORMS)[number])}`]);
      expect(readFileSync(join(app, installed[0] ?? "", "LICENSES.txt"), "utf8")).toContain("notify");
      // It is a program for Node; where there is none, Bun stands for it.
      const program = [...(Bun.which("node") ? [] : [process.execPath]), join(app, "node_modules/.bin/spec-lang")];
      const ran = Bun.spawnSync([...program, "test", "a b"], { env });
      expect([ran.exitCode, ran.stdout.toString()]).toEqual([0, `${here?.target}: test a b\n`]);
      expect(Bun.spawnSync([...program, "fail"], { env }).exitCode).toBe(3);

      const waits = Bun.spawn([...program, "wait"], { env, stdout: "pipe" });
      await waits.stdout.getReader().read();
      waits.kill("SIGTERM");
      expect(await waits.exited).toBe(128 + 15);

      rmSync(join(app, installed[0] ?? ""), { recursive: true });
      const without = Bun.spawnSync(program, { env });
      expect([without.exitCode, without.stderr.toString()]).toEqual([1, expect.stringContaining("--include=optional")]);
    } finally {
      await server.stop(true);
    }
  }, 60_000);

  it("have their licence in them, and with a program the notices of what is in it, or are not made", async () => {
    const of = (name: string) => join(work, "npm", `${name.slice(1).replace("/", "-")}-${version()}.tgz`);
    expect(await lacks(of(NAME), ["LICENSE", "spec-lang.cjs", "LICENSES.txt"])).toEqual(["LICENSES.txt"]);
    for (const p of PLATFORMS)
      expect([p.target, await lacks(of(nameOf(p)), ["LICENSE", "LICENSES.txt", binary(p)])]).toEqual([p.target, []]);
    // As a packer leaves it that passes over a file.
    const dir = join(work, "bare");
    mkdirSync(join(dir, "package"), { recursive: true });
    writeFileSync(join(dir, "package/spec-lang.cjs"), "");
    await Bun.$`tar -czf bare.tgz package`.cwd(dir).quiet();
    expect(await lacks(join(dir, "bare.tgz"), ["LICENSE", "spec-lang.cjs"])).toEqual(["LICENSE"]);
  });

  it("are the whole of a release to who publishes them, the starter last", async () => {
    const files = [...new Bun.Glob("*.tgz").scanSync({ cwd: join(work, "npm"), absolute: true })];
    const ask = (of: string, some: string[]) =>
      Bun.spawnSync([Bun.which("node") ?? process.execPath, join(import.meta.dir, "npm-set.cjs"), of, ...some]);
    const { exitCode, stdout } = ask(version(), files);
    const lines = stdout.toString().trimEnd().split("\n");
    expect([exitCode, lines.map((line) => line.split(" ")[0]).sort()]).toEqual([
      0,
      [NAME, ...PLATFORMS.map(nameOf)].map((name) => `${name}@${version()}`).sort(),
    ]);
    expect(lines.at(-1)).toStartWith(`${NAME}@${version()} sha512-`);
    expect(ask("0.0.1", files).exitCode).toBe(1);
    expect(ask(version(), files.slice(1)).exitCode).toBe(1);
  });

  it("are called in the docs as they are called here", () => {
    const told = ["scripts/release/README.md", "scripts/release/npm/README.md", "docs/idea/20-roadmap.md"].map((file) =>
      readFileSync(join(ROOT, file), "utf8"),
    );
    told.push(sections(readFileSync(CHANGELOG, "utf8"))[0]?.text ?? "");
    const names = [...told.join("\n").matchAll(/(?:npx|bunx|--save-dev) ([@<][^`\s]*)/g)].map(([, name]) => name);
    expect(new Set(names)).toEqual(new Set([NAME, "<name>"]));
  });

  it("run nothing at installation", async () => {
    for (const file of new Bun.Glob("*.tgz").scanSync({ cwd: join(work, "npm"), absolute: true })) {
      const manifest = JSON.parse(await Bun.$`tar -xzOf ${file} package/package.json`.text());
      expect([manifest.name, manifest.scripts, manifest.version]).toEqual([manifest.name, undefined, version()]);
    }
  });
});

describe("the platforms", () => {
  it("are those the workflow builds and the installers find", () => {
    const targets = PLATFORMS.map((p) => p.target).sort();
    const flow = readFileSync(join(ROOT, ".github/workflows/release.yml"), "utf8");
    expect([...flow.matchAll(/\{ target: (\S+),/g)].map(([, t = ""]) => t).sort()).toEqual(targets);
    const sh = readFileSync(join(import.meta.dir, "install.sh"), "utf8");
    for (const target of targets) expect(sh).toContain(target.replace(/^[^-]+-/, "system="));
    expect(readFileSync(join(import.meta.dir, "install.ps1"), "utf8")).toContain(targets.find((t) => t.includes("windows")) as string);
  });
});

describe("the formula", () => {
  it("names each file of macOS and Linux with its sum, and refuses sums without one", () => {
    const text = PLATFORMS.map((p, i) => `${String(i).repeat(64)}  ${archive(p)}`).join("\n");
    const ruby = formula("1.2.3", "https://x/v1.2.3", sums(text));
    for (const [i, p] of PLATFORMS.entries()) {
      const names = ruby.includes(`url "https://x/v1.2.3/${archive(p)}"\n      sha256 "${String(i).repeat(64)}"`);
      expect([p.target, names]).toEqual([p.target, p.os !== "win32"]);
    }
    expect(ruby).toContain('version "1.2.3"');
    expect(() => formula("1.2.3", "x", new Map())).toThrow("does not name");
  });
});

describe("one version", () => {
  it("stands in src/Cargo.toml, and the lock file and the manifests of the editors repeat it", () => {
    const files = repeated();
    expect(files.map((f) => f.file)).toContain("editors/vscode/package.json");
    expect(files.filter((f) => f.version !== version())).toEqual([]);
    expect(new Set(locked(readFileSync(join(ROOT, "src/Cargo.lock"), "utf8")))).toEqual(new Set([version()]));
  });
});

describe("cargo binstall", () => {
  it("finds the files of a release under the names they have", () => {
    const { package: cli, bin } = Bun.TOML.parse(readFileSync(join(ROOT, "src/crates/cli/Cargo.toml"), "utf8")) as {
      package: { repository: object; metadata: { binstall: Record<string, string> } };
      bin: { name: string }[];
    };
    const { "pkg-url": url = "", "bin-dir": inside = "" } = cli.metadata.binstall;
    const fill = (text: string, of: Record<string, string>) => text.replace(/\{ ([a-z-]+) \}/g, (_, name) => of[name] ?? "?");
    for (const platform of PLATFORMS) {
      const { target, os } = platform;
      const all = { repo: "R", version: version(), target, bin: bin[0]?.name ?? "", "binary-ext": os === "win32" ? ".exe" : "" };
      expect(fill(url, all)).toBe(`R/releases/download/v${version()}/${archive(platform)}`);
      expect(fill(inside, all)).toBe(binary(platform));
    }
  });
});

describe("the licences", () => {
  it("name each part, and each text once, however its lines are broken", () => {
    const part = (name: string, ...texts: string[]) => ({ name, license: "MIT", from: "https://a.example", texts });
    const text = page("Title", [part("a 1", "MIT\nof Ana"), part("b 2", "\nMIT of\nAna\n", "MIT of Bo")]);
    expect(text).toStartWith("Title\n\n- a 1: MIT, https://a.example [1]\n- b 2: MIT, https://a.example [1] [2]\n\n---");
    expect(text.match(/of\s+Ana/g)).toHaveLength(1);
    expect(text).toContain("[2]\n\nMIT of Bo\n");
  });

  it("are those of what is linked, on whatever system, and not of what builds or tests it", () => {
    const crate = (name: string, source: string | null = "registry") => ({
      id: name,
      name,
      version: "1",
      source,
      license: "MIT",
      repository: null,
      manifest_path: "",
    });
    const dep = (pkg: string, ...kinds: (string | null)[]) => ({ pkg, dep_kinds: kinds.map((kind) => ({ kind })) });
    const nodes = [
      { id: "cli", deps: [dep("own", null), dep("cc", "build"), dep("rand", "dev")] },
      { id: "own", deps: [dep("windows", null), dep("both", "dev", null)] },
      ...["cc", "rand", "windows", "both", "other"].map((id) => ({ id, deps: [] })),
    ];
    const packages = [crate("cli", null), crate("own", null), ...["cc", "rand", "windows", "both", "other"].map((n) => crate(n))];
    expect(linked({ packages, resolve: { nodes } }, "cli").map((p) => p.name)).toEqual(["both", "windows"]);
  });

  it("of Rust's library are read from its page, and a page of another form is refused", () => {
    const html = Array.from({ length: 12 }, (_, i) => `<p>x</p><pre>\n&#34;${i}&#34; &lt;a&gt;</pre>`).join("\n");
    expect(library(html).texts[3]).toBe('\n"3" <a>');
    expect(() => library("<pre>one</pre>")).toThrow("another form");
  });
});

describe("what a binary costs", () => {
  it("is its median, with the least and the most", () => {
    expect(middle([3, 1, 10])).toBe("3.00 (1.00 to 10.00)");
  });

  it("is refused above a limit, and when nothing was measured", () => {
    expect(tooSlow([3, 2, 9], [2, 2, 2], 1.5)).toBeUndefined();
    expect(tooSlow([10, 9, 11], [2, 2, 2], 1.5)).toBe("5.00 times as long, and 1.5 is the most");
    expect(tooSlow([], [], 1.5)).toBeDefined();
  });
});

describe("the changelog", () => {
  it("is in its form, the newest first, and has a link for each version", () => {
    const text = readFileSync(CHANGELOG, "utf8");
    const all = sections(text);
    expect(all.length).toBeGreaterThan(0);
    const numbered = all.filter((s) => s.version !== "Unreleased").map((s) => s.version);
    expect(numbered).toEqual(numbered.toSorted(Bun.semver.order).reverse());
    for (const v of numbered) expect(text).toContain(`\n[${v}]: https://github.com/developerz-ai/spec-lang/`);
    // A version that is out has a date, and only the newest may be without.
    expect(all.slice(1).filter((s) => s.date === undefined && s.version !== "Unreleased")).toEqual([]);
  });

  it("gives the notes of a version that has a date, and of no other", () => {
    const text =
      "# Changelog\n\n## [Unreleased]\n\n## [1.1.0] - unreleased\n\nNew.\n\n## [1.0.0] - 2026-01-02\n\n### Added\n\n- One.\n\n[1.0.0]: x\n";
    expect(notes(text, "1.0.0")).toBe("### Added\n\n- One.");
    expect(() => notes(text, "1.1.0")).toThrow("has no date");
    expect(() => notes(text, "2.0.0")).toThrow("says nothing of 2.0.0");
    expect(() => sections("## 1.0\n")).toThrow("is not");
  });
});
