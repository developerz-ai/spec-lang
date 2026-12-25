// What a server owes whoever knocks: the app of src/corpus/app-seats, in which nothing waits. libs/http/README.md says it.
import { mkdirSync, mkdtempSync, readFileSync, rmdirSync } from "node:fs";
import { join } from "node:path";
import { leaks, MARKS } from "./secrets.ts";

type Is = (name: string, got: unknown, want: unknown) => void;

/** What a sanitizer of C++ says when it finds something. */
const CAUGHT = /runtime error: |ERROR: \w+Sanitizer: /;

/** What is sent for a parameter of the type `Plain | Big(n: Int)`, and whether it is one. */
const KINDS: readonly (readonly [json: string, isOne: boolean])[] = [
  ['"Plain"', true],
  ['{"Big":{"n":2}}', true],
  ['{"Plain":1}', false],
  ['{"Plain":null}', false],
  ['{"Plain":[]}', false],
  ['{"Plain":{}}', false],
  ['"Big"', false],
  ['{"Big":1}', false],
  ['{"Big":null}', false],
  ['{"Big":[]}', false],
  ['{"Big":{"n":2},"Plain":1}', false],
  ["{}", false],
  ["[]", false],
  ["1", false],
  ["true", false],
];

/** A secret in every place of a request, and what is answered. */
const JSON_TYPE = { "Content-Type": "application/json" };
const { bearer, body, cookie, header, path, query } = MARKS;
const SECRETS: readonly (readonly [name: string, path: string, asked: RequestInit, status: number])[] = [
  ["a bearer that nobody has", "/seats", { headers: { Authorization: `Bearer ${bearer}` } }, 401],
  ["a cookie that nobody has", "/seats", { headers: { Cookie: `key=${cookie}` } }, 401],
  ["a header that nobody has", "/seats", { headers: { "X-Key": header } }, 401],
  ["a path and a query", `/say/${path}?tags=${query}`, {}, 200],
  ["a query that is no number", `/say/${path}?n=${query}`, {}, 400],
  ["a query that nobody asked for", `/say/${path}?${query}=1`, {}, 400],
  ["a path that is not there", `/${path}?${query}`, {}, 404],
  ["a path that is no UTF-8", `/say/${path}%ff`, {}, 400],
  ["a body", "/echo", { method: "POST", headers: JSON_TYPE, body: `{"t":"${body}"}` }, 200],
  ["a body of another type", "/echo", { method: "POST", headers: JSON_TYPE, body: `{"n":"${body}"}` }, 400],
  ["a body with a name that nobody asked for", "/echo", { method: "POST", headers: JSON_TYPE, body: `{"${body}":1}` }, 400],
  ["a body that ends early", "/echo", { method: "POST", headers: JSON_TYPE, body: `{"t":"${body}` }, 400],
  ["a body that is no JSON", "/echo", { method: "POST", headers: { "Content-Type": body }, body }, 415],
  ["a page of another site", "/echo", { method: "POST", headers: { ...JSON_TYPE, Origin: `https://${header}` }, body }, 403],
];

/** The server of a program, with a store of its own. */
class Server {
  private readonly dir: string;
  private readonly child;
  private readonly out: Promise<string>;
  private log = "";
  private at = "";

  constructor(program: string, work: string) {
    this.dir = mkdtempSync(join(work, "door-"));
    const args = [program, "serve", "--port", "0"];
    this.child = Bun.spawn(args, { cwd: this.dir, env: { PATH: process.env.PATH }, stdout: "pipe", stderr: "pipe" });
    this.out = new Response(this.child.stdout).text();
  }

  /** Until it says where it listens; what it says after that is its log. */
  async opens(): Promise<this> {
    const listens = Promise.withResolvers<void>();
    void (async () => {
      const text = new TextDecoder();
      for await (const bytes of this.child.stderr) {
        this.log += text.decode(bytes, { stream: true });
        this.at = /^listening on (http:\/\/\S+)\n/.exec(this.log)?.[1] ?? "";
        if (this.at !== "") listens.resolve();
      }
      listens.reject(new Error(`no server: ${this.log}`));
    })();
    await listens.promise;
    return this;
  }

  post(path: string, json: string): Promise<string> {
    return this.ask(path, { method: "POST", headers: { "Content-Type": "application/json" }, body: json });
  }

  /** `<status> <body>`, or why there is no answer. */
  async ask(path: string, asked: RequestInit): Promise<string> {
    try {
      const reply = await fetch(this.at + path, { ...asked, signal: AbortSignal.timeout(30_000) });
      return `${reply.status} ${await reply.text()}`;
    } catch (e) {
      return `${(e as Error).name}: ${this.log.slice(-300)}`;
    }
  }

  /** Whether its next write finds something in its way that it cannot take away: a folder by the name of its temporary file. */
  hinder(does: boolean): void {
    const inTheWay = join(this.dir, `.seats.json.${this.child.pid}.tmp`);
    if (does) mkdirSync(inTheWay);
    else rmdirSync(inTheWay);
  }

  store(): string {
    return readFileSync(join(this.dir, ".seats.json"), "utf8");
  }

  /** Where a secret of a request is written down. No program of this app keeps one. */
  async leaks(): Promise<string[]> {
    const doing = "the server";
    return leaks(
      this.dir,
      [
        { doing, on: "stderr", text: this.log },
        { doing, on: "stdout", text: await this.out },
      ],
      [],
    );
  }

  /** Asks it to end: its exit code, and what it wrote on standard output. */
  async ends(): Promise<{ code: number; out: string }> {
    this.child.kill("SIGTERM");
    const code = await this.child.exited;
    if (CAUGHT.test(this.log)) throw new Error(this.log);
    return { code, out: await this.out };
  }
}

export async function doors(program: string, work: string): Promise<{ all: number; wrong: string[] }> {
  const wrong: string[] = [];
  let all = 0;
  const is: Is = (name, got, want) => {
    all++;
    if (got !== want) wrong.push(`${name}: ${JSON.stringify(got)}, not ${JSON.stringify(want)}`);
  };
  const server = await new Server(program, work).opens();
  const nothing = { n: null, t: null, b: null, xs: null, set: null, map: null, row: null, kind: null, at: null, small: null };
  for (const [json, isOne] of KINDS) {
    const said = JSON.stringify({ ...nothing, kind: JSON.parse(json) });
    const why = '400 {"error":"BadRequest","parameter":"kind","why":"expected Kind"}';
    is(`the kind ${json}`, await server.post("/echo", `{"kind":${json}}`), isOne ? `200 ${said}` : why);
  }
  is("a text", await server.post("/texts", '{"t":"a"}'), "200 1");
  is("a line that changes nothing in the store", await server.post("/hear", '{"t":"b"}'), "204 ");
  is("its store", server.store(), '{"version":1,"seats":[],"texts":["a"],"keys":[["k1",1],["k2",2]]}\n');
  for (const [name, path, asked, status] of SECRETS) is(`${name}: its status`, Number.parseInt(await server.ask(path, asked), 10), status);
  server.hinder(true);
  is("a text that nobody can write down", await server.post("/texts", `{"t":"${MARKS.body}"}`), '503 {"error":"Contended"}');
  server.hinder(false);
  is("the next", await server.post("/texts", '{"t":"d"}'), "200 2");
  const { code, out } = await server.ends();
  is("its end", code, 0);
  is("its lines", out, "1: a\nheard b\n2: d\n");
  for (const leak of await server.leaks()) is(`a secret is written down: ${leak}`, true, false);
  return { all, wrong };
}
