// The `http` library's runtime for TypeScript (libs/http/real/ts): tests of what a request can cost the others, on the app
// it was built into.

import { expect, test } from "bun:test";
import { app, waits } from "../../app.ts";
import { program } from "../../program.ts";
import { bugOf } from "../cli/shell.ts";
import { cli } from "../cli/waits/index.ts";
import { Turns } from "../cli/waits/turn.ts";
import { queryOf } from "./request.ts";

/** Somebody who has others beside them. */
class Asked {
  readonly reads = false;
  made = false;
  code: string | undefined;

  constructor(private readonly raises: boolean) {}

  make(): void {
    if (this.raises) throw new TypeError("a test");
    this.made = true;
  }

  stopped(code: string): void {
    this.code = code;
  }
}

test("what is raised costs the request that it came of", () => {
  const all = { program, manifest: app, libraries: [cli(waits)], waits, path: undefined, clock: () => 0n };
  const turns = new Turns(all, () => {}, 0);
  const [raises, other] = [new Asked(true), new Asked(false)];
  expect(turns.take([raises, other], 0, () => {}).ok).toBe(true);
  expect([raises.code, raises.made]).toEqual(["E-RUNTIME", false]);
  expect([other.code, other.made]).toEqual([undefined, true]);
});

test("a bug of a runtime is said without its message", () => {
  expect(bugOf(new TypeError("SECRET-1-"))).toBe("E-RUNTIME: TypeError");
  expect(bugOf("SECRET-1-")).toBe("E-RUNTIME: string");
});

// Far more than a head has room for, so that a second look at all before it for each of them takes minutes.
test("a name of a query costs the same behind many", () => {
  const names = Array.from({ length: 200_000 }, (_, i) => `n${i}`);
  const began = performance.now();
  expect(queryOf(names.join("&")).size).toBe(names.length);
  expect(queryOf("n&".repeat(names.length)).get("n")?.length).toBe(names.length);
  expect(performance.now() - began).toBeLessThan(10_000);
});
