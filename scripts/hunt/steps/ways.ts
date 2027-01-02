// The three ways by which a program is changed: `spec-lang edit`, the tool `edit` of `spec-lang mcp`, and an editor that has
// `spec-lang lsp`. Each has a folder of its own with the same program, and all share one cache.
import { mkdirSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { dirname, join, relative } from "node:path";
import type { Subprocess } from "bun";
import { declsIn, type Edit, type Files, moduleOf, type Step } from "./draw.ts";

/** Far more than any answer takes. */
const PATIENCE_MS = 120_000;
/** Thrown when it was not enough: that says how busy the machine is, and nothing of the program. */
export class Late extends Error {}
/** What comes of it; nothing where the time was not enough, and then `late` is told at what. */
export async function inTime<T>(what: Promise<T>, late: (at: string) => void): Promise<T | undefined> {
  try {
    return await what;
  } catch (e) {
    if (!(e instanceof Late)) throw e;
    late(e.message);
    return undefined;
  }
}
export const LOCK = "spec-lang.lock";

/** Every file of a folder, hidden ones too: a refused edit leaves none behind. One that goes while it is read is none. */
export function filesIn(dir: string): Files {
  const files: Files = new Map();
  for (const path of (readdirSync(dir, { recursive: true }) as string[]).sort()) {
    try {
      if (statSync(join(dir, path)).isFile()) files.set(path, readFileSync(join(dir, path), "utf8"));
    } catch (error) {
      if ((error as NodeJS.ErrnoException).code !== "ENOENT") throw error;
    }
  }
  return files;
}

export function put(dir: string, files: Files): void {
  for (const [path, text] of files) {
    mkdirSync(dirname(join(dir, path)), { recursive: true });
    writeFileSync(join(dir, path), text);
  }
}

export type Env = { spec: string; cache: string };
export type Ran = { code: number; out: string; err: string };

/** Runs the toolchain once. */
export async function run({ spec, cache }: Env, args: string[], input = ""): Promise<Ran> {
  const child = Bun.spawn([spec, ...args], {
    env: { ...process.env, SPEC_LANG_CACHE: cache },
    stdin: new TextEncoder().encode(input),
    stdout: "pipe",
    stderr: "pipe",
    timeout: PATIENCE_MS,
  });
  const [out, err, code] = await Promise.all([new Response(child.stdout).text(), new Response(child.stderr).text(), child.exited]);
  if (child.signalCode === "SIGTERM") throw new Late(args[0]);
  return { code, out, err };
}

type Json = Record<string, unknown>;
type Message = { id?: number | string; method?: string; params?: Json; result?: unknown; error?: { message: string } };

/** A process that answers in JSON-RPC over its standard input and output. */
class Talk {
  private readonly child: Subprocess<"pipe", "pipe", "pipe">;
  private readonly waiting = new Map<number, (said: Message) => void>();
  private next = 0;
  /** What the server asks of its client. */
  readonly asked: Message[] = [];

  constructor(
    { spec, cache }: Env,
    args: string[],
    private readonly framed: boolean,
  ) {
    const env = { ...process.env, SPEC_LANG_CACHE: cache };
    this.child = Bun.spawn([spec, ...args], { env, stdin: "pipe", stdout: "pipe", stderr: "pipe" });
    void this.listen();
  }

  private async listen(): Promise<void> {
    let rest = Buffer.alloc(0);
    for await (const bytes of this.child.stdout) {
      rest = Buffer.concat([rest, bytes]);
      for (;;) {
        const [from, to] = this.framed ? frame(rest) : [0, rest.indexOf("\n")];
        if (to < 0 || rest.length < to) break;
        const said = JSON.parse(rest.subarray(from, to).toString()) as Message;
        rest = rest.subarray(this.framed ? to : to + 1);
        if (said.method === undefined) this.waiting.get(said.id as number)?.(said);
        else if (said.id !== undefined) {
          this.asked.push(said);
          this.send({ id: said.id, result: { applied: true } });
        }
      }
    }
    // Whoever still waits hears that nobody is there.
    for (const answer of this.waiting.values()) answer({ error: { message: GONE } });
  }

  private send(message: object): void {
    const text = JSON.stringify({ jsonrpc: "2.0", ...message });
    this.child.stdin.write(this.framed ? `Content-Length: ${Buffer.byteLength(text)}\r\n\r\n${text}` : `${text}\n`);
    this.child.stdin.flush();
  }

  tell(method: string, params: Json): void {
    this.send({ method, params });
  }

  async ask(method: string, params: Json): Promise<Message> {
    const id = ++this.next;
    const answer = new Promise<Message>((done) => this.waiting.set(id, done));
    this.send({ id, method, params });
    let timer: Timer | undefined;
    const late = new Promise<never>((_, fail) => {
      timer = setTimeout(() => fail(new Late(method)), PATIENCE_MS);
    });
    try {
      return await Promise.race([answer, late]);
    } finally {
      clearTimeout(timer);
      this.waiting.delete(id);
    }
  }

  end(): void {
    this.child.kill();
  }
}

/** What stands in `error` when the process has ended. */
export const GONE = "the server is gone";

/** Where the first message of framed bytes begins and ends; -1 while its head is not whole. */
function frame(bytes: Buffer): [number, number] {
  const head = bytes.indexOf("\r\n\r\n");
  if (head < 0) return [0, -1];
  const length = Number(/Content-Length: (\d+)/i.exec(bytes.subarray(0, head).toString())?.[1]);
  return [head + 4, head + 4 + length];
}

/** What came of a step: `why` it was refused, when it was. */
export type Came = { wrote: boolean; why: string };

/** An agent with the tools. */
export class Agent {
  private readonly talk: Talk;
  /** How many edits of the session are not on disk. */
  waits = 0;
  /** What the session is called. */
  session = "s";

  constructor(
    env: Env,
    readonly dir: string,
  ) {
    this.talk = new Talk(env, ["mcp", dir], false);
  }

  async begin(): Promise<void> {
    const clientInfo = { name: "hunt", version: "1" };
    await this.talk.ask("initialize", { protocolVersion: "2025-11-25", capabilities: {}, clientInfo });
    this.talk.tell("notifications/initialized", {});
  }

  /** The text that the tool answers with. */
  async edit(given: Json): Promise<Came> {
    const said = await this.talk.ask("tools/call", { name: "edit", arguments: given });
    if (said.error !== undefined) return { wrote: false, why: said.error.message };
    const { isError, content } = said.result as { isError?: boolean; content: { text: string }[] };
    const text = content.map((c) => c.text).join("\n");
    this.waits = Number(/^session \S+: (\d+) not on disk yet/m.exec(text)?.[1] ?? 0);
    // In a session what does not check waits too, for the call that mends it.
    return { wrote: isError !== true && !/^not written; the /.test(text), why: text };
  }

  end(): void {
    this.talk.end();
  }
}

type Place = { line: number; character: number };
type Change = { range: { start: Place; end: Place }; newText: string };
type Applied = { changes?: Record<string, Change[]>; documentChanges?: { textDocument: { uri: string }; edits: Change[] }[] };

const offsetOf = (text: string, { line, character }: Place): number => {
  let at = 0;
  for (let i = 0; i < line; i++) at = text.indexOf("\n", at) + 1;
  return at + character;
};
const placeOf = (text: string, offset: number): Place => {
  const before = text.slice(0, offset).split("\n");
  return { line: before.length - 1, character: before.at(-1)?.length ?? 0 };
};
function changed(text: string, changes: Change[]): string {
  const all = changes.map((c) => ({ lo: offsetOf(text, c.range.start), hi: offsetOf(text, c.range.end), by: c.newText }));
  for (const { lo, hi, by } of all.sort((a, b) => b.lo - a.lo)) text = text.slice(0, lo) + by + text.slice(hi);
  return text;
}

/** An editor with every file of the project open. It types what the server has no action for. */
export class Editor {
  private readonly talk: Talk;
  private readonly open = new Set<string>();
  private version = 1;

  constructor(
    env: Env,
    readonly dir: string,
  ) {
    this.talk = new Talk(env, ["lsp"], true);
  }

  private uri = (path: string): string => `file://${join(this.dir, path)}`;

  async begin(): Promise<void> {
    const workspace = { didChangeWatchedFiles: { dynamicRegistration: true }, applyEdit: true };
    const workspaceFolders = [{ uri: `file://${this.dir}`, name: "w" }];
    await this.talk.ask("initialize", { processId: null, capabilities: { workspace }, workspaceFolders });
    this.talk.tell("initialized", {});
    this.sees(filesIn(this.dir));
  }

  /** The documents are these now, and saved. */
  private sees(files: Files): void {
    for (const path of this.open)
      if (!files.has(path)) {
        rmSync(join(this.dir, path), { force: true });
        this.talk.tell("textDocument/didClose", { textDocument: { uri: this.uri(path) } });
        this.open.delete(path);
      }
    put(this.dir, files);
    for (const [path, text] of files) {
      if (!path.endsWith(".slg")) continue;
      const uri = this.uri(path);
      const version = ++this.version;
      if (this.open.has(path)) this.talk.tell("textDocument/didChange", { textDocument: { uri, version }, contentChanges: [{ text }] });
      else this.talk.tell("textDocument/didOpen", { textDocument: { uri, languageId: "slg", version, text } });
      this.open.add(path);
      this.talk.tell("textDocument/didSave", { textDocument: { uri } });
    }
    this.talk.tell("workspace/didChangeWatchedFiles", { changes: [{ uri: this.uri(LOCK), type: 2 }] });
  }

  /** Types the program that is to be. */
  type(files: Files): void {
    this.sees(files);
  }

  /** The files with an edit of the server in them, each laid out as the editor does it when it saves. */
  private async take(edit: Applied): Promise<void> {
    const files = filesIn(this.dir);
    const all = edit.documentChanges?.map((d) => [d.textDocument.uri, d.edits] as const) ?? Object.entries(edit.changes ?? {});
    for (const [uri, edits] of all) {
      const path = relative(this.dir, uri.replace("file://", ""));
      files.set(path, changed(files.get(path) ?? "", edits));
    }
    this.sees(files);
    for (const path of this.open) {
      const said = await this.talk.ask("textDocument/formatting", {
        textDocument: { uri: this.uri(path) },
        options: { tabSize: 2, insertSpaces: true },
      });
      files.set(path, changed(files.get(path) ?? "", (said.result as Change[] | null) ?? []));
    }
    this.sees(files);
  }

  /** What the editor can ask the server for; `undefined` when somebody has to type it. */
  async make(step: Step): Promise<Came | undefined> {
    const [edit] = step;
    if (step.length !== 1 || edit === undefined || edit.at !== undefined) return undefined;
    const files = filesIn(this.dir);
    const decl = declsIn(files).find((d) => `${d.module}.${d.name}` === edit.target);
    if (decl === undefined) return undefined;
    const uri = this.uri(decl.path);
    if (edit.op === "rename") return this.rename(uri, placeOf(files.get(decl.path) ?? "", decl.nameAt), edit);
    const isThere = [...files.keys()].some((p) => moduleOf(p) === edit.to);
    return edit.op === "move" && isThere ? this.move(uri, edit) : undefined;
  }

  private async rename(uri: string, position: Place, { to = "" }: Edit): Promise<Came> {
    const said = await this.talk.ask("textDocument/rename", { textDocument: { uri }, position, newName: to });
    if (said.error !== undefined) return { wrote: false, why: said.error.message };
    if (!said.result) return { wrote: false, why: "it has no edit for that name, and does not say why" };
    await this.take(said.result as Applied);
    return { wrote: true, why: "" };
  }

  private async move(uri: string, { target, to = "" }: Edit): Promise<Came | undefined> {
    this.talk.asked.length = 0;
    const said = await this.talk.ask("workspace/executeCommand", { command: "spec-lang.move", arguments: [uri, target, to] });
    // It takes no file away: whoever moves the last declaration of one moves the file.
    if (said.error?.message.startsWith("nothing would be left in ")) return undefined;
    if (said.error !== undefined) return { wrote: false, why: said.error.message };
    // The edit is a request of the server, which may come behind the answer.
    const edits = () => this.talk.asked.find((a) => a.method === "workspace/applyEdit");
    for (let waited = 0; edits() === undefined; waited += 5) {
      if (waited > PATIENCE_MS) throw new Late("workspace/applyEdit");
      await Bun.sleep(5);
    }
    const asked = edits() as Message;
    await this.take((asked.params as { edit: Applied }).edit);
    return { wrote: true, why: "" };
  }

  end(): void {
    this.talk.end();
  }
}
