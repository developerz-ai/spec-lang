// What publish-npm.sh asks npm for, and in which order, with a `gh` and an `npm` made here: nothing leaves this machine.
import { afterAll, beforeEach, expect, setDefaultTimeout, test } from "bun:test";
import { chmodSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { nameOf, NAME as STARTER } from "./npm.ts";
import { PLATFORMS } from "./platforms.ts";

setDefaultTimeout(60_000);
const work = mkdtempSync(join(tmpdir(), "spec-lang-publish-"));
afterAll(() => rmSync(work, { recursive: true, force: true }));

const PROGRAMS = PLATFORMS.map(nameOf).sort();
const COMMIT = "c0ffee";
/** What an attestation says of a file: who built it, from what. */
const BUILT = "release.yml refs/tags/v1.2.3 c0ffee";

const at = (...parts: string[]) => join(work, ...parts);
const lines = (file: string) => readFileSync(at(file), "utf8").split("\n").slice(0, -1);
const fileOf = (name: string) => `${name.slice(1).replace("/", "-")}.tgz`;

/** A command of that name, which goes before the one of the machine. */
function fake(name: string, script: string): void {
  writeFileSync(at("bin", name), `#!/usr/bin/env bash\nset -euo pipefail\n${script}`);
  chmodSync(at("bin", name), 0o755);
}

/** One package as `bun pm pack` leaves it, and what is attested of it. The starter names the programs. */
async function pack(name: string, { version = "1.2.3", built = BUILT, starts = PROGRAMS, file = fileOf(name), holds = "" } = {}) {
  const dir = at("in", "package");
  rmSync(dir, { recursive: true, force: true });
  mkdirSync(dir, { recursive: true });
  const optionalDependencies = name === STARTER ? Object.fromEntries(starts.map((one) => [one, version])) : undefined;
  writeFileSync(join(dir, "package.json"), JSON.stringify({ name, version, optionalDependencies }));
  writeFileSync(join(dir, "spec-lang"), holds);
  await Bun.$`tar -czf ${at("release", file)} -C ${at("in")} package`.quiet();
  writeFileSync(at("attested", file), `${built}\n`);
}

beforeEach(async () => {
  rmSync(work, { recursive: true, force: true });
  for (const dir of ["bin", "release", "attested"]) mkdirSync(at(dir), { recursive: true });
  for (const name of [STARTER, ...PROGRAMS]) await pack(name);
  for (const file of ["asked", "taken", "slept"]) writeFileSync(at(file), "");
  writeFileSync(at("draft"), "false");
  // Of an attestation it compares what it is asked to, as the real one does, and nothing else.
  fake(
    "gh",
    `case "$1 $2" in
  "release view") cat ${work}/draft ;;
  "release download") while [ "$1" != --dir ]; do shift; done; cp ${work}/release/*.tgz "$2/" ;;
  "api repos/developerz-ai/spec-lang/commits/tags/v1.2.3") echo ${COMMIT} ;;
  "attestation verify")
    read -r workflow ref commit < "${work}/attested/$(basename "$3")"
    shift 3
    while [ $# -gt 0 ]; do
      case "$1" in
        --signer-workflow) is=developerz-ai/spec-lang/.github/workflows/$workflow ;;
        --source-ref) is=$ref ;;
        --source-digest) is=$commit ;;
        --repo) is=developerz-ai/spec-lang ;;
        *) echo "unknown flag $1" >&2; exit 1 ;;
      esac
      [ "$2" = "$is" ] || { echo "Error: expected $1 to be $2, got $is" >&2; exit 1; }
      shift 2
    done ;;
  *) echo "unknown command $*" >&2; exit 1 ;;
esac`,
  );
  // It takes a version at once and serves it after two waits, as the real one does after some minutes; it never takes one twice.
  // `taken` has a line for each: <name>@<version> <its sum> <the waits there had been>.
  fake(
    "npm",
    `slept=$(wc -l < ${work}/slept)
case "$1" in
  view)
    [ "$3" = dist.integrity ] || { echo "npm error code EUSAGE" >&2; exit 1; }
    [ ! -e ${work}/away ] || { echo "npm error code ECONNREFUSED" >&2; exit 1; }
    while read -r name sum since; do
      if [ "$name" = "$2" ] && [ $((slept - since)) -ge 2 ]; then echo "$sum"; exit 0; fi
    done < ${work}/taken
    [ ! -e ${work}/older ] || exit 0
    echo "npm error code E404" >&2; exit 1 ;;
  publish)
    if [ -e ${work}/factor ] && ! { [ -t 0 ] && [ -t 1 ]; }; then echo "npm error code EOTP" >&2; exit 1; fi
    name=$(tar -xzOf "$2" package/package.json | sed 's/.*"name":"\\([^"]*\\)","version":"\\([^"]*\\)".*/\\1@\\2/')
    if [ -e ${work}/refuses ] && grep -qxF "$name" ${work}/refuses; then echo "npm error code E500" >&2; exit 1; fi
    if grep -qF "$name " ${work}/taken; then echo "npm error You cannot publish over the previously published versions: \${name##*@}." >&2; exit 1; fi
    echo "$name $3 $4 after $slept" >> ${work}/asked
    echo "$name sha512-$(openssl dgst -sha512 -binary "$2" | openssl base64 -A) $slept" >> ${work}/taken
    if [ -e ${work}/breaks ] && grep -qxF "$name" ${work}/breaks; then rm ${work}/breaks; echo "npm error code ECONNRESET" >&2; exit 1; fi
    echo "+ $name" ;;
esac`,
  );
  fake("sleep", `echo "$1" >> ${work}/slept`);
  if (!Bun.which("node")) fake("node", `exec ${process.execPath} "$@"`);
});

const script = join(import.meta.dir, "publish-npm.sh");
const env = { ...process.env, PATH: `${at("bin")}:${process.env.PATH}` };
const ran = () => {
  const { exitCode, stdout, stderr } = Bun.spawnSync([script, "v1.2.3"], { env });
  return { code: exitCode, said: `${stdout}${stderr}`, asked: lines("asked") };
};
const published = (names: string[]) => names.map((name) => `${name}@1.2.3`);
const names = (asked: string[]) => asked.map((line) => line.split(" ")[0]);

test("the programs go first, and their starter once npm serves them; a second run publishes nothing", () => {
  const first = ran();
  expect(first).toMatchObject({ code: 0, said: expect.stringContaining(`done: npx ${STARTER}@1.2.3 --version`) });
  expect(first.asked).toEqual([
    ...published(PROGRAMS).map((name) => `${name} --access public after 0`),
    `${STARTER}@1.2.3 --access public after 2`,
  ]);
  const again = ran();
  expect(again).toMatchObject({ code: 0, said: expect.stringContaining(`${PROGRAMS[4]}@1.2.3 is there already`) });
  expect(again.asked).toEqual(first.asked);
});

for (const [name, before] of [
  [PROGRAMS[2] as string, 3],
  [STARTER, 6],
] as const) {
  test(`a run that broke off when npm had taken ${name} goes on, also while npm does not serve it yet`, () => {
    writeFileSync(at("breaks"), `${name}@1.2.3\n`);
    const broken = ran();
    expect([broken.code, broken.asked.length]).toEqual([1, before]);
    expect(broken.said).toContain(`error: npm does not say that it took ${name}@1.2.3. Run this again`);
    const again = ran();
    expect(again).toMatchObject({ code: 0, said: expect.stringContaining(`npm has ${name}@1.2.3 from a run before this one`) });
    // Each once, and the starter behind all that it starts.
    expect(names(again.asked)).toEqual(published([...PROGRAMS, STARTER]));
  });
}

test("another package by a name that npm does not serve yet ends the run before anything more goes up", () => {
  const taken = PROGRAMS[2] as string;
  writeFileSync(at("taken"), `${taken}@1.2.3 sha512-other 0\n`);
  const { code, said, asked } = ran();
  expect([code, names(asked)]).toEqual([1, published(PROGRAMS.slice(0, 2))]);
  expect(said).toContain(`error: npm has another ${taken}@1.2.3 than the one of v1.2.3`);
});

test("a refusal that is none of a version that is there ends the run at once", () => {
  writeFileSync(at("refuses"), `${PROGRAMS[1]}@1.2.3\n`);
  expect(ran()).toMatchObject({ code: 1, said: expect.stringContaining("npm error code E500"), asked: { length: 1 } });
  expect(lines("slept")).toEqual([]);
});

const [first, , , linux] = PROGRAMS as [string, string, string, string];
/** What is wrong with a release, and what is said of it. */
const UNFIT: [what: string, make: () => unknown, says: string][] = [
  ["a draft", () => writeFileSync(at("draft"), "true"), "v1.2.3 is not published yet"],
  ["a platform is missing", () => rmSync(at("release", fileOf(linux))), `${linux}@1.2.3 is missing`],
  ["the starter is missing", () => rmSync(at("release", fileOf(STARTER))), "there are 0 starters, not one"],
  ["a starter without a program", () => pack(STARTER, { starts: [] }), `${STARTER}@1.2.3 starts no program`],
  ["another workflow built it", () => pack(linux, { built: "ci.yml refs/tags/v1.2.3 c0ffee" }), "expected --signer-workflow"],
  ["built from another tag", () => pack(linux, { built: "release.yml refs/tags/v1.2.2 c0ffee" }), "expected --source-ref"],
  [
    "built from the tag before it was made anew",
    () => pack(linux, { built: "release.yml refs/tags/v1.2.3 0ld" }),
    "expected --source-digest",
  ],
  ["a program of another version", () => pack(linux, { version: "1.2.2" }), `${linux}@1.2.2, which ${STARTER}@1.2.3 does not start`],
  ["a package of nobody", () => pack("@developerz.ai/other"), `@developerz.ai/other@1.2.3, which ${STARTER}@1.2.3 does not start`],
  ["a program twice", () => pack(linux, { file: "again.tgz" }), `${linux}@1.2.3 is there 2 times`],
  ["npm has another", () => writeFileSync(at("taken"), `${STARTER}@1.2.3 sha512-other -2\n`), `npm has another ${STARTER}@1.2.3`],
  ["npm does not answer", () => writeFileSync(at("away"), ""), `npm does not say whether it has ${first}@1.2.3`],
];
for (const [what, make, says] of UNFIT) {
  test(`nothing goes up when a release is not whole: ${what}`, async () => {
    await make();
    expect(ran()).toEqual({ code: 1, said: expect.stringContaining(says), asked: [] });
  });
}

test("a whole release of another version is not the one of the tag", async () => {
  for (const name of [STARTER, ...PROGRAMS]) await pack(name, { version: "1.2.2" });
  expect(ran()).toEqual({ code: 1, said: expect.stringContaining(`${STARTER}@1.2.2 is not of 1.2.3`), asked: [] });
});

test("an npm that says nothing of a version that is not there is understood", () => {
  writeFileSync(at("older"), "");
  expect(ran()).toMatchObject({ code: 0, asked: { length: 6 } });
});

test("npm has the terminal, or it could not ask for the second factor", async () => {
  writeFileSync(at("factor"), "");
  expect(ran()).toMatchObject({ code: 1, said: expect.stringContaining("EOTP"), asked: [] });
  let said = "";
  const data = (_: unknown, bytes: Uint8Array) => {
    said += Buffer.from(bytes).toString();
  };
  const terminal = new Bun.Terminal({ cols: 200, rows: 50, data });
  const code = await Bun.spawn([script, "v1.2.3"], { env, terminal }).exited;
  terminal.close();
  expect([code, said]).toEqual([0, expect.stringContaining(`+ ${STARTER}@1.2.3`)]);
});
