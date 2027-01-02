// What an app that calls strangers has to do, in every language: libs/http/README.md, "How a call leaves".
import { createHmac } from "node:crypto";
import { chmodSync, existsSync, mkdirSync, readFileSync, renameSync, rmdirSync, writeFileSync } from "node:fs";
import { connect, createServer, type Socket } from "node:net";
import { join } from "node:path";
import { openToOthers } from "../corpus/files.ts";
import { endOf } from "../corpus/process.ts";
import { App } from "./app.ts";
import type { Certificates } from "./certificates.ts";
import { HEAD, OK, REPLIES } from "./replies.ts";
import { table } from "./requests.ts";
import { CALLER, leaks, MARKS } from "./secrets.ts";
import { listener, listening, stranger } from "./stranger.ts";

/** What one program is asked, and where its answers go. */
export type Judge = {
  app: () => App;
  certificates: Certificates;
  is: (name: string, got: unknown, want: unknown) => void;
};

/** A path and a query as a secret address has them. */
const HIDDEN = `/${MARKS.path}?q=${MARKS.query}`;
const at = (port: number, path = HIDDEN): string => `http://127.0.0.1:${port}${path}`;
/** All that a call can have of a secret. A signature has the time in it. */
const UNSIGNED = [MARKS.body, "--bearer", MARKS.bearer, "--key", MARKS.key];
const SECRETS = [...UNSIGNED, "--sign", MARKS.sign];
const KEY = /\r\nIdempotency-Key: ([0-9a-f]{32})\r\n/;

/** Every reply, whole and in pieces of a byte. */
async function replies({ app, is }: Judge): Promise<void> {
  const one = async (name: string, says: string, comes: string, inPieces: boolean) => {
    const { port, close } = await stranger(async (socket) => {
      for (const piece of inPieces ? says : [says]) {
        socket.write(piece, "latin1");
        if (inPieces) await Bun.sleep(1);
      }
      socket.end();
    });
    is(name, await app().call(["post", at(port), ...SECRETS, "--inside"]), comes);
    close();
  };
  await Promise.all(
    Object.entries(REPLIES).flatMap(([name, [says, comes]]) => [
      one(name, says, comes, false),
      ...(says.length <= 260 ? [one(`${name}, in pieces`, says, comes, true)] : []),
    ]),
  );
}

/** So long a reply without an end may be read: a call has 60 s, and then a word for it. */
const ENDLESS_MS = 90_000;
/** What a reply may take of the machine, of which 1 MiB is kept. */
const ROOM_MIB = 256;

/** What a process has in memory now; 0 where the system has no file that says it. */
function mibOf(pid: number): number {
  const status = `/proc/${pid}/status`;
  return existsSync(status) ? Number(/^VmRSS:\s+([0-9]+) kB$/m.exec(readFileSync(status, "utf8"))?.[1] ?? 0) / 1024 : 0;
}

/**
 * What a reply may take of the machine. The most that comes for 1 MiB: a size and two ends of a line for each byte. And one
 * that has no end is over when it has said too much, for whoever reads it has not taken what came meanwhile.
 */
async function room({ app, certificates, is }: Judge): Promise<void> {
  const says = `${HEAD}Transfer-Encoding: chunked\r\n\r\n${"1\r\na\r\n".repeat(1_048_576)}0\r\n\r\n`;
  const { port, close } = await stranger((socket) => socket.end(says, "latin1"));
  const one = app();
  const { code, mib } = await one.run(["get", at(port), "--inside"]);
  is("1 MiB in chunks of a byte", [code, await one.said(1)], [0, `200 ${"a".repeat(1_048_576)}`]);
  is(`and so it takes less than ${ROOM_MIB} MiB, not ${Math.round(mib)}`, mib < ROOM_MIB, true);
  close();
  const some = "1\r\na\r\n".repeat(100_000);
  const goesOn = (socket: Socket) => {
    if (!socket.destroyed) socket.write(some, "latin1", () => setImmediate(goesOn, socket));
  };
  for (const [host, shows] of [["127.0.0.1"], ["localhost", certificates.of("localhost")]] as const) {
    const it = await stranger((socket) => {
      socket.write(`${HEAD}Transfer-Encoding: chunked\r\n\r\n`);
      goesOn(socket);
    }, shows);
    const url = `${shows ? "https" : "http"}://${host}:${it.port}/`;
    const p = app().start(["get", url, "--inside"], { SSL_CERT_FILE: certificates.root });
    // Ended before one that takes all that comes has the memory of this machine.
    const until = performance.now() + ENDLESS_MS;
    const look = setInterval(() => {
      if (mibOf(p.pid) > ROOM_MIB || performance.now() > until) p.kill("SIGKILL");
    }, 100);
    const err = await new Response(p.stderr).text();
    await p.exited;
    clearInterval(look);
    const mib = (p.resourceUsage()?.maxRSS ?? 0) / 1024 / 1024;
    is(`chunks without an end, ${url.split(":")[0]}`, /"why":"(\w+)"/.exec(err)?.[1], "size");
    is(`and they take less than ${ROOM_MIB} MiB, not ${Math.round(mib)}`, mib < ROOM_MIB, true);
    it.close();
  }
}

