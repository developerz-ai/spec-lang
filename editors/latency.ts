// How long an editor waits after a key: `bun editors/latency.ts <file.slg> [<spec-lang>]` opens the file, types in the
// first `let`, and times what an editor asks for after each change. The directory it runs in is the one the editor has open.
// Nothing is written to disk.
import { readFileSync } from "node:fs";
import { resolve } from "node:path";

const KEYS = 30;
const [file, program = "spec-lang"] = process.argv.slice(2);
if (!file) throw new Error("name a .slg file");

const path = resolve(file);
const uri = `file://${path}`;
const server = Bun.spawn([program, "lsp"], { stdin: "pipe", stdout: "pipe" });

type Message = { id?: number | string; method?: string; params?: { uri?: string; diagnostics?: unknown[] }; result?: unknown };

const heard: Message[] = [];
let awake = () => {};

async function listen(): Promise<void> {
  let bytes = Buffer.alloc(0);
  for await (const chunk of server.stdout) {
    bytes = Buffer.concat([bytes, chunk]);
    for (;;) {
      const head = bytes.indexOf("\r\n\r\n");
      const length = Number(/content-length: (\d+)/i.exec(bytes.subarray(0, Math.max(head, 0)).toString())?.[1]);
      if (head < 0 || bytes.length < head + 4 + length) break;
      heard.push(JSON.parse(bytes.subarray(head + 4, head + 4 + length).toString()));
      bytes = bytes.subarray(head + 4 + length);
      awake();
    }
  }
}
listen();

const send = (message: object) => {
  const text = JSON.stringify({ jsonrpc: "2.0", ...message });
  server.stdin.write(`Content-Length: ${Buffer.byteLength(text)}\r\n\r\n${text}`);
  server.stdin.flush();
};

/** The first message from now on that is wanted. */
async function wait(wanted: (m: Message) => boolean): Promise<Message> {
  for (let next = 0; ; ) {
    for (; next < heard.length; next++) {
      const m = heard[next] as Message;
      if (wanted(m)) {
        heard.length = 0;
        return m;
      }
    }
    await new Promise<void>((done) => {
      awake = done;
    });
  }
}

let id = 0;
const ask = (method: string, params: object) => {
  send({ id: ++id, method, params });
  const own = id;
  return wait((m) => m.id === own);
};

const text = readFileSync(path, "utf8");
let version = 1;
const change = (now: string) =>
  send({ method: "textDocument/didChange", params: { textDocument: { uri, version: ++version }, contentChanges: [{ text: now }] } });
const published = (m: Message) => m.method === "textDocument/publishDiagnostics" && m.params?.uri === uri;

const times = new Map<string, number[]>();
async function time(what: string, work: () => Promise<unknown>): Promise<void> {
  const from = performance.now();
  await work();
  times.set(what, [...(times.get(what) ?? []), performance.now() - from]);
}

await ask("initialize", { processId: null, rootUri: `file://${process.cwd()}`, capabilities: {} });
send({ method: "initialized", params: {} });
await time("open, first diagnostics", async () => {
  send({ method: "textDocument/didOpen", params: { textDocument: { uri, languageId: "slg", version, text } } });
  const wrong = (await wait(published)).params?.diagnostics ?? [];
  if (wrong.length > 0) console.log(`${file} has ${wrong.length} diagnostics, the first: ${JSON.stringify(wrong[0])}`);
});

const lines = text.split("\n");
const at = Math.max(
  1,
  lines.findIndex((l) => /^ {2}let /.test(l)),
);
const textDocument = { uri };
const range = { start: { line: 0, character: 0 }, end: { line: 80, character: 0 } };
const position = { line: at, character: 6 };
for (let key = 0; key < KEYS; key++) {
  // A comment that grows, then a line that does not parse, then the text as it was.
  const typed = key % 3 === 2 ? lines[at] : `${lines[at]} ${key % 3 === 0 ? "// a" : "let ="}`;
  const now = lines.toSpliced(at, 1, typed as string).join("\n");
  await time(key % 3 === 1 ? "key that breaks the text, diagnostics" : "key, diagnostics", async () => {
    change(now);
    await wait(published);
  });
  if (key % 3 !== 0) continue;
  await time("colours", () => ask("textDocument/semanticTokens/full", { textDocument }));
  await time("hints", () => ask("textDocument/inlayHint", { textDocument, range }));
  await time("lines above checks", () => ask("textDocument/codeLens", { textDocument }));
  await time("hover", () => ask("textDocument/hover", { textDocument, position }));
  await time("folds", () => ask("textDocument/foldingRange", { textDocument }));
  await time("completion", () => ask("textDocument/completion", { textDocument, position }));
}
server.kill();

for (const [what, all] of times) {
  const sorted = all.toSorted((a, b) => a - b);
  const [middle, worst] = [sorted[Math.floor(sorted.length / 2)] ?? 0, sorted.at(-1) ?? 0];
  console.log(`${what.padEnd(40)} ${middle.toFixed(1).padStart(8)} ms   worst ${worst.toFixed(1).padStart(8)} ms   of ${all.length}`);
}
process.exit(0);
