// The author under trial: a command that the caller names. It reads the conversation as one JSON object on standard
// input and answers on standard output, with a text or with `{"text": .., "usage": {"input": .., "output": ..}}`.
import { spawnSync } from "node:child_process";

export type Message = { role: "user" | "assistant"; content: string };
/** Tokens as the command counts them. Nobody else can: a harness that estimates them would invent a result. */
export type Usage = { input: number; output: number };
export type Answer = { text: string; usage: Usage | null };

export function ask(command: string, messages: Message[], seconds: number): Answer {
  const input = JSON.stringify({ messages });
  const done = spawnSync("sh", ["-c", command], { input, encoding: "utf8", timeout: seconds * 1000, maxBuffer: 64 * 1024 * 1024 });
  if (done.status !== 0) throw new Error(`the model ended with ${done.signal ?? done.status}: ${done.stderr.slice(0, 500)}`);
  return read(done.stdout);
}

export function read(out: string): Answer {
  try {
    const { text, usage } = JSON.parse(out) as { text?: unknown; usage?: Partial<Usage> };
    if (typeof text === "string") {
      const counted = Number.isInteger(usage?.input) && Number.isInteger(usage?.output);
      return { text, usage: counted ? { input: usage?.input ?? 0, output: usage?.output ?? 0 } : null };
    }
  } catch {
    // A plain text.
  }
  return { text: out, usage: null };
}

/** The files of an answer: each a fence whose first line says the language and the path. */
export function files(text: string, ending: string): Record<string, string> {
  const fence = /^```[\w-]*[ \t]+([\w./-]+)[ \t]*\r?\n([\s\S]*?)^```[ \t]*$/gm;
  const found = [...text.matchAll(fence)].map(([, path = "", body = ""]) => [path, body] as const);
  const isOurs = (path: string) => path.endsWith(`.${ending}`) && !path.startsWith("/") && !path.split("/").includes("..");
  return Object.fromEntries(found.filter(([path]) => isOurs(path)));
}
