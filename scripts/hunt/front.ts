// The front end asked about texts that are nearly programs: every command, the language server and the tools of a model
// answer each of them. No answer, a panic or a hang is a finding; so is a layout that says something else.
import { writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { Rng } from "./rng.ts";
import { type Answer, died, type Finding, problem, SILENT, type Sides, sameChecks } from "./sides.ts";
import { monsters, mutant, shortened, sources, type Text } from "./texts.ts";

export type Odd = { text: Text; finding: Finding };

/** What is wrong with the way a program is laid out: another meaning, or a second layout of the first. */
export async function layout(sides: Sides, path: string, before: Answer): Promise<Finding | undefined> {
  const fmt = (...args: string[]) => sides.run(["fmt", ...args, path]);
  const first = await fmt();
  // Bytes that are no text are a file it cannot read, and it says so.
  if (first.code === 2 && first.err.includes("valid UTF-8")) return undefined;
  if (first.code > 1 || first.ended !== undefined) return problem("fmt", died(first), first.err);
  if (first.code === 1) return undefined;
  const again = await fmt("--check");
  if (again.code !== 0) return problem("fmt", "a text it has laid out is not in its layout", again.out + again.err);
  if (before.checks === undefined) return undefined;
  const after = await sides.engine(path);
  return after.checks === undefined
    ? problem("fmt", "the text it has laid out is refused", after.refused?.[0]?.message ?? "")
    : sameChecks("fmt", "says something else", before.checks, after.checks);
}

/** What every command says of a text. */
async function commands(sides: Sides, path: string): Promise<Finding | undefined> {
  const engine = await sides.engine(path);
  if (engine.finding?.kind.startsWith("a run ends") === false) return engine.finding;
  if (engine.checks !== undefined) {
    const lir = await sides.lir(path, engine.checks);
    if (lir !== undefined && lir !== SILENT) return lir;
  }
  return layout(sides, path, engine);
}

const frame = (message: object): string => {
  const text = JSON.stringify(message);
  return `Content-Length: ${Buffer.byteLength(text)}\r\n\r\n${text}`;
};

/** A session of the language server in which a file becomes one text after the other, with questions about each. */
async function server(sides: Sides, path: string, texts: Text[], r: Rng): Promise<Finding | undefined> {
  const uri = `file://${path}`;
  const out: object[] = [{ jsonrpc: "2.0", id: 0, method: "initialize", params: { capabilities: {}, rootUri: `file://${dirname(path)}` } }];
  let id = 0;
  for (const [version, { bytes }] of texts.entries()) {
    const text = new TextDecoder().decode(bytes);
    const lines = text.split("\n");
    const textDocument = { uri, version, languageId: "slg", text };
    out.push(
      version === 0
        ? { jsonrpc: "2.0", method: "textDocument/didOpen", params: { textDocument } }
        : { jsonrpc: "2.0", method: "textDocument/didChange", params: { textDocument: { uri, version }, contentChanges: [{ text }] } },
    );
    for (const ask of ["hover", "completion", "definition", "references", "documentSymbol", "formatting", "prepareRename", "codeLens"]) {
      const line = r.int(0, lines.length);
      const position = { line, character: r.int(0, (lines[line]?.length ?? 0) + 1) };
      const params = {
        textDocument: { uri },
        position,
        context: { includeDeclaration: true },
        options: { tabSize: 2, insertSpaces: true },
      };
      out.push({ jsonrpc: "2.0", id: ++id, method: `textDocument/${ask}`, params });
    }
  }
  out.push({ jsonrpc: "2.0", id: ++id, method: "shutdown" }, { jsonrpc: "2.0", method: "exit" });
  const ran = await spoken(sides, path, "lsp", out.map(frame).join(""));
  const answers = new Set([...ran.out.matchAll(/"id":(\d+)/g)].map((m) => Number(m[1])));
  if (ran.code === 0 && answers.size === id + 1) return undefined;
  return problem("lsp", ran.code === 0 ? "leaves a question without an answer" : died(ran), ran.err);
}

/** The tools of `spec-lang mcp` on a project whose one file is the text. */
async function tools(sides: Sides, path: string): Promise<Finding | undefined> {
  const _meta = { "io.modelcontextprotocol/protocolVersion": "2026-07-28", "io.modelcontextprotocol/clientCapabilities": {} };
  const small = { runs: 3, traces: 3, steps: 5 };
  const calls: [string, object][] = [
    ["view", { decl: "m" }],
    ["test", small],
    ["edit", { edits: [{ op: "add", target: "m", with: "fn added(x: Int) -> Int = x;" }], dryRun: true }],
    ["build", { checks: "ts" }],
  ];
  const lines = calls.map(([name, args], id) =>
    JSON.stringify({ jsonrpc: "2.0", id, method: "tools/call", params: { name, arguments: args, _meta } }),
  );
  const ran = await spoken(sides, path, "mcp", `${lines.join("\n")}\n`);
  const answers = ran.out.split("\n").filter((l) => l.startsWith("{")).length;
  if (ran.code === 0 && answers >= calls.length) return undefined;
  return problem("mcp", ran.code === 0 ? "leaves a call without an answer" : died(ran), ran.err);
}

function spoken(sides: Sides, path: string, command: "lsp" | "mcp", input: string) {
  const from = join(dirname(path), "input");
  writeFileSync(from, input);
  const args = command === "mcp" ? [dirname(path)] : [];
  return sides.run([command, ...args], {}, from);
}

/** How many texts one session of the language server gets. */
const SESSION = 6;

/** Asks about `count` changed programs of a seed, and about each of the monsters when `all`. */
export async function front(sides: Sides, seed: number, count: number, all: boolean): Promise<Odd[]> {
  const from = sources();
  const texts: Text[] = Array.from({ length: count }, (_, i) => ({ name: `text ${i}`, bytes: mutant(new Rng(seed, i, 7), from) }));
  if (all) texts.push(...monsters());
  const odd: Odd[] = [];
  const asks = texts.map(async (text) => {
    const ask = async (path: string) => (await commands(sides, path)) ?? (await tools(sides, path));
    const finding = await sides.written(text.bytes, ask);
    if (finding !== undefined) odd.push({ text: await smallest(sides, text, finding, ask), finding });
  });
  for (let i = 0; i < texts.length; i += SESSION) {
    const some = texts.slice(i, i + SESSION);
    asks.push(
      sides
        .written("", (path) => server(sides, path, some, new Rng(seed, i, 8)))
        .then(async (finding) => {
          if (finding === undefined) return;
          for (const text of some) {
            const ask = (path: string) => server(sides, path, [text], new Rng(seed, i, 8));
            const alone = await sides.written(text.bytes, ask);
            if (alone !== undefined) return void odd.push({ text: await smallest(sides, text, alone, ask), finding: alone });
          }
          // None of them alone: it is what one leaves behind for the next, or chance.
          const names = some.map((t) => t.name).join(", then ");
          odd.push({ text: { name: `in one session: ${names}`, bytes: new Uint8Array() }, finding });
        }),
    );
  }
  await Promise.all(asks);
  return odd;
}

/** The text cut down, one of a monster's size as it is: its size is what it is about. */
async function smallest(sides: Sides, text: Text, finding: Finding, ask: (path: string) => Promise<Finding | undefined>): Promise<Text> {
  if (text.bytes.length > 50_000) return { ...text, bytes: text.bytes.slice(0, 200) };
  const holds = async (some: Uint8Array) => (await sides.written(some, ask))?.kind === finding.kind;
  return { ...text, bytes: await shortened(text.bytes, holds) };
}