/** The bytes of a request, a signature that others can check, and a key for each call that is no other's. */
async function requests({ app, is }: Judge): Promise<void> {
  const { port, heard, close } = await listener((socket) => socket.end(OK));
  const own = `Host: 127.0.0.1:${port}\r\nConnection: close\r\nUser-Agent: spec-lang\r\n`;
  const [first, second] = [app(), app()];

  is("get", await first.call(["get", at(port, "/a%20b?x=1&y=%C3%BC#f"), "--inside"]), "200 ok");
  is("the bytes of a get", heard.pop(), `GET /a%20b?x=1&y=%C3%BC HTTP/1.1\r\n${own}X-Number: 1\r\n\r\n`);

  // Its last letter has bits that no byte takes, which some decoders refuse.
  const secret = "whsec_AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGB==";
  const post = ["post", at(port, "/b"), "grüß", "--bearer", "t0", "--key", "k 1", "--sign", secret, "--inside"];
  is("post", await first.call(post), "200 ok");
  const asked = Buffer.from(heard.pop() ?? "", "latin1").toString();
  const key = KEY.exec(asked)?.[1] ?? "no key";
  const seconds = /\r\nWebhook-Timestamp: ([0-9]+)\r\n/.exec(asked)?.[1] ?? "no time";
  const hash = createHmac("sha256", Buffer.from(secret.slice("whsec_".length), "base64"));
  const signature = hash.update(`${key}.${seconds}.grüß`).digest("base64");
  is(
    "the bytes of a post",
    asked,
    `POST /b HTTP/1.1\r\n${own}Content-Type: text/plain; charset=utf-8\r\nContent-Length: 6\r\nIdempotency-Key: ${key}\r\n` +
      `Authorization: Bearer t0\r\nWebhook-Id: ${key}\r\nWebhook-Timestamp: ${seconds}\r\nWebhook-Signature: v1,${signature}\r\n` +
      "X-Number: 2\r\nX-Api-Key: k 1\r\n\r\ngrüß",
  );
  is("the time of a signature is now", Math.abs(Number(seconds) - Date.now() / 1000) < 60, true);

  is("post nothing", await first.call(["post", at(port, "/c"), "", "--inside"]), "200 ok");
  const next = KEY.exec(heard.at(-1) ?? "")?.[1];
  const empty = `POST /c HTTP/1.1\r\n${own}Content-Length: 0\r\nIdempotency-Key: ${next}\r\nX-Number: 3\r\n\r\n`;
  is("the bytes of a post of nothing", heard.pop(), empty);

  // The run of the third call has the same number in both stores.
  for (const path of ["/x", "/y", "/z"]) await second.call(["post", at(port, path), "", "--inside"]);
  const other = KEY.exec(heard.at(-1) ?? "")?.[1];
  is("another run and another store have other keys", new Set([key, next, other, undefined]).size, 4);
  is("the store and its locks are their owner's alone", first.mode(), "600");
  close();
}

/** What a `Url` may have and a reader of addresses may not like, and what of it leaves: all but what stands behind `#`. Whoever
    does not like one says it, so each has a secret. */
const PATHS: readonly string[] = [
  `/${MARKS.path}|b`,
  `/${MARKS.path}[b]`,
  `/${MARKS.path}%zz`,
  `/${MARKS.path}//b;c=d,e`,
  `/?q=${MARKS.query}|b^c\`d`,
  `/?q=${MARKS.query}[c]`,
  `/?q=${MARKS.query}%zz`,
  `/?q=${MARKS.query}?b/c@d:e`,
  `/${MARKS.path}?`,
  `/${MARKS.path}?#b`,
];

