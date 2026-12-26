// The `http` library's runtime for TypeScript (libs/http/real/ts): tests of what a request can cost the others, on the app
// it was built into.

import { expect, spyOn, test } from "bun:test";
import * as fs from "node:fs";
import { mkdirSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { app, waits } from "../../app.ts";
import { program } from "../../program.ts";
import { bugOf } from "../cli/shell.ts";
import { Calls } from "../cli/waits/calls.ts";
import { cli } from "../cli/waits/index.ts";
import { Turns } from "../cli/waits/turn.ts";
import { queryOf } from "./request.ts";
import { Door } from "./serve.ts";

/** Somebody who has others beside them. */
class Asked {
  readonly reads = false;
  spoke = false;
  made = false;
  code: string | undefined;

  constructor(private readonly raises: boolean) {}

  /** Before it raises it says a line. */
  make(w: unknown): void {
    if (this.raises) {
      (w as { readonly fx: { readonly out: { line(text: string): void } } }).fx.out.line("lost");
      this.spoke = true;
      throw new TypeError("a test");
    }
    this.made = true;
  }

  stopped(code: string): void {
    this.code = code;
  }
}

/** What `run` gives, and what it wrote for whoever runs the app: a check that provokes a bug takes what is said of it. */
async function heard<T>(run: () => T | Promise<T>): Promise<readonly [T, string]> {
  let said = "";
  const write = spyOn(fs, "writeSync").mockImplementation(((_: number, bytes: Uint8Array) => {
    said += new TextDecoder().decode(bytes);
    return bytes.length;
  }) as typeof fs.writeSync);
  try {
    return [await run(), said];
  } finally {
    write.mockRestore();
  }
}

test("what is raised costs the request that it came of", async () => {
  const all = { program, manifest: app, libraries: [cli(waits)], waits, path: undefined, clock: () => 0n };
  const turns = new Turns(all, () => {}, 0);
  const [raises, other] = [new Asked(true), new Asked(false)];
  const [took, said] = await heard(() => turns.take([raises, other], 0, () => {}));
  expect(said).toBe("error: E-RUNTIME: TypeError\n");
  expect(took.ok && took.value.lines).toEqual([]);
  expect([raises.code, raises.spoke, raises.made]).toEqual(["E-RUNTIME", true, false]);
  expect([other.code, other.made]).toEqual([undefined, true]);
});

/** The maker of a call has died when its lock is free. Where nobody can look, it lives. */
test("a maker that nobody can look at lives", () => {
  const dir = mkdtempSync(join(tmpdir(), "lib-http-"));
  const calls = new Calls(join(dir, "store"), waits.asks, [], () => {});
  (calls as unknown as { others: readonly bigint[] }).others = [7n];
  expect(calls.isReady()).toBe(true);
  const lock = join(dir, "store.call.7.lock");
  rmSync(lock);
  mkdirSync(lock);
  expect(calls.isReady()).toBe(false);
  rmSync(dir, { recursive: true });
});

test("what is raised on a connection is a 500 to its request", async () => {
  const raises = new Proxy({}, { get: () => raise() });
  const raise = () => {
    throw new TypeError("a test");
  };
  const door = new Door(raises as never, {} as never, {} as never);
  const request = new Request("http://a.example/b", { headers: { host: "a.example" } });
  const [{ status }, said] = await heard(() => door.answer(request, () => {}));
  expect([status, door.isIdle]).toEqual([500, true]);
  expect(said).toMatch(
    /^error: E-RUNTIME: TypeError\n\{"at":.*"status":500,"error":"Stopped","stop":"E-RUNTIME".*\}\n$/,
  );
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
