// What publish-npm.sh asks npm for, and in which order, with a `gh` and an `npm` made here: nothing leaves this machine.
import { afterAll, beforeEach, expect, test } from "bun:test";
import { chmodSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const work = mkdtempSync(join(tmpdir(), "spec-lang-publish-"));
afterAll(() => rmSync(work, { recursive: true, force: true }));

const PROGRAMS = ["@x/spec-lang-darwin-x64", "@x/spec-lang-linux-x64"];
const STARTER = "@x/spec-lang";

/** A command of that name, which goes before the one of the machine. */
function fake(name: string, script: string): void {
  writeFileSync(join(work, "bin", name), `#!/usr/bin/env bash\nset -euo pipefail\n${script}`);
  chmodSync(join(work, "bin", name), 0o755);
}

/** One package as `bun pm pack` leaves it; the starter is the one with spec-lang.cjs. */
async function pack(name: string): Promise<void> {
  const dir = join(work, "in", "package");
  rmSync(dir, { recursive: true, force: true });
  mkdirSync(dir, { recursive: true });
  writeFileSync(join(dir, "package.json"), JSON.stringify({ name, version: "1.2.3" }));
  writeFileSync(join(dir, name === STARTER ? "spec-lang.cjs" : "spec-lang"), "");
  await Bun.$`tar -czf ${join(work, "release", `${name.slice(1).replace("/", "-")}-1.2.3.tgz`)} -C ${join(work, "in")} package`.quiet();
}

beforeEach(async () => {
  rmSync(work, { recursive: true, force: true });
  for (const dir of ["bin", "release"]) mkdirSync(join(work, dir), { recursive: true });
  for (const name of [...PROGRAMS, STARTER]) await pack(name);
  for (const file of ["asked", "taken", "slept", "forged"]) writeFileSync(join(work, file), "");
  writeFileSync(join(work, "draft"), "false");
  fake(
    "gh",
    `case "$1 $2" in
  "release view") cat ${work}/draft ;;
  "release download") while [ "$1" != --dir ]; do shift; done; cp ${work}/release/*.tgz "$2/" ;;
  "attestation verify") if grep -q . ${work}/forged && [[ $3 == *"$(cat ${work}/forged)"* ]]; then echo "no attestation" >&2; exit 1; fi ;;
esac`,
  );
  // It takes a version at once and serves it after two waits, as the real one does after some minutes.
  fake(
    "npm",
    `case "$1" in
  view) grep -qxF "$2" ${work}/taken || exit 1; [ "$(wc -l < ${work}/slept)" -ge 2 ] || exit 1; echo "\${2##*@}" ;;
  publish) name=$(tar -xzOf "$2" package/package.json | sed 's/.*"name":"\\([^"]*\\)","version":"\\([^"]*\\)".*/\\1@\\2/'); echo "$name $3 $4 after $(wc -l < ${work}/slept)" >> ${work}/asked; echo "$name" >> ${work}/taken; echo "+ $name" ;;
esac`,
  );
  fake("sleep", `echo "$1" >> ${work}/slept`);
});

const ran = () => {
  const { exitCode, stdout, stderr } = Bun.spawnSync([join(import.meta.dir, "publish-npm.sh"), "v1.2.3"], {
    env: { ...process.env, PATH: `${join(work, "bin")}:${process.env.PATH}` },
  });
  const asked = readFileSync(join(work, "asked"), "utf8").trim();
  return { code: exitCode, said: `${stdout}${stderr}`, asked: asked === "" ? [] : asked.split("\n") };
};

test("the programs go first, and their starter once npm serves them; a second run publishes nothing", () => {
  const first = ran();
  expect(first).toMatchObject({ code: 0, said: expect.stringContaining("done: npx @x/spec-lang@1.2.3 --version") });
  expect(first.asked).toEqual([
    ...PROGRAMS.map((name) => `${name}@1.2.3 --access public after 0`),
    `${STARTER}@1.2.3 --access public after 2`,
  ]);
  const again = ran();
  expect(again).toMatchObject({ code: 0, said: expect.stringContaining("@x/spec-lang-linux-x64@1.2.3 is there already") });
  expect(again.asked).toEqual(first.asked);
});

test("a draft, and a file that the release workflow has not built, reach npm with nothing", () => {
  writeFileSync(join(work, "draft"), "true");
  expect(ran()).toEqual({ code: 1, said: "error: v1.2.3 is not published yet: npm comes after it\n", asked: [] });
  writeFileSync(join(work, "draft"), "false");
  writeFileSync(join(work, "forged"), "linux-x64");
  expect(ran()).toEqual({ code: 1, said: "no attestation\n", asked: [] });
});
