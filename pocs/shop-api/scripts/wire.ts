// What an attacker sends: requests that could be read in two ways, that never end, that are too large, and values that
// want to be a header or a path. Each is sent as bytes to the running server.
// Usage: bun scripts/wire.ts [backend]...

import { asked } from "../../../scripts/lib/asked.ts";
import { chosen, programOf, type Server, Shop } from "./lib/shop.ts";

/** What came back on one connection, and whether the server ended it. */
interface Heard {
  readonly text: string;
  readonly ended: boolean;
  readonly ms: number;
  /** How long it still was there behind the last that it said. */
  readonly silent: number;
}

type Piece = string | Uint8Array;

/** So long nothing more has to come after the last answer that was waited for, in ms. */
const SILENCE = 400;
/** A server that ends a connection for what it was sent does it now, and not when nobody has said anything for a while. */
const AT_ONCE = 5_000;
/** So long an answer may take on a machine that has other things to do. */
const PATIENCE = 20_000;

/** Sends the pieces, `pause` ms apart, and hears until so many answers came and nothing more, or the connection ended. */
async function say(server: Server, pieces: Iterable<Piece>, answers: number, pause = 0, longest = PATIENCE): Promise<Heard> {
  const began = performance.now();
  let text = "";
  let last = began;
  const over = Promise.withResolvers<void>();
  let ended = false;
  const waiting: Uint8Array[] = [];
  const socket = await Bun.connect({
    hostname: "127.0.0.1",
    port: server.port,
    socket: {
      data: (_, bytes) => {
        text += bytes.toString("latin1");
        last = performance.now();
      },
      drain: () => flush(),
      close: () => {
        ended = true;
        over.resolve();
      },
      error: () => over.resolve(),
    },
  });
  function flush(): void {
    for (let next = waiting[0]; next !== undefined && !ended; next = waiting[0]) {
      const n = Math.max(0, socket.write(next));
      if (n < next.length) {
        waiting[0] = next.subarray(n);
        return;
      }
      waiting.shift();
    }
  }
  for (const piece of pieces) {
    if (ended) break;
    waiting.push(typeof piece === "string" ? Buffer.from(piece, "latin1") : piece);
    flush();
    if (pause > 0) await Promise.race([Bun.sleep(pause), over.promise]);
  }
  last = performance.now();
  const patience = () => (statuses(text).length < answers ? longest : SILENCE);
  while (!ended && performance.now() - last < patience()) await Promise.race([Bun.sleep(20), over.promise]);
  const now = performance.now();
  // As it is before this side ends it, which calls `close` too.
  const heard = { text, ended, ms: now - began, silent: now - last };
  if (!ended) socket.end();
  return heard;
}

const statuses = (text: string) => [...text.matchAll(/HTTP\/1\.1 ([0-9]{3})/g)].map((m) => Number(m[1]));

/** A request that is no request: one refusal, nothing of what stands behind it is answered, and the connection ends. */
async function refused(server: Server, pieces: Iterable<Piece>, ...as: readonly number[]): Promise<string | undefined> {
  const { text, ended, silent } = await say(server, pieces, Number.POSITIVE_INFINITY);
  const all = statuses(text);
  if (all.length !== 1 || !as.includes(all[0] ?? 0))
    return `answered with ${all.join(", ") || "nothing"}, not once with ${as.join(" or ")}`;
  if (!ended) return "the connection goes on";
  return silent < AT_ONCE ? undefined : `the connection went on for ${Math.round(silent / 1000)} s`;
}

/** Whoever asked once and then keeps the connection has it for as long as anybody. */
async function sentAway(server: Server, then: string): Promise<string | undefined> {
  const heard = await say(server, [HIDDEN, then], Number.POSITIVE_INFINITY);
  return is(heard, 200) ?? (heard.ended ? undefined : "the connection goes on");
}

function is(heard: Heard, ...all: readonly number[]): string | undefined {
  const got = statuses(heard.text);
  return got.join() === all.join() ? undefined : `answered with ${got.join(", ") || "nothing"}, not ${all.join(", ")}`;
}

async function answered(server: Server, pieces: readonly Piece[], ...all: readonly number[]): Promise<string | undefined> {
  return is(await say(server, pieces, all.length), ...all);
}

type Case = readonly [name: string, run: (server: Server, key: string) => Promise<string | undefined>];

const HIDDEN = "GET /goods HTTP/1.1\r\nHost: a\r\n\r\n";

const post = (headers: string, body = "") =>
  `POST /orders HTTP/1.1\r\nHost: a\r\nContent-Type: application/json\r\n${headers}\r\n\r\n${body}`;

