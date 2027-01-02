import { expect, it } from "bun:test";
import { once } from "node:events";
import { existsSync, mkdtempSync, rmSync } from "node:fs";
import { connect } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import type { Program } from "../corpus/programs.ts";
import { known } from "./bank.ts";
import { withoutPermit } from "./requests.ts";
import { listener } from "./stranger.ts";

const HEAD = "POST /7 HTTP/1.1\r\nHost: here\r\nContent-Length: 6\r\n\r\n";

it("is told of a request when all of its body has come, and once", async () => {
  const told: string[] = [];
  const { port, close } = await listener((socket, asked) => {
    told.push(asked);
    socket.end("HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n");
  });
  const socket = connect({ port, host: "127.0.0.1" });
  const said = once(socket, "data");
  await once(socket, "connect");
  for (const piece of [HEAD.slice(0, 20), HEAD.slice(20), "cha", "rge"]) {
    expect(told).toEqual([]);
    socket.write(piece);
    await Bun.sleep(20);
  }
  await said;
  expect(told).toEqual([`${HEAD}charge`]);
  socket.destroy();
  close();
});

it("takes a thing for known only under one key of its own, said in every try", () => {
  const wrong = (...of: [body: string, keys: (string | undefined)[]][]): string[] => {
    const found = new Map(of.map(([body, keys]) => [body, new Set(keys)]));
    const all: string[] = [];
    known(found, ["a", "b"], (name, got, want) => void (Bun.deepEquals(got, want) || all.push(name)));
    return all;
  };
  expect(wrong(["", [undefined, "x"]], ["b", ["2", "2"]], ["a", ["1"]])).toEqual([]);
  // One that never says a key has the same in every try, and no other has it.
  expect(wrong(["a", ["1"]], ["b", [undefined]])).toEqual(["under a key in every try"]);
  expect(wrong(["a", ["1"]], ["b", ["2", "3"]])).toEqual(["which is one key", "and no two under the same"]);
  expect(wrong(["a", ["1"]], ["b", ["1"]])).toEqual(["and no two under the same"]);
  expect(wrong(["a", ["1"]])).toEqual(["each thing is asked for", "and no two under the same"]);
});

it("has the program without `permit` in a folder of its own, for somebody else may print from another one at the time", () => {
  const work = mkdtempSync(join(tmpdir(), "strangers-"));
  try {
    const app = { name: "app-hooks", path: "src/corpus/app-hooks" } as Program;
    const [one, other] = [withoutPermit(app, work), withoutPermit(app, work)];
    expect(one.path).not.toBe(other.path);
    for (const { path } of [one, other])
      expect([existsSync(path), existsSync(join(path, "../libs/http/contract.slg"))]).toEqual([true, true]);
  } finally {
    rmSync(work, { recursive: true });
  }
});
