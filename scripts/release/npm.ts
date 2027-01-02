// The packages for npm out of the files of a release: a starter, and the binary of each machine as a package of its own that the
// starter depends on optionally, so that a machine gets one. No package runs anything when it is installed.
// Usage: bun scripts/release/npm.ts <dir with the files of the release> <dir for the packages>
//        bun scripts/release/npm.ts --names    what npm calls them, the starter last
import { chmodSync, copyFileSync, mkdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { ROOT } from "../lib/files.ts";
import { archive, binary, PLATFORMS, type Platform } from "./platforms.ts";
import { version } from "./version.ts";

const HERE = join(import.meta.dir, "npm");

const COMMON = {
  license: "MIT",
  author: "developerz.ai",
  homepage: "https://github.com/developerz-ai/spec-lang",
  repository: { type: "git", url: "git+https://github.com/developerz-ai/spec-lang.git" },
  bugs: "https://github.com/developerz-ai/spec-lang/issues",
};

/** What npm calls the starter, and the others after it. `spec-lang` alone it would not take: there is a `speclang` (docs/decisions/005-names.md). */
export const NAME = "@developerz.ai/spec-lang";
export const nameOf = ({ os, cpu }: Platform): string => `${NAME}-${os}-${cpu[0]}`;

/** Which of these files a package does not have in it. */
export async function lacks(tgz: string, needs: string[]): Promise<string[]> {
  const holds = (await Bun.$`tar -tzf ${tgz}`.quiet().text()).split("\n");
  return needs.filter((file) => !holds.includes(`package/${file}`));
}

type Manifest = { name: string; files: string[] };

/** Writes one package below `out`, and packs it there as npm would: with its licence and all that it names, or not at all. */
async function pack(out: string, manifest: Manifest, files: (dir: string) => void | Promise<void>): Promise<void> {
  const dir = join(out, "unpacked", manifest.name.replaceAll("/", "-").replace("@", ""));
  rmSync(dir, { recursive: true, force: true });
  mkdirSync(dir, { recursive: true });
  writeFileSync(join(dir, "package.json"), `${JSON.stringify(manifest, null, 2)}\n`);
  copyFileSync(join(ROOT, "LICENSE"), join(dir, "LICENSE"));
  await files(dir);
  const packed = (await Bun.$`bun pm pack --quiet --destination ${out}`.cwd(dir).quiet().text()).trim();
  const missing = await lacks(packed, ["LICENSE", ...manifest.files]);
  if (missing.length > 0) throw new Error(`${packed} has no ${missing.join(", no ")} in it`);
}

export async function packages(release: string, out: string): Promise<void> {
  mkdirSync(out, { recursive: true });
  const common = { version: version(), ...COMMON };
  for (const platform of PLATFORMS) {
    const file = binary(platform);
    const { os, cpu, target } = platform;
    const manifest = {
      name: nameOf(platform),
      description: `spec-lang for ${target}`,
      ...common,
      os: [os],
      cpu,
      files: [file, "LICENSES.txt"],
    };
    await pack(out, manifest, async (dir) => {
      await Bun.$`tar -xzf ${join(release, archive(platform))} -C ${dir} ${file} LICENSES.txt`.quiet();
      chmodSync(join(dir, file), 0o755);
    });
  }
  const manifest = {
    name: NAME,
    description: "A programming language for AI authors: logic and tests run at once, the compiler prints the software.",
    keywords: ["language", "compiler", "ai", "agents", "specification", "testing"],
    ...common,
    bin: { "spec-lang": "spec-lang.cjs" },
    files: ["spec-lang.cjs"],
    engines: { node: ">=18" },
    optionalDependencies: Object.fromEntries(PLATFORMS.map((p) => [nameOf(p), common.version])),
  };
  await pack(out, manifest, (dir) => {
    copyFileSync(join(HERE, "spec-lang.cjs"), join(dir, "spec-lang.cjs"));
    writeFileSync(join(dir, "README.md"), readFileSync(join(HERE, "README.md"), "utf8").replaceAll("<name>", NAME));
    chmodSync(join(dir, "spec-lang.cjs"), 0o755);
  });
  rmSync(join(out, "unpacked"), { recursive: true });
}

if (import.meta.main) {
  const [release, out] = process.argv.slice(2);
  if (release === "--names") {
    console.log([...PLATFORMS.map(nameOf), NAME].join("\n"));
    process.exit(0);
  }
  if (!release || !out) {
    console.error("usage: bun scripts/release/npm.ts <dir with the files of the release> <dir for the packages>");
    process.exit(2);
  }
  await packages(resolve(release), resolve(out));
  console.log([...new Bun.Glob("*.tgz").scanSync(out)].sort().join("\n"));
}
