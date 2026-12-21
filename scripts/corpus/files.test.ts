import { afterAll, expect, it } from "bun:test";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { filesUnder, sync } from "./files.ts";

const root = mkdtempSync(join(tmpdir(), "corpus-files-"));
afterAll(() => rmSync(root, { recursive: true }));

function put(path: string, text: string): void {
  mkdirSync(dirname(join(root, path)), { recursive: true });
  writeFileSync(join(root, path), text);
}

it("a project of fewer programs keeps no directory of the others, and what its own build left", () => {
  const files = ["Cargo.toml", "one/Cargo.toml", "one/src/main.rs", "two/Cargo.toml", "two/src/main.rs"];
  for (const f of files) put(`printed/${f}`, f);
  const [printed, project] = [join(root, "printed"), join(root, "project")];
  sync(printed, files, project);
  for (const built of ["target/two", "one/target/x", "two/target/x"]) put(`project/${built}`, "built");
  const untouched = statSync(join(project, "one/src/main.rs")).mtimeMs;

  put("printed/one/Cargo.toml", "changed");
  sync(
    printed,
    files.filter((f) => !f.startsWith("two")),
    project,
  );

  expect(existsSync(join(project, "two"))).toBe(false);
  expect(filesUnder(project).sort()).toEqual(["Cargo.toml", "one/Cargo.toml", "one/src/main.rs", "one/target/x", "target/two"]);
  expect(readFileSync(join(project, "one/Cargo.toml"), "utf8")).toBe("changed");
  expect(statSync(join(project, "one/src/main.rs")).mtimeMs).toBe(untouched);
});
