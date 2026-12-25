// Four readers of HTTP and of JSON, written by hand in four languages: the same bytes to each, made from a seed, and what
// they answer has to be the same. The app is src/corpus/app-seats, whose `echo` says what it was sent.
import { Rng } from "../hunt/rng.ts";
import { Server } from "./server.ts";

const NUMBERS = "0 1 -1 -0 99 100 1e2 1.0 01 1E+2 0.5 255 256 9007199254740991 9007199254740993 -9007199254740991".split(" ");
const TIMES = ["0", "-1", "01", "+1", "170141183460469231731687303715884105727", "170141183460469231731687303715884105728"];
const TEXTS = ["a", "", "é", "e\u0301", "\u0000", "\u{1f600}", "\\n", "\\u0000", "\\ud83d\\ude00", "\\ud83d", '\\"', "\x7f", "\u2028"];
const WORDS = ["Plain", "Big", "n", "some", "__proto__", "constructor", " ", "\ufeff", ...TIMES];
/** What a body is spoilt with. */
const SPOILS = '{}[],:"\\0-+eE. \0\x1f\x7f\x80\xc3\xff\n\t';

const PIECES = [
  ..."%2e . .. / %2f \\ %5c a say x ? & = n tags %00 %c3%a9 %ff % + %2B 1 -1 0 ; %3F %26 # ~ ! * %25 %252e : @ | ^ { } ' [ ]".split(" "),
  '"',
];
const PATHS = ["/say/", "/say/x?", "/say/x?n=1&", "/", "/say/x?n=", "/say/x?tags="];

const GET = "GET /say/a HTTP/1.1\r\nHost: a\r\n\r\n";
const POST = "POST /echo HTTP/1.1\r\nHost: a\r\nContent-Type: application/json\r\n";
const HEADS = [GET, `${POST}Content-Length: 2\r\n\r\n{}`, `${POST}Transfer-Encoding: chunked\r\n\r\n2\r\n{}\r\n0\r\n\r\n`];
const PARTS = [
  ..."GET POST /say/a /echo HTTP/1.1 HTTP/1.0 : Host {} , ; x".split(" "),
  ..." \r\n|\n|\r|\r\n\r\n|0\r\n\r\n|2\r\n{}\r\n0\r\n\r\n|\t|\0|\x0b|\xa0".split("|"),
  ..."Host: a|Content-Length: 2|Content-Length: 02|Transfer-Encoding: chunked|Connection: close|Connection: keep-alive"
    .split("|")
    .map((line) => `${line}\r\n`),
  ..."Expect: 100-continue|Origin: a|Content-Type: application/json".split("|").map((line) => `${line}\r\n`),
];

/** Requests from a seed. */
class Requests {
  constructor(private readonly rng: Rng) {}

  private text(): string {
    const { rng } = this;
    return `"${rng.one(rng.chance(0.4) ? WORDS : TEXTS)}${rng.chance(0.2) ? rng.one(TEXTS) : ""}"`;
  }

  private list(of: () => string): string {
    return `[${this.rng.many(0, 3, of).join(",")}]`;
  }

  /** Any JSON, or nearly. */
  private anything(depth = 0): string {
    const { rng } = this;
    const deeper = () => this.anything(depth + 1);
    const flat = [
      [30, () => rng.one(NUMBERS)],
      [25, () => this.text()],
      [10, () => rng.one(["true", "false", "null", "Plain", "nul", "NaN"])],
    ] as const;
    const deep = [
      [17, () => this.list(deeper)],
      [18, () => `{${rng.many(0, 3, () => `${this.text()}:${deeper()}`).join(",")}}`],
    ] as const;
    return rng.weighted<() => string>(depth > 3 ? flat : [...flat, ...deep])();
  }

  /** Mostly a value of the parameter's type. */
  private readonly fields: Readonly<Record<string, () => string>> = {
    n: () => this.number(),
    t: () => this.text(),
    b: () => this.rng.one(["true", "false", "null"]),
    xs: () => this.list(() => this.number()),
    set: () => this.list(() => this.number()),
    map: () => this.list(() => `[${this.text()},${this.number()}]`),
    row: () => `{${[`"n":${this.number()}`, `"t":${this.text()}`, `"o":${this.text()}`].slice(this.rng.int(0, 1)).join(",")}}`,
    kind: () => this.rng.one(['"Plain"', `{"Big":{"n":${this.number()}}}`, '{"Big":{}}', '"Big"', '{"Plain":{}}', '{"Plain":1}']),
    at: () => `"${this.rng.one(TIMES)}"`,
    small: () => this.number(),
    byte: () => this.number(),
    bytes: () => this.list(() => this.number()),
  };

