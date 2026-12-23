import { describe, expect, it } from "bun:test";
import { inFront } from "./front.ts";

describe("a command in front", () => {
  it("runs with its arguments, its environment and its exit code, whether or not there are groups to put it in", () => {
    const { command } = inFront(["sh", "-c", 'echo "$1 $OWN"; exit 3', "sh", "a b"]);
    const r = Bun.spawnSync(command, { env: { ...process.env, OWN: "mine" } });
    expect([r.stdout.toString(), r.exitCode]).toEqual(["a b mine\n", 3]);
  });
});