async function addresses({ app, is }: Judge): Promise<void> {
  const { port, heard, close } = await stranger((socket) => socket.end(OK));
  const one = app();
  for (const path of PATHS) {
    is(`the address ${path}`, await one.call(["get", at(port, path), "--inside"]), "200 ok");
    is(`what leaves for ${path}`, heard.pop()?.split("\r\n")[0], `GET ${path.replace(/#.*/, "")} HTTP/1.1`);
  }
  // Nor does the line that says why have it.
  is("nobody is there, by such an address", await one.call(["get", at(1, PATHS[0]), "--inside"]), "connect");
  close();
}

/** What never leaves. */
async function refusals({ app, is }: Judge): Promise<void> {
  const { port, heard, close } = await stranger((socket) => socket.end(OK));
  const one = app();
  const post = ["post", at(port), MARKS.body];
  is("a token with a line in it", await one.call([...post, "--bearer", `${MARKS.bearer}\r\nX: y`, "--inside"]), "request");
  is("a key that is none", await one.call([...post, "--key", "", "--inside"]), "request");
  is("a token in the open", await one.call(["post", `http://a.example${HIDDEN}`, ...SECRETS]), "request");
  is("another scheme", await one.call(["get", `ftp://a.example${HIDDEN}`]), "request");
  for (const [size, code] of [
    [23, 2],
    [24, 0],
    [64, 0],
    [65, 2],
    [66, 2],
  ] as const) {
    const secret = `whsec_${Buffer.alloc(size, 1).toString("base64")}`;
    is(`a secret of ${size} bytes`, (await app().run(["post", "ftp://a.example/", "a", "--sign", secret])).code, code);
  }
  is("not inside", await one.call(["get", at(port)]), "inside");
  is("inside by its name", await one.call(["get", `http://localhost:${port}${HIDDEN}`]), "inside");
  is("nobody was asked", heard, []);
  is("nobody is there", await one.call(["get", `http://127.0.0.1:1${HIDDEN}`, "--inside"]), "connect");
  is("a name of nobody", await one.call(["get", `https://nobody.invalid${HIDDEN}`, "--inside"]), "address");
  is("a name of digits and dots that is no address", await one.call(["get", "http://8.8.8.8../", "--inside"]), "address");
  close();
}

/** Who somebody is, by a certificate. */
async function identities({ app, certificates, is }: Judge): Promise<void> {
  const trust = { SSL_CERT_FILE: certificates.root };
  const cases = [
    ["localhost", "localhost", "200 ok"],
    ["address", "127.0.0.1", "200 ok"],
    ["other", "localhost", "certificate"],
    ["localhost", "127.0.0.1", "certificate"],
    ["spelled", "127.0.0.1", "certificate"],
    ["expired", "localhost", "certificate"],
    ["self", "localhost", "certificate"],
  ] as const;
  const shown = cases.map(async ([name, host, comes]) => {
    const { port, heard, close } = await stranger((socket) => socket.end(OK), certificates.of(name));
    is(
      `the certificate ${name} of ${host}`,
      await app().call(["post", `https://${host}:${port}${HIDDEN}`, ...SECRETS, "--inside"], trust),
      comes,
    );
    is(`the certificate ${name} of ${host}: what is said to it`, heard.length, comes === "certificate" ? 0 : 1);
    close();
  });
  await Promise.all(shown);

  const { port, close } = await stranger((socket) => socket.end(OK), certificates.of("localhost"));
  const get = ["get", `https://localhost:${port}/`, "--inside"];
  is("a root that this machine does not trust", await app().call(get), "certificate");
  const one = app();
  const keys = join(one.dir, "keys");
  is("a variable that asks for the keys of TLS", await one.call(get, { ...trust, SSLKEYLOGFILE: keys }), "200 ok");
  is("nobody gives them away", existsSync(keys), false);
  const elsewhere = { SSL_CERT_FILE: "/nowhere", SSL_CERT_DIR: certificates.folder };
  is("a root in a folder that nothing here says is read", await app().call(get, elsewhere), "certificate");
  is("a file that is not there", await app().call(get, { SSL_CERT_FILE: "/nowhere" }), "certificate");
  close();

  // The connection ends, and nobody says whose end that is.
  const ends = async (name: string, says: string, comes: string) => {
    const it = await stranger((socket) => {
      socket.write(says);
      setTimeout(() => socket.destroy(), 50);
    }, certificates.of("localhost"));
    is(name, await app().call(["get", `https://localhost:${it.port}/`, "--inside"], trust), comes);
    it.close();
  };
  await ends("TLS that may be cut off", `${HEAD}\r\nall`, "broken");
  await ends("TLS that is cut off", `${HEAD}Content-Length: 10\r\n\r\nhalf`, "broken");
  await ends("TLS that is cut off behind its reply", `${HEAD}Content-Length: 3\r\n\r\nall`, "200 all");

  const plain = await listening(createServer((socket) => socket.on("error", () => {}).once("data", () => socket.end(OK))));
  is("no TLS there", await app().call(["get", `https://localhost:${plain.port}/`, "--inside"], trust), "connect");
  plain.close();
}