/** Requests that somebody between a client and the server could read another way than it does. */
const twoWays: readonly (readonly [string, string])[] = [
  ["a length and chunks", post("Content-Length: 5\r\nTransfer-Encoding: chunked", `0\r\n\r\n${HIDDEN}`)],
  ["chunks and a length", post("Transfer-Encoding: chunked\r\nContent-Length: 5", `0\r\n\r\n${HIDDEN}`)],
  ["two lengths", post("Content-Length: 0\r\nContent-Length: 32", HIDDEN)],
  ["one length twice", post("Content-Length: 2\r\nContent-Length: 2", "{}")],
  ["a length in a list", post("Content-Length: 0, 32", HIDDEN)],
  ["a length with a sign", post("Content-Length: +2", "{}")],
  ["a length that is none", post("Content-Length: 0x2", "{}")],
  ["another coding", post("Transfer-Encoding: gzip, chunked", `0\r\n\r\n${HIDDEN}`)],
  ["a coding with a name for it", post("Transfer-Encoding: xchunked", `0\r\n\r\n${HIDDEN}`)],
  ["a space before the colon", post("Transfer-Encoding : chunked", `0\r\n\r\n${HIDDEN}`)],
  ["a header that goes on in the next line", post("X: a\r\n Transfer-Encoding: chunked", `0\r\n\r\n${HIDDEN}`)],
  ["a chunk longer than it says", post("Transfer-Encoding: chunked", `2\r\n{}xx\r\n0\r\n\r\n${HIDDEN}`)],
  ["a size of a chunk that is none", post("Transfer-Encoding: chunked", `z\r\n{}\r\n0\r\n\r\n${HIDDEN}`)],
  ["no host", `GET /goods HTTP/1.1\r\n\r\n${HIDDEN}`],
  ["two hosts", `GET /goods HTTP/1.1\r\nHost: a\r\nHost: b\r\n\r\n${HIDDEN}`],
  ["a zero in a header", `GET /goods HTTP/1.1\r\nHost: a\r\nX: a\0b\r\n\r\n${HIDDEN}`],
  ["a return in a header", `GET /goods HTTP/1.1\r\nHost: a\r\nX: a\rb\r\n\r\n${HIDDEN}`],
  ["lines without a return", `GET /goods HTTP/1.1\nHost: a\n\n${HIDDEN}`],
  ["a space in the path", `GET /goods x HTTP/1.1\r\nHost: a\r\n\r\n${HIDDEN}`],
  ["another version", `GET /goods HTTP/3.0\r\nHost: a\r\n\r\n${HIDDEN}`],
  ["a method that is none", `BREW /goods HTTP/1.1\r\nHost: a\r\n\r\n${HIDDEN}`],
];

const MIB = 1024 * 1024;

