import { expect, spyOn, test } from "bun:test";
import { join } from "node:path";
import { asked } from "./asked.ts";

test("how much was asked is said, and nothing is no answer", () => {
  const said = spyOn(console, "log").mockImplementation(() => undefined);
  try {
    asked(3, "links");
    expect(said.mock.calls).toEqual([["asked: 3 links"]]);
    for (const none of [0, Number.NaN]) expect(() => asked(none, "links")).toThrow("nothing asked: there were no links");
    expect(said).toHaveBeenCalledTimes(1);
  } finally {
    said.mockRestore();
  }
});

test("a shell script says the same, and ends", () => {
  const run = (n: string) =>
    Bun.spawnSync(["bash", "-c", `set -euo pipefail; source "$1"; asked "$2" links; echo on`, "x", join(import.meta.dir, "asked.sh"), n]);
  const said = (n: string) => {
    const { exitCode, stdout, stderr } = run(n);
    return [exitCode, stdout.toString(), stderr.toString()];
  };
  expect(said("3")).toEqual([0, "asked: 3 links\non\n", ""]);
  for (const none of ["0", "", "x"]) expect(said(none)).toEqual([1, "", "nothing asked: there were no links\n"]);
});
