// The answers that the processes of a machine share, against a `gh` that says what a file says.
import { afterAll, beforeEach, expect, it } from "bun:test";
import { chmodSync, mkdtempSync, readdirSync, readFileSync, rmSync, utimesSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { hear, shared } from "./hear.ts";

const GH = `#!/usr/bin/env bash
echo "$*" >> "$FAKE/asked"
now=$(cat "$FAKE/says")
if [[ $now == lost ]]; then echo "gh: Bad Gateway (HTTP 502)" >&2; exit 1; fi
if [[ "$*" == *"If-None-Match: \\"$now\\""* ]]; then printf 'HTTP/2.0 304 Not Modified\\r\\n\\r\\n'; echo "gh: HTTP 304" >&2; exit 1; fi
printf 'HTTP/2.0 200 OK\\r\\nEtag: "%s"\\r\\n\\r\\n{"it":"%s"}\\n\\nmore\\n' "$now" "$now"
`;
const dir = mkdtempSync(join(tmpdir(), "hear-"));
const { PATH, FAKE } = process.env;
afterAll(() => {
  Object.assign(process.env, { PATH, FAKE: FAKE ?? "" });
  rmSync(dir, { recursive: true });
});

const says = (what: string): void => writeFileSync(join(dir, "says"), what);
const asked = (): number => readFileSync(join(dir, "asked"), "utf8").split("\n").length - 1;

beforeEach(() => {
  writeFileSync(join(dir, "gh"), GH);
  chmodSync(join(dir, "gh"), 0o755);
  writeFileSync(join(dir, "asked"), "");
  rmSync(join(dir, "said"), { recursive: true, force: true });
  Object.assign(process.env, { PATH: `${dir}:${PATH}`, FAKE: dir });
  shared.dir = join(dir, "said");
});

it("an answer that is young enough is not asked for again, and an old one only for whether it is another", async () => {
  says("a");
  const a = '{"it":"a"}\n\nmore';
  expect([await hear("x"), await hear("x", 60_000), asked()]).toEqual([a, a, 1]);
  expect([await hear("x"), asked()]).toEqual([a, 2]);
  says("b");
  expect([await hear("x", 60_000), await hear("y", 60_000)]).toEqual([a, a.replace("a", "b")]);
  expect([await hear("x"), asked()]).toEqual([a.replace("a", "b"), 4]);
  const [list = ""] = readdirSync(join(dir, "said")).filter((name) => name.startsWith("asked-"));
  expect(readFileSync(join(dir, "said", list), "utf8").replace(/^\S+ \d+ /gm, "")).toBe("new x\nsame x\nnew y\nnew x\n");
});

it("no answer is none, and leaves the one before", async () => {
  says("a");
  await hear("x");
  says("lost");
  await expect(hear("x")).rejects.toThrow("HTTP 502");
  expect(await hear("x", 60_000)).toContain('"a"');
});

it("what nobody has asked for a day is not kept", async () => {
  says("a");
  await hear("x");
  const [old = ""] = readdirSync(join(dir, "said")).filter((name) => name.endsWith(".json"));
  utimesSync(join(dir, "said", old), 0, 0);
  await hear("y");
  expect(readdirSync(join(dir, "said"))).not.toContain(old);
});

it("without a folder each asks for itself", async () => {
  shared.dir = undefined;
  says("a");
  await hear("x", 60_000);
  await hear("x", 60_000);
  expect(asked()).toBe(2);
});
