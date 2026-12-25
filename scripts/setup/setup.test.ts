import { afterAll, expect, test } from "bun:test";
import { mkdtempSync, readdirSync, readFileSync, rmSync, symlinkSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { ROOT } from "../lib/files.ts";

const dir = mkdtempSync(join(tmpdir(), "setup-"));
afterAll(() => rmSync(dir, { recursive: true }));

/** A machine with what every system has, and `more`. */
function machine(...more: string[]) {
  const bin = mkdtempSync(join(dir, "bin-"));
  for (const command of ["bash", "env", "dirname", "id", "uname", "head", "sed", "grep", ...more])
    symlinkSync(Bun.which(command) as string, join(bin, command));
  return (...command: string[]) => {
    const { exitCode, stderr, stdout } = Bun.spawnSync(command, { cwd: ROOT, env: { PATH: bin, HOME: dir } });
    return { code: exitCode, said: `${stdout}${stderr}`.trimEnd() };
  };
}

test("every command that runs in Bun says without it, in one line, what brings it", () => {
  const on = machine();
  const inBun = ["bin", "src/bin"].flatMap((folder) =>
    readdirSync(join(ROOT, folder))
      .map((name) => join(folder, name))
      .filter((file) =>
        /\bbun\b/.test(
          readFileSync(join(ROOT, file), "utf8")
            .split("\n")
            .findLast((line) => line !== "") ?? "",
        ),
      ),
  );
  expect(inBun).toContain("bin/check");
  const version = readFileSync(join(ROOT, ".bun-version"), "utf8").trim();
  for (const file of inBun) {
    const { code, said } = on(join(ROOT, file));
    expect([file, code, said.split("\n").length]).toEqual([file, 1, 1]);
    expect(said).toContain(`error: no bun on the PATH: curl -fsSL https://bun.sh/install | bash -s bun-v${version}`);
  }
});

test("bin/setup names what is missing and the line that brings it, and is red for what no gate can do without", () => {
  const { code, said } = machine()("bin/setup");
  expect(code).toBe(1);
  const lines = said.split("\n");
  const one = (start: string) => lines.filter((line) => line.startsWith(start)).map((line) => line.split(": ").length > 1);
  expect(one("✗  curl, unzip, cc, shellcheck: ")).toEqual([true]);
  for (const command of ["bun", "uv", "clang-format", "cargo", "cargo-nextest"]) expect(one(`✗  ${command}: `)).toEqual([true]);
  expect(one("!  ruby (printed Ruby): ")).toEqual([true]);
  expect(one("!  cmake (printed C++), c++ (printed C++), ")).toEqual([true]);
});
