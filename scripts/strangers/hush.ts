// What an app writes by itself has no value with a label in it: the app of src/corpus/app-hush is given one word wherever such a
// value can stand, and the word is looked for in all that it writes but its store. What it answers to whoever asks is no
// matter of this: a reply is the program's word (libs/http/README.md, "What an answer is").
import { mkdtempSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { UNMASKED } from "./secrets.ts";
import { Server } from "./server.ts";

type Is = (name: string, got: unknown, want: unknown) => void;

const WORD = "HIDEME7";
/** Whoever asks, whose id has a label here, and the key by which the server knows them. */
const [ID, KEY] = ["7777001", "KEYSECRET"];
const WIDE = "98765432109876543210";
const HIDDEN = [WORD, ID, KEY, WIDE, "KEYTOKEN"];
const STORE = ".hush.json";
const CAUGHT = /runtime error: |ERROR: \w+Sanitizer: /;

/** What a shell is told, by the arguments: `~` stands for whatever its language says of a stop behind the code. */
const COMMANDS: readonly (readonly [args: readonly string[], err: string, code: number])[] = [
  [["add", ID, WORD, "1234"], "", 0],
  [["add", ID, WORD, "1234"], "error: Theirs: somebody else has it\n", 1],
  [["add", ID, "b@x", WORD], "error: <pin>: not a Pin\n", 2],
  [["add", ID, "b@x", "1234", WORD], "error: argument 5: unexpected\n", 2],
  [["add", ID, "b@x", `--pin=${WORD}`], "error: argument 4: unknown flag\n", 2],
  [[WORD, "add", ID], "error: argument 1: unknown command\n", 2],
  [["add", WORD, "b@x", "1234"], "error: <by>: not a Id[User], such as 7\n", 2],
  [["long", ID, WORD], "error: E-CLAIM: ~", 1],
  [["wide", ID, WIDE], "error: E-RUNTIME: ~", 1],
];

/** What is done to the store, with the word in it. Its owner may see which state is no state of the program: not here. */
const SPOILT: readonly (readonly [from: string, to: string])[] = [
  ['"1234"', `"${WORD}${WORD}"`],
  ['"pin":"1234"', '"pin":1'],
  ['"pin":', `"${WORD}":`],
  ["]", `]${WORD}`],
  ['"tries":0', '"tries":77'],
];

class Hush {
  /** All that it wrote by itself: on standard error, and each file but the store. */
  readonly wrote: (readonly [where: string, text: string])[] = [];
  private readonly dir: string;

  constructor(
    private readonly program: string,
    private readonly work: string,
  ) {
    this.dir = mkdtempSync(join(work, "hush-"));
  }

  async run(args: readonly string[]): Promise<{ err: string; code: number }> {
    const env = { PATH: process.env.PATH, HUSH_LOG: "calls.log" };
    const p = Bun.spawn([...UNMASKED, this.program, ...args], { cwd: this.dir, env, stdout: "pipe", stderr: "pipe" });
    const [out, err, code] = await Promise.all([new Response(p.stdout).text(), new Response(p.stderr).text(), p.exited]);
    if (CAUGHT.test(err)) throw new Error(`${args.join(" ")}\n${err}`);
    this.wrote.push([`standard error of ${args[0]}`, err], [`standard output of ${args[0]}`, out]);
    // An app in which something waits says that it writes no log.
    return { err: err.replace(/^no log: .*\n/, ""), code };
  }

  get store(): string {
    return readFileSync(join(this.dir, STORE), "utf8");
  }

  set store(text: string) {
    writeFileSync(join(this.dir, STORE), text);
  }

  /** A server on its store: what each request comes to, by its status. */
  async serves(asked: readonly (readonly [path: string, body?: string, head?: Record<string, string>])[]): Promise<number[]> {
    const server = await new Server(this.program, this.work, this.dir).opens();
    const statuses: number[] = [];
    for (const [path, body, head] of asked) {
      const headers = { Authorization: `Bearer ${KEY}`, ...(body === undefined ? {} : { "Content-Type": "application/json" }), ...head };
      const said = await server.ask(path, { method: body === undefined ? "GET" : "POST", headers, body });
      statuses.push(Number.parseInt(said, 10));
    }
    const { out } = await server.ends();
    this.wrote.push(["the lines of the server", server.said], ["standard output of the server", out]);
    return statuses;
  }

  leaks(): string[] {
    const files = readdirSync(this.dir).filter((name) => name !== STORE && !/^\.hush\.json\.[0-9]+\.tmp$/.test(name));
    const all = [...this.wrote, ...files.map((name) => [`the file ${name}`, name + readFileSync(join(this.dir, name), "utf8")] as const)];
    return all.flatMap(([where, text]) => HIDDEN.filter((word) => text.includes(word)).map((word) => `${word}, in ${where}`));
  }
}

export async function hush(program: string, work: string, is: Is): Promise<void> {
  const app = new Hush(program, work);
  for (const [args, says, code] of COMMANDS) {
    const got = await app.run(args);
    const isStop = says.endsWith("~");
    const err = isStop ? got.err.slice(0, says.length - 1) : got.err;
    is(`${args.join(" ")}`, [err, got.code], [isStop ? says.slice(0, -1) : says, code]);
  }
  const statuses = await app.serves([
    [`/people/${WORD}`, '{"pin":"1234"}'],
    ["/people/d@x", `{"pin":"${WORD}"}`],
    [`/long/${WORD}`, "{}"],
    [`/mails/none${WORD}`],
    [`/mails/${WORD}`],
    ["/me"],
    [`/${WORD}/${WORD}`],
    [`/people/${WORD}`, `{"${WORD}":1}`, { [`X-${WORD}`]: WORD }],
    ["/me", undefined, { Authorization: `Bearer ${WORD}` }],
  ]);
  is("what the server answers", statuses, [409, 400, 500, 404, 200, 200, 404, 400, 401]);
  const kept = app.store;
  is("the store has the word", kept.includes(WORD), true);
  const later = await app.run(["later", ID, WORD]);
  is("a task whose call nobody answers, and which then stops", /"why":"connect"/.test(later.err), true);
  for (const [from, to] of SPOILT) {
    app.store = kept.replace(from, to);
    is(`a store with ${to}`, [kept.includes(from), (await app.run(["add", ID, "e@x", "1234"])).code], [true, 3]);
  }
  app.store = kept;
  is("a value with a label is written down", app.leaks(), []);
}