  private number(): string {
    return this.rng.one(NUMBERS);
  }

  /** A body for `echo`, a third of them with a letter too many, too few or another. */
  body(): Uint8Array {
    const { rng } = this;
    const all = rng.many(1, 3, () => {
      const [name, value] = rng.one(Object.entries(this.fields));
      return `"${name}"${rng.one(["", " ", "\n"])}:${rng.chance(0.8) ? value() : this.anything()}`;
    });
    const body = [...Buffer.from(`{${all.join(",")}}`)];
    if (rng.chance(0.35)) {
      const spoil = rng.one([...SPOILS]).charCodeAt(0);
      body.splice(rng.int(0, body.length - 1), rng.int(0, 1), ...(rng.chance(0.7) ? [spoil] : []));
    }
    return Buffer.concat([Buffer.from(`${POST}Connection: close\r\nContent-Length: ${body.length}\r\n\r\n`), Buffer.from(body)]);
  }

  path(): Uint8Array {
    const path = this.rng.one(PATHS) + this.rng.many(1, 6, () => this.rng.one(PIECES)).join("");
    return Buffer.from(`GET ${path} HTTP/1.1\r\nHost: a\r\nConnection: close\r\n\r\n`, "latin1");
  }

  /** Two requests in one, with something put in, taken out or changed. */
  head(): Uint8Array {
    const { rng } = this;
    let text = rng.one(HEADS) + rng.one(HEADS);
    for (const _ of rng.many(1, 3, () => 0)) {
      const at = rng.int(0, text.length - 1);
      const [out, put] = rng.weighted<readonly [number, string]>([
        [25, [rng.int(1, 4), ""]],
        [50, [0, rng.one(PARTS)]],
        [25, [1, String.fromCharCode(rng.int(0, 255))]],
      ]);
      text = text.slice(0, at) + put + text.slice(at + out);
    }
    return Buffer.from(text, "latin1");
  }
}

/** How many of each kind, so that all of them take some twenty seconds. */
const KINDS = { body: 3000, path: 2000, head: 1000 } as const;
/** So many are asked at a time. A head often leaves its connection open, and then nothing is done for a second. */
const AT_ONCE = { body: 16, path: 16, head: 64 } as const;

/** Every request to every program, by the name of its language. Bun has a reader of its own for the head of a request
    (libs/http/README.md, Limits), so TypeScript is not asked of those. */
export async function readers(programs: ReadonlyMap<string, string>, work: string): Promise<{ all: number; wrong: string[] }> {
  const servers = new Map(
    await Promise.all([...programs].map(async ([name, program]) => [name, await new Server(program, work).opens()] as const)),
  );
  const wrong: string[] = [];
  let all = 0;
  for (const [i, kind] of (["body", "path", "head"] as const).entries()) {
    const requests = new Requests(new Rng(1, i));
    const asked = [...servers].filter(([name]) => kind !== "head" || name !== "ts");
    const queue = Array.from({ length: KINDS[kind] }, () => requests[kind]());
    const ask = async (): Promise<void> => {
      for (let bytes = queue.pop(); bytes !== undefined; bytes = queue.pop()) {
        const sent = bytes;
        const said = await Promise.all(asked.map(async ([name, server]) => [name, await server.hears(sent)] as const));
        all++;
        if (new Set(said.map(([, text]) => text)).size === 1) continue;
        const each = said.map(([name, text]) => `\n    ${name}: ${text.slice(0, 200)}`).join("");
        wrong.push(`${JSON.stringify(Buffer.from(sent).toString("latin1"))}${each}`);
      }
    };
    await Promise.all(Array.from({ length: AT_ONCE[kind] }, ask));
  }
  for (const [name, server] of servers) {
    if (!server.isThere) wrong.push(`${name}: the server has ended`);
    else if ((await server.ends()).code !== 0) wrong.push(`${name}: its end is not 0`);
  }
  // The shortest say the most.
  return { all, wrong: wrong.sort((a, b) => a.length - b.length) };
}