/** A tunnel for `https`, on which the proxy looks the name up; the whole address for `http`. */
async function proxies({ app, certificates, is }: Judge): Promise<void> {
  const end = await stranger((socket) => socket.end(OK), certificates.of("other"));
  const proxy = await stranger((socket, asked) => {
    if (!asked.startsWith("CONNECT")) return void socket.end(OK);
    if (!asked.startsWith("CONNECT good.test:")) return void socket.end("HTTP/1.1 403 No\r\nContent-Length: 0\r\n\r\n");
    socket.removeAllListeners("data");
    const on = connect(end.port, "127.0.0.1", () => {
      socket.write("HTTP/1.1 200 Fine\r\n\r\n");
      socket.pipe(on).pipe(socket);
    });
    on.on("error", () => {});
  });
  const password = MARKS["proxy's password"];
  const by = { SSL_CERT_FILE: certificates.root, https_proxy: `http://me:${password}%20is@127.0.0.1:${proxy.port}` };
  const get = ["post", `https://a.example${HIDDEN}`, ...SECRETS];
  is("through a proxy", await app().call(["get", "https://good.test/", "--inside"], by), "200 ok");
  const hears = `CONNECT good.test:443 HTTP/1.1\r\nHost: good.test:443\r\nProxy-Authorization: Basic ${btoa(`me:${password} is`)}\r\n\r\n`;
  is("what a proxy hears", proxy.heard.pop(), hears);
  is("what is heard behind it", end.heard.pop()?.split("\r\n")[1], "Host: good.test");
  is("a proxy that refuses", await app().call(get, by), "proxy");
  is("a proxy that is not there", await app().call(get, { HTTPS_PROXY: "127.0.0.1:1" }), "proxy");
  is("a proxy of another kind", await app().call(get, { HTTPS_PROXY: "socks5://127.0.0.1:1" }), "proxy");
  for (const address of [`http://me:${password}%zz@127.0.0.1:1`, `http://me:${password}@[bad`, `${password}:none`]) {
    is(`a proxy that is none, ${address}`, await app().call(get, { https_proxy: address }), "proxy");
  }
  is("inside, though there is a proxy", await app().call(["get", "https://localhost/"], by), "inside");

  const open = { http_proxy: `127.0.0.1:${proxy.port}` };
  is("http through a proxy", await app().call(["get", "http://a.example/x?y"], open), "200 ok");
  is("what it hears then", proxy.heard.pop()?.split("\r\n").slice(0, 2), ["GET http://a.example/x?y HTTP/1.1", "Host: a.example"]);

  const near = await stranger((socket) => socket.end(OK));
  const inside = ["get", at(near.port), "--inside"];
  is("left out", await app().call(inside, { http_proxy: "127.0.0.1:1", no_proxy: "x.test, .0.0.1" }), "200 ok");
  // A server that is started for each request has a header `Proxy` in this one.
  is("HTTP_PROXY is no proxy", await app().call(inside, { HTTP_PROXY: "127.0.0.1:1" }), "200 ok");
  for (const one of [end, proxy, near]) one.close();
}

