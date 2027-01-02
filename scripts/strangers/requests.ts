// Which requests may leave, as one table that is asked five times: of the interpreter, of the printed apps, and of the same
// apps whose library lets every request through. `permit` of libs/http/contract.slg answers the first two, the runtimes
// alone the last. So neither can come to let through what the other does not.
import { cpSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { capture } from "../corpus/process.ts";
import type { Program } from "../corpus/programs.ts";
import { ROOT } from "../lib/files.ts";
import type { Judge } from "./judge.ts";
import { OK } from "./replies.ts";
import { callersOf, stranger } from "./stranger.ts";

type Request = {
  readonly scheme?: string;
  /** What stands before the host: `me:pw@`. */
  readonly user?: string;
  /** Who is asked in place of the machine here. An app comes to them through a proxy, which looks up no name of this table. */
  readonly host?: string;
  /** What stands behind the port. */
  readonly path?: string;
  readonly method?: "Get" | "Post" | "Put" | "Patch" | "Delete";
  readonly body?: string;
  /** Headers of the program, `x-a=1`. */
  readonly head?: readonly string[];
  readonly bearer?: string;
  readonly key?: string;
  readonly keyName?: string;
  /** Whether a machine that not everybody reaches may be asked: the one that listens here is one. */
  readonly inside?: false;
};

const named = (names: readonly string[]): Record<string, string> => Object.fromEntries(names.map((name) => [name, name]));

const each = <A, B>(of: Readonly<Record<string, A>>, called: string, to: (a: A) => B): Record<string, B> =>
  Object.fromEntries(Object.entries(of).map(([name, a]) => [`${called} ${name}`, to(a)]));

/** A name of 253 signs, the most that one may have. */
const LONG = `${"a".repeat(62)}.${`${"a".repeat(60)}.`.repeat(3)}example`;
/** The last part of a name that nobody can register: IANA, ICANN, networks and their resolvers keep it. */
const KEPT = "alt arpa invalid local localhost onion test internal corp home mail intranet lan private localdomain svc consul".split(" ");

const LEAVES: Readonly<Record<string, Request>> = {
  "nothing more": {},
  "a header": { head: ["x-a=1"] },
  "two headers": { head: ["x-a=1", "x-b=2"] },
  "a value with a space and a tab in it": { head: ["x-a=1 2\t3"] },
  "a value that is empty": { head: ["x-a="] },
  "a value of every sign": { head: [`x-a=!"#$%&'()*+,-./:;<=>?@[\\]^_\`{|}~`] },
  "a name of every sign": { head: ["!#$%&'*+-.^_`|~09azAZ=1"] },
  "headers that the runtime would say": { head: ["user-agent=me", "content-type=a/b", "Idempotency-Key=k-1"] },
  "a body to delete": { method: "Delete" },
  "a body to put": { method: "Put" },
  "a body to patch": { method: "Patch" },
  "an address with an @ behind its host": { path: "/@x" },
  "a question without a body": { method: "Get", body: "" },
  "a bearer and a key": { bearer: "t 0", key: "k0" },
  "a cookie as a key": { key: "k0", keyName: "Cookie" },
  ...each(
    named(["a.example", "a-1.b.example", `${"a".repeat(63)}.example`, LONG, "8.8.8.8", "[2606:4700::1111]"]),
    "a request to",
    (host) => ({ host, inside: false }),
  ),
};

/** Not everybody reaches these, as they are written: the first of each kind, and every name that is kept. */
const INSIDE: Readonly<Record<string, Request>> = each(
  named([
    ...["127.0.0.1", "0.0.0.0", "10.0.0.7", "169.254.169.254", "255.255.255.255"],
    ...["[::1]", "[::]", "[::ffff:7f00:1]", "[64:ff9b::7f00:1]", "[2002:7f00:1::]", "[2001:db8::1]", "[fd00::1]", "[fe80::1]"],
    ...[
      "db",
      "a_b.example",
      "-a.example",
      "a-.example",
      "a..example",
      "a.example.",
      "a.e",
      `${"a".repeat(64)}.example`,
      `a${LONG}`,
      "localhost",
      "localhost.",
      // Of digits and dots, and no address: the parts of one that is have been made four by the `Url`.
      "9..",
      "8.8.8.8..",
    ],
    ...KEPT.map((name) => `x.${name}`),
  ]),
  "a request to",
  (host) => ({ host, inside: false }),
);

/** Those of the runtime's own headers, or that say where the request ends, and those that carry a secret. */
const NAMES = [
  "Host",
  "connection",
  "Content-Length",
  "transfer-encoding",
  "accept-encoding",
  "expect",
  "te",
  "trailer",
  "upgrade",
  "proxy-authorization",
  "Webhook-Id",
  "webhook-timestamp",
  "webhook-signature",
];

/** What each value must not have at an end or anywhere: a line would be a header of its own, or the end of the head. */
const VALUES: Readonly<Record<string, string>> = {
  "a line in it": "1\r\nx-injected: yes",
  "the end of the head in it": "1\r\n\r\nGET / HTTP/1.1",
  "a line feed": "1\n2",
  "a carriage return": "1\r2",
  "a line feed at its end": "1\n",
  "a space at its end": "1 ",
  "a space before it": " 1",
  "a tab at its end": "1\t",
  "a tab before it": "\t1",
  "the first sign that nobody prints": "1\x012",
  "an escape": "1\x1b2",
  "the last sign that nobody prints": "1\x1f2",
  "a letter that is no ASCII": "ü",
  "the sign for delete": "1\x7f2",
};

const STAYS: Readonly<Record<string, Request>> = {
  ...each(VALUES, "a header with", (value) => ({ head: [`x-a=${value}`] })),
  ...each(named(NAMES), "a header", (name) => ({ head: [`${name}=1`] })),
  ...each(named(NAMES), "a key", (name) => ({ key: "k0", keyName: name })),
  ...each(named(["Authorization", "authorization", "Cookie", "cookie"]), "a header", (name) => ({ head: [`${name}=1`] })),
  "a name that is empty": { head: ["=1"] },
  "a name with a space": { head: ["x a=1"] },
  "a name with a colon": { head: ["x-a:=1"] },
  "a name with a line in it": { head: ["x-a: 1\r\nx-injected=1"] },
  "a name with a line feed at its end": { head: ["x-a\n=1"] },
  "a name that is no ASCII": { head: ["x-ü=1"] },
  // In small letters it is a `k`.
  "a name with the sign of the kelvin": { head: ["\u212Aey=1"] },
  "a name of a key with a line in it": { key: "k0", keyName: "x-a: 1\r\nx-injected" },
  "a name twice, in other letters": { head: ["x-a=1", "X-A=2"] },
  "a name twice, as a header and a key": { head: ["x-api-key=1"], key: "k0" },
  "a question with a body": { method: "Get" },
  "a bearer in the open": { bearer: "t0", host: "a.example", inside: false },
  "a key in the open": { key: "k0", host: "a.example", inside: false },
  "a name and a password in the address": { user: "me:pw@" },
  "a name in the address": { user: "me@" },
  "another scheme": { scheme: "ftp" },
};

/** A program cannot look into a token, so only the runtimes ask this. */
const TOKENS: Readonly<Record<string, Request>> = {
  ...each(VALUES, "a bearer with", (bearer) => ({ bearer })),
  ...each(VALUES, "a key with", (key) => ({ key })),
  "a bearer that is empty": { bearer: "" },
  "a key that is empty": { key: "" },
  "a key with a tab in it": { key: "1\t2" },
};

const url = ({ scheme = "http", user = "", host = "127.0.0.1", path = "/" }: Request, port: number): string =>
  `${scheme}://${user}${host}:${port}${path}`;

/** The command that sends it. */
function command(r: Request, port: number): string[] {
  const flags: (readonly [string, string | undefined])[] = [
    ["--method", r.method?.toLowerCase()],
    ["--bearer", r.bearer],
    ["--key", r.key],
    ["--key_name", r.keyName],
    ...(r.head ?? []).map((line) => ["--head", line] as const),
  ];
  const given = flags.flatMap(([flag, value]) => (value === undefined ? [] : [flag, value]));
  return ["post", url(r, port), r.body ?? "hi", ...given, ...(r.inside === false ? [] : ["--inside"])];
}

/** What a printed app does with each: a request that may not leave is said to be one, and nobody connects. */
export async function table({ app, is }: Pick<Judge, "app" | "is">): Promise<void> {
  const ask = async (name: string, request: Request, comes: string, isProxy: boolean) => {
    const it = await stranger((socket) => socket.end(OK));
    is(`may ${name} leave`, await app().call(command(request, it.port), isProxy ? { http_proxy: `127.0.0.1:${it.port}` } : {}), comes);
    // Whoever does not connect sends no byte.
    is(`may ${name} leave: how many connected`, await callersOf(it), comes === "200 ok" ? 1 : 0);
    it.close();
  };
  const each = async (of: Readonly<Record<string, Request>>, comes: string) => {
    await Promise.all(Object.entries(of).map(([name, request]) => ask(name, request, comes, request.host !== undefined)));
  };
  await each(LEAVES, "200 ok");
  await each({ ...STAYS, ...TOKENS }, "request");
  await each(INSIDE, "inside");
  // Without a proxy the app would look the name up itself: then the word is that there is no such address.
  await Promise.all(Object.entries(INSIDE).map(([name, request]) => ask(`${name}, straight,`, request, "inside", false)));
}

/** A text as spec-lang writes it. */
const literal = (text: string): string =>
  `"${text.replace(/["\\{]/g, "\\$&").replace(/[^ -~]/g, (c) => `\\u{${c.codePointAt(0)?.toString(16)}}`)}"`;

/** The same call as a statement of a test. */
function statement(r: Request): string {
  const args = [
    `url"${url(r, 8080)}"`,
    `body: ${literal(r.body ?? "hi")}`,
    ...(r.method === undefined ? [] : [`method: http.${r.method}`]),
    ...(r.head === undefined ? [] : [`head: Set(${r.head.map(literal).join(", ")})`]),
    ...(r.bearer === undefined ? [] : [`bearer: Some(Token(${literal(r.bearer)}))`]),
    ...(r.key === undefined ? [] : [`key: Some(Token(${literal(r.key)}))`]),
    ...(r.keyName === undefined ? [] : [`key_name: ${literal(r.keyName)}`]),
    `inside: ${r.inside !== false}`,
  ];
  return `post(${args.join(", ")});`;
}

/** What `permit` says in the interpreter of those that the program itself can judge: the `app`, and the library beside it. */
export async function interpreted(spec: string, app = "src/corpus/app-hooks"): Promise<{ all: number; wrong: string[] }> {
  const cases = [
    ...Object.entries(LEAVES).map(([name, r]) => [name, r, true] as const),
    ...Object.entries({ ...STAYS, ...INSIDE }).map(([name, r]) => [name, r, false] as const),
  ];
  const statements = [...cases.map(([, r]) => statement(r)), "tasks.drain();", "asked.values.map(it.said.is(Some(Answered(_, _))));"];
  const ran = await capture([spec, "run", app, statements.join("\n"), "--in", "hooks", "--json"]);
  if (!ran.out.startsWith("{")) return { all: cases.length, wrong: [`the interpreter does not run them: ${ran.err.slice(0, 1_000)}`] };
  const did = (JSON.parse(ran.out) as { result?: { did?: { answer?: string }[] } }).result?.did ?? [];
  const left = JSON.parse(did.at(-1)?.answer ?? "[]") as boolean[];
  if (left.length !== cases.length)
    return { all: cases.length, wrong: [`${left.length} answers for ${cases.length} requests: ${ran.out.slice(0, 600)}`] };
  return {
    all: cases.length,
    wrong: cases.flatMap(([name, , leaves], i) => (left[i] === leaves ? [] : [`may ${name} leave: ${left[i]}`])),
  };
}

/**
 * The app once more, with a library whose `permit` lets everything through: what holds then holds by the runtime. In a new folder
 * of `work`, which is the caller's to take away: somebody who asks another language beside this one prints from a folder of their own.
 */
export function withoutPermit(p: Program, work: string): Program {
  const place = mkdtempSync(join(work, "without-permit-"));
  mkdirSync(join(place, "libs"));
  cpSync(join(ROOT, p.path), join(place, "app-hooks"), { recursive: true });
  cpSync(join(ROOT, "libs/http"), join(place, "libs/http"), { recursive: true });
  const file = join(place, "libs/http/contract.slg");
  const contract = readFileSync(file, "utf8");
  const open = contract.replace(/^(fn permit\(c: Call\) -> Permitted = )\{\n[\s\S]*?\n\}\n/m, "$1Permitted(c);\n");
  if (open === contract) throw new Error("libs/http/contract.slg: `permit` is not found, so nobody asks the runtimes alone");
  writeFileSync(file, open);
  return { ...p, path: join(place, "app-hooks") };
}
