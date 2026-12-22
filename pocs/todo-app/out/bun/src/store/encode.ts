// Projected by hand from state tasks, state next_no under @store(file(".todo.json")), "Bytes written" (src/todo/board.slg, docs/contract.md section 3). Stand-in for spec-lang build output; change the spec, not this file.

import type { World } from "../board/world.ts";
import type { Task } from "../model/task.ts";
import { MAX_NEXT_NO } from "./limits.ts";

export type Encoded = { readonly ok: true; readonly text: string } | { readonly ok: false; readonly error: "full" };

// biome-ignore lint/suspicious/noControlCharactersInRegex: JSON requires these escaped.
const ESCAPE = /["\\\x00-\x1f]/g;

/** Only `"`, `\` and what JSON cannot hold raw are escaped; Title and Tag claims rule the last out, a message does not. */
export function quote(s: string): string {
  return `"${s.replace(ESCAPE, (c) => (c < " " ? `\\u${c.charCodeAt(0).toString(16).padStart(4, "0")}` : `\\${c}`))}"`;
}

function taskJson(t: Task): string {
  return `{"no":${t.no},"title":${quote(t.title)},"status":"${t.status}","priority":"${t.priority}","tags":[${t.tags.map(quote).join(",")}]}`;
}

/** The canonical bytes: one line, keys in fixed order, tasks by `no` ascending, tags in code-point order. */
export function encodeWorld(w: World): Encoded {
  if (w.nextNo > MAX_NEXT_NO) return { ok: false, error: "full" };
  const tasks = [...w.tasks.values()].sort((a, b) => (a.no < b.no ? -1 : 1)).map(taskJson);
  return { ok: true, text: `{"version":1,"next_no":${w.nextNo},"tasks":[${tasks.join(",")}]}\n` };
}