/** Nobody waits for ever: 10 s for a connection, TLS and all, and 60 s for the whole. */
async function times({ app, certificates, is }: Judge): Promise<void> {
  const one = async (name: string, port: number, scheme: string, comes: string, after: number) => {
    const env = { SSL_CERT_FILE: certificates.root };
    const { came, seconds } = await app().timed(["post", `${scheme}://localhost:${port}${HIDDEN}`, ...SECRETS, "--inside"], env);
    is(name, came, comes);
    is(`${name}: after ${after} s`, seconds >= after - 0.5 && seconds < after + 10, true);
  };
  const silent = await listening(createServer((socket) => socket.on("error", () => {})));
  const drops = await stranger((socket) => {
    socket.write(`${HEAD}Content-Length: 1000\r\n\r\n`);
    const drop = setInterval(() => socket.write("a"), 500);
    socket.on("close", () => clearInterval(drop));
  });
  await Promise.all([
    one("no word of TLS", silent.port, "https", "connect", 10),
    one("no word at all", silent.port, "http", "time", 60),
    one("a byte now and then", drops.port, "http", "time", 60),
  ]);
  for (const it of [silent, drops]) it.close();
}

/** So long an app waits by `within`, and so late an answer comes that is too late. */
const [IN_TIME_S, LATE_S] = [10, 40];

/**
 * A race of a call and a time: an answer in time wins it, and one that is late is not waited for. The same for a run without a
 * key, whose key is its number, and for runs that have one: the two are told apart where a run is woken.
 */
async function races({ app, is }: Judge): Promise<void> {
  const one = async (keyed: string, after: number, comes: string) => {
    const { port, close } = await stranger((socket) => {
      const answer = setTimeout(() => socket.end(OK), after * 1000);
      socket.on("close", () => clearTimeout(answer));
    });
    const from = performance.now();
    is(`an answer after ${after} s, key: ${keyed}`, await app().call(["within", at(port), keyed, "--inside"]), comes);
    const seconds = (performance.now() - from) / 1000;
    if (after > 0) is(`it is over at its time, not after ${seconds.toFixed(1)} s`, seconds >= IN_TIME_S && seconds < LATE_S, true);
    close();
  };
  const runs = ["nothing", "number", "pair"].flatMap((keyed) => [one(keyed, 0, "200 ok"), one(keyed, LATE_S, "504 too late")]);
  await Promise.all(runs);
}

/** Killed while its call is out, it asks again, and whoever is asked can tell. */
async function kills({ app, is }: Judge): Promise<void> {
  let answers = false;
  const { promise: isAsked, resolve } = Promise.withResolvers<void>();
  const { port, heard, close } = await stranger((socket) => {
    if (answers) socket.end(OK);
    resolve();
  });
  const one = app();
  const killed = one.start(["post", at(port), ...UNSIGNED, "--inside"]);
  await Promise.race([isAsked, killed.exited]);
  killed.kill("SIGKILL");
  await killed.exited;
  one.wrote.push({ doing: "a call that is killed", on: "stderr", text: await new Response(killed.stderr).text() });
  answers = true;
  // Whoever comes next goes on with it, and says so once the reply is there.
  await one.run(["list"]);
  is("what is asked again after a kill", await one.said(1), "200 ok");
  is("it is asked twice", heard.length, 2);
  is("in the same words, with the same key", heard[1], heard[0]);
  is("which is one", KEY.test(heard[0] ?? ""), true);
  close();
}

/** Does it while the program stands still: one that looks between two steps finds no lock, and makes one that is free. */
async function halted(program: Bun.Subprocess, doing: () => void): Promise<void> {
  program.kill("SIGSTOP");
  const stands = () =>
    Bun.spawnSync(["ps", "-o", "stat=", "-p", `${program.pid}`])
      .stdout.toString()
      .trim()
      .startsWith("T");
  while (program.exitCode === null && program.signalCode === null && !stands()) await Bun.sleep(5);
  doing();
  program.kill("SIGCONT");
}