const cases: readonly Case[] = [
  ...twoWays.map(([name, bytes]): Case => [name, (server) => refused(server, [bytes], 400, 501, 505)]),
  ["a path of 20,000 letters", (server) => refused(server, [`GET /${"a".repeat(20_000)} HTTP/1.1\r\nHost: a\r\n\r\n`], 431)],
  ["101 headers", (server) => refused(server, [`GET /goods HTTP/1.1\r\nHost: a\r\n${range(100, (i) => `X${i}: a\r\n`)}\r\n`], 431)],
  ["a length beyond 1 MiB", (server) => refused(server, [post(`Content-Length: ${MIB + 1}`)], 413)],
  [
    "chunks beyond 1 MiB",
    async (server) => {
      const chunk = `10000\r\n${" ".repeat(65_536)}\r\n`;
      return refused(server, [post("Transfer-Encoding: chunked"), ...Array<string>(17).fill(chunk)], 413);
    },
  ],
  [
    "a request that comes a letter at a time",
    async (server) => {
      const heard = await say(
        server,
        "GET /goods HTTP/1.1\r\nHost: a\r\nX: aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
        Number.POSITIVE_INFINITY,
        500,
      );
      return heard.ended && heard.ms < 25_000 ? undefined : `it was heard for ${Math.round(heard.ms / 1000)} s`;
    },
  ],
  [
    "a body that comes a letter at a time",
    async (server) => {
      const heard = await say(server, [post("Content-Length: 1000"), ..."a".repeat(60)], Number.POSITIVE_INFINITY, 500);
      return heard.ended && heard.ms < 25_000 ? undefined : `it was heard for ${Math.round(heard.ms / 1000)} s`;
    },
  ],
  ["a request, and nothing more", (server) => sentAway(server, "")],
  ["a request, and the beginning of one", (server) => sentAway(server, "GET /goods HTTP/1.1\r\nHost:")],
  ["two requests at once", (server) => answered(server, [`${HIDDEN}HEAD /goods HTTP/1.1\r\nHost: a\r\n\r\n${HIDDEN}`], 200, 200, 200)],
  [
    "a body in chunks, cut anywhere",
    async (server, key) => {
      const body = JSON.stringify({ lines: [{ sku: "tea", count: 1 }] });
      const chunks = [body.slice(0, 9), body.slice(9)].map((c) => `${c.length.toString(16)}\r\n${c}\r\n`).join("");
      const all = `${post(`Authorization: Bearer ${key}\r\nTransfer-Encoding: chunked`)}${chunks}0\r\n\r\n${HIDDEN}`;
      return is(await say(server, all.match(/[\s\S]{1,37}/g) ?? [], 2, 5), 200, 200);
    },
  ],
  ...path("up and back", "/orders/../goods", 200),
  ...path("up in other letters", "/orders/%2e%2E/goods", 200),
  ...path("up between slashes of the other kind", "/orders\\..\\goods", 200),
  ...path("up beyond the root", "/../../../../etc/passwd", 404),
  ...path("up behind a slash that is a letter", "/..%2f..%2f..%2fetc%2fpasswd", 404),
  ...path("a path that is no UTF-8", "/orders/%ff%fe", 400),
  ...path("a query that is no UTF-8", "/goods?under=%c3", 400),
  ...path("a path that ends in the middle of a letter", "/orders/%e", 400),
  ...path("a line in a path", "/orders/1%0d%0aSet-Cookie:%20a=b", 400),
  ...path("whoever asks says who they are", "/card?by=1", 400),
  ...body("no JSON", "{lines: []}", "the body is not JSON"),
  ...body("a key twice", '{"lines":[],"lines":[{"sku":"tea","count":1}]}', "an object of the body has a key twice"),
  ...body("a key twice, written in two ways", '{"lines":[],"l\\u0069nes":[]}', "an object of the body has a key twice"),
  ...body(
    "10,000 levels",
    `{"lines":${"[".repeat(10_000)}${"]".repeat(10_000)}}`,
    "the body has more than 64 arrays and objects one in another",
  ),
  ...body("no UTF-8", new Uint8Array([0x7b, 0x22, 0xff, 0x22, 0x3a, 0x31, 0x7d]), "the body is not UTF-8"),
  ...body("a list", "[]", "the body is not a JSON object"),
  ...body("who they are", '{"by":1,"lines":[]}', "no parameter of this request"),
  [
    "a value that wants to be a header",
    async (server, key) => {
      const note = "a\r\nSet-Cookie: a=b\r\n\r\nHTTP/1.1 200 OK";
      const sent = JSON.stringify({ lines: [{ sku: "tea", count: 1 }], note });
      const heard = await say(server, [post(`Authorization: Bearer ${key}\r\nContent-Length: ${sent.length}`, sent)], 1);
      const [head = "", said = ""] = heard.text.split("\r\n\r\n", 2);
      if (/set-cookie/i.test(head)) return "it is one";
      return (JSON.parse(said) as { note: string }).note === note ? undefined : "it is not what was sent";
    },
  ],
  [
    "a page of another site, by the cookie of its reader",
    async (server, key) => {
      const sent = JSON.stringify({ lines: [{ sku: "tea", count: 1 }] });
      const from = (origin: string) => post(`Cookie: x=1; shop=${key}\r\nOrigin: ${origin}\r\nContent-Length: ${sent.length}`, sent);
      return answered(server, [from("https://b.example"), from("null"), from("http://a")], 403, 403, 200);
    },
  ],
  ["a page of another site that has no key", (server) => answered(server, [post("Origin: https://b.example\r\nContent-Length: 0")], 403)],
  [
    "a cookie that stands twice",
    (server, key) => answered(server, [`GET /card HTTP/1.1\r\nHost: a\r\nCookie: shop=${key}; shop=${key}\r\n\r\n`], 401),
  ],
  ["a form", (server) => answered(server, ["POST /orders HTTP/1.1\r\nHost: a\r\nContent-Length: 3\r\n\r\na=b"], 415)],
];

/** By itself, for it takes the room of all others: whoever says nothing is sent away in time, and then there is room again. */
const silent: Case = [
  "1,030 connections that say nothing",
  async (server) => {
    const socket = { data: () => {}, error: () => {} };
    const open = Array.from({ length: 1030 }, () => Bun.connect({ hostname: "127.0.0.1", port: server.port, socket }));
    const all = await Promise.all(open);
    const end = performance.now() + 60_000;
    let status = 0;
    while (status !== 200 && performance.now() < end) {
      const asked = await server.ask("GET", "/goods").catch(() => undefined);
      status = asked?.status ?? 0;
      if (status !== 200) await Bun.sleep(500);
    }
    for (const socket of all) socket.end();
    return status === 200 ? undefined : "nobody else is let in for a minute";
  },
];

