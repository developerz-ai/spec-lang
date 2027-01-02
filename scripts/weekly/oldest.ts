// Builds printed projects with the oldest tools that `spec-lang doctor` takes and runs the gates they bring along: doctor
// names a version because it was tried, and what is printed grows. The projects are an app that keeps a store, a server, and
// a program without an app.
// Asked once a week (.github/workflows/hunt.yml), on Linux. Exit 0 when all pass, 1 otherwise.
// Usage: bun scripts/weekly/oldest.ts [ts|rust|ruby|cpp]...
//   Rust and Bun of that version are fetched; Ruby and the C++ compilers have to be there.
import { mkdirSync, mkdtempSync, rmSync, symlinkSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { asked } from "../lib/asked.ts";
import { ROOT } from "../lib/files.ts";

type Old = {
  /** As doctor calls the tool, and the word of its own by which doctor knows whose version that is. */
  tool: string;
  word: string;
  version: string;
  /** Brings it, and gives the environment in which the scripts of a project find it. */
  env: (dir: string) => Record<string, string>;
  /** What says its version there. */
  says: string[];
  /** Newer than the oldest, and asked because it refused what older and newer ones take. */
  between?: true;
};

const run = (command: string[], cwd: string, env: Record<string, string> = {}) => {
  const ran = Bun.spawnSync(command, { cwd, env: { ...process.env, ...env }, stdout: "pipe", stderr: "pipe" });
  return { code: ran.exitCode, said: `${ran.stdout}${ran.stderr}` };
};
const must = (command: string[], cwd: string): string => {
  const { code, said } = run(command, cwd);
  if (code !== 0) throw new Error(`${command.join(" ")} ends with ${code}\n${said}`);
  return said;
};

export const OLDEST: Record<string, { apps: string; tools: Old[] }> = {
  ts: {
    apps: "Bun",
    tools: [
      {
        tool: "bun",
        word: "",
        version: "1.4.0",
        env(dir) {
          must([process.execPath, "add", "--silent", "@oven/bun-linux-x64@1.4.0"], dir);
          mkdirSync(join(dir, "bin"));
          for (const name of ["bun", "bunx"]) symlinkSync(join(dir, "node_modules/@oven/bun-linux-x64/bin/bun"), join(dir, "bin", name));
          return { PATH: `${join(dir, "bin")}:${process.env.PATH}` };
        },
        says: ["bun", "--version"],
      },
    ],
  },
  rust: {
    apps: "Rust",
    tools: [
      {
        tool: "cargo",
        word: "",
        version: "1.89.0",
        env(dir) {
          must(["rustup", "toolchain", "install", "1.89.0", "--profile", "minimal", "--component", "clippy", "--no-self-update"], dir);
          return { RUSTUP_TOOLCHAIN: "1.89.0" };
        },
        says: ["cargo", "--version"],
      },
    ],
  },
  ruby: {
    apps: "Ruby",
    tools: [{ tool: "ruby", word: "", version: "4.0.0", env: () => ({}), says: ["ruby", "--version"] }],
  },
  cpp: {
    apps: "Cpp",
    tools: [
      { tool: "c++", word: "", version: "13", env: () => ({ CXX: "g++-13" }), says: ["g++-13", "--version"] },
      { tool: "c++", word: "clang", version: "19", env: () => ({ CXX: "clang++-19" }), says: ["clang++-19", "--version"] },
      {
        tool: "c++",
        word: "clang",
        version: "20",
        env: () => ({ CXX: "clang++-20" }),
        says: ["clang++-20", "--version"],
        between: true,
      },
    ],
  },
};

/** The numbers of `version` are the first ones of what a tool says of itself. */
export const isOf = (version: string, said: string): boolean =>
  (/\d+(\.\d+)+/.exec(said)?.[0] ?? "").split(".").slice(0, version.split(".").length).join(".") === version;

if (import.meta.main) {
  const named = process.argv.slice(2);
  const unknown = named.find((lang) => !(lang in OLDEST));
  if (unknown !== undefined) throw new Error(`${unknown}: one of ${Object.keys(OLDEST).join(", ")}`);
  const slg = must([join(ROOT, "bin/toolchain")], ROOT).trim();
  const work = mkdtempSync(join(tmpdir(), "oldest-"));
  let [all, red] = [0, 0];
  try {
    for (const lang of named.length > 0 ? named : Object.keys(OLDEST)) {
      const { apps, tools } = OLDEST[lang] as (typeof OLDEST)[string];
      for (const [i, { version, env, says }] of tools.entries()) {
        const dir = join(work, `${lang}-${i}`);
        mkdirSync(dir);
        const path = env(dir);
        const said = run(says, dir, path).said.trim().split("\n")[0] ?? "";
        if (!isOf(version, said)) throw new Error(`${lang}: ${version} is asked for, and this is ${said || "nothing"}`);
        must([slg, "build", join(ROOT, "src/corpus/app-store"), "--app", `Shelf${apps}`, "--out", join(dir, "app")], ROOT);
        must([slg, "build", join(ROOT, "pocs/shop-api/src"), "--app", `Shop${apps}`, "--out", join(dir, "server")], ROOT);
        must([slg, "build", join(ROOT, "src/corpus/f02-sums"), "--target", lang, "--tests", "--out", join(dir, "program")], ROOT);
        for (const gate of ["app/bin/check", "server/bin/check", "program/bin/test"]) {
          const { code, said: why } = run([join(dir, gate)], dir, path);
          all += 1;
          console.log(`${code === 0 ? "✔" : "✗"} ${lang}, ${gate}, with ${said}`);
          if (code !== 0) {
            red += 1;
            console.log(why.split("\n").slice(-40).join("\n"));
          }
        }
      }
    }
  } finally {
    rmSync(work, { recursive: true });
  }
  asked(all, "gates of printed projects");
  process.exit(red > 0 ? 1 : 0);
}