/** One that stays goes on where nobody can say whether the maker of a call lives, and tries now and then to write its store. */
async function stays({ app, is }: Judge): Promise<void> {
  const one = app();
  let answers = false;
  let asked = Promise.withResolvers<void>();
  const { port, close } = await stranger((socket) => {
    if (answers) chmodSync(one.dir, 0o500);
    if (answers) socket.end(OK);
    asked.resolve();
  });
  const maker = one.start(["post", at(port), ...UNSIGNED, "--inside"]);
  await Promise.race([asked.promise, maker.exited]);
  const stays = one.start(["serve", "--port", "0"]);
  // It looks every second.
  await Bun.sleep(2_000);
  const lock = join(one.dir, ".hooks.json.call.1.lock");
  await halted(stays, () => {
    renameSync(lock, `${lock}.away`);
    mkdirSync(lock);
  });
  await Bun.sleep(3_000);
  is("the lock of a maker that nobody can look at ends nobody", stays.exitCode, null);
  await halted(stays, () => {
    rmdirSync(lock);
    renameSync(`${lock}.away`, lock);
  });

  answers = true;
  asked = Promise.withResolvers();
  maker.kill("SIGKILL");
  await Promise.race([asked.promise, stays.exited]);
  await Bun.sleep(5_000);
  chmodSync(one.dir, 0o700);
  await Bun.sleep(3_000);
  stays.kill("SIGTERM");
  is("the end of one whose store took nothing for a while", await endOf(stays, "one that stays", 60), 0);
  is("what it was told is kept", await one.said(1), "200 ok");
  const seconds = Number(stays.resourceUsage()?.cpuTime.total ?? 0) / 1e6;
  is(`it did not try all the time: less than 2.5 s of a processor, not ${seconds.toFixed(1)}`, seconds < 2.5, true);
  for (const [doing, { stderr }] of Object.entries({ "one that is killed": maker, "one that stays": stays })) {
    one.wrote.push({ doing, on: "stderr", text: await new Response(stderr).text() });
  }
  close();
}

/** It fails while it holds all of a secret call: it can write its store no more, or cannot read what is there. */
async function failures({ app, is }: Judge): Promise<void> {
  const one = app();
  const { port, close } = await stranger((socket) => {
    chmodSync(one.dir, 0o500);
    socket.end(OK);
  });
  const post = ["post", at(port), ...SECRETS, "--inside"];
  const full = await one.run(post);
  // Root writes everywhere.
  if (process.getuid?.() !== 0) is("a store that takes no reply", [full.code, full.err], [3, "error: store .hooks.json: unwritable\n"]);
  chmodSync(one.dir, 0o700);

  const store = join(one.dir, ".hooks.json");
  const text = readFileSync(store, "utf8");
  is("the store has the call", text.includes(MARKS.bearer), true);
  const broken = {
    "that ends early": text.slice(0, text.indexOf(MARKS.key) + 4),
    "with a secret of another type": text.replace(`"${MARKS.bearer}"`, `["${MARKS.bearer}"]`),
    "with a secret for a name": text.replace(`"${MARKS.bearer}"`, `{"${MARKS.bearer}":1}`),
    "with a secret for an address": text.replace(at(port), MARKS.path),
  };
  for (const [name, bytes] of Object.entries(broken)) {
    writeFileSync(store, bytes);
    is(`a store ${name}`, (await one.run(["list"])).code, 3);
  }
  close();

  const logs = app();
  const { code } = await logs.run(["get", `http://127.0.0.1:1${HIDDEN}`, "--inside"], { HOOKS_LOG: join(logs.dir, "log") });
  is("an app with a task writes no log of its calls", [code, existsSync(join(logs.dir, "log"))], [0, false]);
}

/** Counts what is asked by `ask`, and says which answers are not right. */
export async function answers(ask: (is: Judge["is"]) => Promise<void>): Promise<{ all: number; wrong: string[] }> {
  let all = 0;
  const wrong: string[] = [];
  const short = (value: unknown) => String(JSON.stringify(value)).slice(0, 300);
  await ask((name, got, want) => {
    all++;
    if (!Bun.deepEquals(got, want)) wrong.push(`${name}: ${short(got)}\n    want ${short(want)}`);
  });
  return { all, wrong };
}

/** Gives how many of its answers are right, and says which are not. */
export const judge = (program: string, work: string, certificates: Certificates) =>
  answers((is) => played(program, work, certificates, is));

async function played(program: string, work: string, certificates: Certificates, is: Judge["is"]): Promise<void> {
  const apps: App[] = [];
  const app = () => {
    const one = new App(program, work);
    apps.push(one);
    return one;
  };
  const by: Judge = { app, certificates, is };
  await Promise.all(
    [replies, room, requests, addresses, refusals, identities, proxies, times, races, kills, stays, failures, table].map((play) =>
      play(by),
    ),
  );
  for (const { dir, wrote } of apps) for (const leak of leaks(dir, wrote, CALLER)) is(`a secret is written down: ${leak}`, true, false);
  const open = apps.flatMap(({ dir }) => openToOthers(dir));
  is("every file is its owner's alone", [...new Set(open)], []);
}