/** By itself, for it counts what the server holds: nothing of a connection that is over. */
const knocks: Case = [
  "4,000 connections that are closed at once, from four processes",
  async (server) => {
    const before = server.holds();
    const knock = () => Bun.spawn(["bun", `${import.meta.dir}/lib/knock.ts`, `${server.port}`, "1000"]).exited;
    const codes = await Promise.all([knock(), knock(), knock(), knock()]);
    if (codes.some((code) => code !== 0)) return "not every connection was taken";
    const end = performance.now() + PATIENCE;
    for (;;) {
      // Each connection may be the one at which it looks what is over.
      const { status } = await server.ask("GET", "/goods");
      if (status !== 200) return `the next is answered with ${status}`;
      const now = server.holds();
      if (!before || !now) return undefined;
      if (now.threads <= before.threads + 8 && now.pieces <= before.pieces + 500) return undefined;
      if (performance.now() > end)
        return `it holds ${now.threads} threads, ${now.pieces} pieces of memory; before ${before.threads}, ${before.pieces}`;
      await Bun.sleep(200);
    }
  },
];

/** By itself, for it asks what one body costs: a name is looked for among all others. */
const names: Case = [
  "a body of 100,000 names",
  async (server, key) => {
    const sent = `{${Array.from({ length: 100_000 }, (_, i) => `"${i.toString(36)}":0`).join(",")}}`;
    const before = server.costs();
    const heard = await say(server, [post(`Authorization: Bearer ${key}\r\nContent-Length: ${sent.length}`, sent)], 1);
    const seconds = (server.costs()?.seconds ?? 0) - (before?.seconds ?? 0);
    return is(heard, 400) ?? (seconds < 5 ? undefined : `it took ${seconds} s of a processor`);
  },
];

/** By itself, for it asks what all of them take together: the bytes of each, and the values of one. Bun gives back late what
    it no longer needs. */
const trees = (language: string): Case => [
  "24 bodies of 512 KiB at once, each a list of numbers",
  async (server, key) => {
    const sent = `{"lines":[${"0,".repeat(MIB / 4 - 10)}0]}`;
    const one = post(`Authorization: Bearer ${key}\r\nContent-Length: ${sent.length}`, sent);
    // The last is answered behind all others.
    const all = await Promise.all(Array.from({ length: 24 }, () => say(server, [one], 1, 0, 3 * PATIENCE)));
    const mib = Math.round(server.costs()?.mib ?? 0);
    const most = language === "bun" ? 640 : 220;
    return all.map((heard) => is(heard, 400)).find(Boolean) ?? (mib < most ? undefined : `it had ${mib} MiB`);
  },
];

function range(n: number, of: (i: number) => string): string {
  return Array.from({ length: n }, (_, i) => of(i)).join("");
}

function path(name: string, target: string, status: number): Case[] {
  const ask = (key: string) => `GET ${target} HTTP/1.1\r\nHost: a\r\nAuthorization: Bearer ${key}\r\n\r\n`;
  return [
    [
      name,
      async (server, key) => {
        const heard = await say(server, [ask(key)], 1);
        return /set-cookie/i.test(heard.text) ? "a header of the attacker" : is(heard, status);
      },
    ],
  ];
}

function body(name: string, sent: string | Uint8Array, why: string): Case[] {
  return [
    [
      `a body: ${name}`,
      async (server, key) => {
        const heard = await say(server, [post(`Authorization: Bearer ${key}\r\nContent-Length: ${sent.length}`), sent], 1);
        return is(heard, 400) ?? (heard.text.includes(JSON.stringify(why)) ? undefined : `it says ${heard.text.split("\r\n\r\n")[1]}`);
      },
    ],
  ];
}

/** One after the other, behind all of `cases`. */
const alone = (language: string): readonly Case[] => [knocks, names, trees(language), silent];

let attacks = 0;
async function judge(language: string): Promise<number> {
  using shop = new Shop(programOf(language));
  const { key } = shop.invite("100EUR");
  shop.run("supply", "tea", "Tea", "3.50EUR", "50");
  const server = await shop.serve();
  let wrong = 0;
  const attack = async ([name, run]: Case): Promise<void> => {
    const why = await run(server, key).catch((e: unknown) => String(e));
    if (why === undefined) return;
    wrong += 1;
    console.error(`${language}: ${name}: ${why}`);
  };
  await Promise.all(cases.map(attack));
  const last = alone(language);
  for (const one of last) await attack(one);
  if (server.log.includes(key)) throw new Error(`${language}: the log has the key of a customer`);
  await server.end();
  const all = cases.length + last.length;
  attacks += all;
  console.log(`${language}: ${all - wrong} of ${all} attacks end as they should`);
  return wrong;
}

let wrong = 0;
for (const language of chosen()) wrong += await judge(language);
asked(attacks, "attacks");
process.exit(wrong === 0 ? 0 : 1);
