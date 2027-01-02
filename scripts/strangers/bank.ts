// A bank that takes the money once for a key, and whose answers get lost: the app of src/corpus/app-pays asks until it hears
// one, is killed in between, and is known by one key all the way (libs/http/README.md, "The same call is known by its key").
import type { Subprocess } from "bun";
import type { App } from "./app.ts";
import { OK } from "./replies.ts";
import { listener } from "./stranger.ts";

type Is = (name: string, got: unknown, want: unknown) => void;

const NOBODY = "HTTP/1.1 404 No\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
/** The answers to the money that are lost, of six: one try of the five asks twice, for the app is killed while it waits. */
const LOST = 5;
/** Which of them is asked when the app is killed. */
const KILLED = 3;
/** So long all of it may take. The tries are 200 ms apart. */
const PATIENCE_MS = 60_000;

/** The key that a request is asked under; nothing where it says none. */
type Key = string | undefined;
const keyOf = (asked: string): Key => /\r\nIdempotency-Key: ([^\r]+)\r\n/i.exec(asked)?.[1];

/**
 * Orders by `args`, kills the app in the third try of the calls that `counts` names, and gives the key of each of them.
 * `isCut`: the process that was killed is the one that made that call, for its connection broke.
 */
async function until(
  app: App,
  args: (port: number) => string[],
  counts: (asked: string) => boolean,
): Promise<{ keys: Key[]; all: string[]; isCut: boolean }> {
  const all: string[] = [];
  const keys: Key[] = [];
  let isCustomer = false;
  const third = Promise.withResolvers<void>();
  const cut = Promise.withResolvers<true>();
  const last = Promise.withResolvers<void>();
  const { port, close } = await listener((socket, asked) => {
    if (asked.startsWith("GET")) return void socket.end(isCustomer ? OK : NOBODY);
    all.push(asked);
    if (!counts(asked)) {
      isCustomer = true;
      return void socket.end(OK);
    }
    keys.push(keyOf(asked));
    if (keys.length === KILLED) {
      socket.on("close", () => cut.resolve(true));
      return third.resolve();
    }
    if (keys.length <= LOST) return void socket.destroy();
    socket.end(OK);
    last.resolve();
  });
  const alive: Subprocess[] = [];
  const serves = () => alive[alive.push(app.start(["serve", "--port", "0"])) - 1];
  const inTime = Bun.sleep(PATIENCE_MS);
  // A command makes the first try and is gone when that has failed: all others are made by the one that stays.
  await app.run(args(port));
  const first = serves();
  await Promise.race([third.promise, inTime]);
  first?.kill("SIGKILL");
  await first?.exited;
  const isCut = (await Promise.race([cut.promise, Bun.sleep(2_000)])) === true;
  serves();
  await Promise.race([last.promise, inTime]);
  // What the answer changes is written a moment later.
  await Bun.sleep(1_000);
  for (const one of alive) one.kill("SIGKILL");
  await Promise.all(alive.map((one) => one.exited));
  close();
  return { keys, all, isCut };
}

/** Loses the first answer to each thing that is asked for, and gives the keys under which each was asked. */
async function each(app: App, args: (port: number) => string[], end: string): Promise<Map<string, Set<Key>>> {
  const keys = new Map<string, Set<Key>>();
  const last = Promise.withResolvers<void>();
  const { port, close } = await listener((socket, asked) => {
    const body = asked.split("\r\n\r\n")[1] ?? "";
    const known = keys.get(body);
    keys.set(body, (known ?? new Set()).add(keyOf(asked)));
    if (known === undefined) return void socket.destroy();
    socket.end(OK);
    if (body === end) last.resolve();
  });
  const serves = app.start(["serve", "--port", "0"]);
  await app.run(args(port));
  await Promise.race([last.promise, Bun.sleep(PATIENCE_MS)]);
  // What the answer changes is written a moment later.
  await Bun.sleep(1_000);
  serves.kill("SIGKILL");
  await serves.exited;
  close();
  return keys;
}

/** Judges under which keys each of the `things` was asked, by its body. What only asks has none, and a key that nobody has to know. */
export function known(found: Map<string, Set<Key>>, things: string[], is: Is): void {
  const named = [...found].filter(([body]) => body !== "");
  const those = (wrong: (of: Set<Key>) => boolean) => named.filter(([, of]) => wrong(of)).map(([body]) => body);
  is("each thing is asked for", named.map(([body]) => body).sort(), things.toSorted());
  is(
    "under a key in every try",
    those((of) => of.has(undefined)),
    [],
  );
  is(
    "which is one key",
    those((of) => of.size !== 1),
    [],
  );
  is("and no two under the same", new Set(named.flatMap(([, of]) => [...of])).size, things.length);
}

export async function bank(app: () => App, is: Is): Promise<void> {
  const pays = app();
  const charged = await until(
    pays,
    (port) => ["pay", "7", `http://127.0.0.1:${port}/7`],
    (asked) => asked.endsWith("\r\n\r\ncharge"),
  );
  is("the money is asked for in five tries, once more after the kill, under one key", charged.keys, Array(LOST + 1).fill("charge-7"));
  is("whoever was killed had asked for it", charged.isCut, true);
  is("the customer is made once", charged.all.filter((asked) => asked.endsWith("customer")).map(keyOf), ["customer-7"]);
  is("and it is paid", (await pays.run(["list"])).out, "7 paid\n");

  const tells = app();
  const { keys, isCut } = await until(
    tells,
    (port) => ["tell", "8", `http://127.0.0.1:${port}/8`],
    () => true,
  );
  is("one that the app gives is asked under as often", keys.length, LOST + 1);
  is("also when it was killed", isCut, true);
  is("and is one key", [new Set(keys).size, /^[0-9a-f]{32}$/.test(keys[0] ?? "")], [1, true]);
  is("and it is told", (await tells.run(["list"])).out, "8 told\n");

  const closes = app();
  const found = await each(closes, (port) => ["close", "900", `http://127.0.0.1:${port}/900`], "end of 900");
  known(found, [...["one", "two", "part 1", "part 2", "end"].map((of) => `${of} of 900`), "large 900"], is);
  is("and it is closed", (await closes.run(["list"])).out, "900 closed\n");
}
