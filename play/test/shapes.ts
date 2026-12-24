// protocol.ts at run time: throws where the JSON of the crate is not what the page's types say.

import type { Break, Fix, Opened, Ran, Replay } from "../src/engine/protocol.ts";

type Shape = (value: unknown, at: string) => void;

const is =
  (...kinds: string[]): Shape =>
  (value, at) => {
    const kind = value === null ? "null" : Array.isArray(value) ? "list" : typeof value;
    if (!kinds.includes(kind)) throw new Error(`${at} is ${kind}, not ${kinds.join(" or ")}`);
  };
const one =
  (...words: string[]): Shape =>
  (value, at) => {
    if (!words.includes(String(value))) throw new Error(`${at} is ${value}, not one of ${words.join(", ")}`);
  };
const list =
  (item: Shape): Shape =>
  (value, at) => {
    is("list")(value, at);
    for (const [i, x] of (value as unknown[]).entries()) item(x, `${at}[${i}]`);
  };
/** Every key, and no other. A key that ends in `?` may be absent. */
const record =
  (fields: Record<string, Shape>): Shape =>
  (value, at) => {
    is("object")(value, at);
    const found = value as Record<string, unknown>;
    const known = Object.keys(fields).map((k) => k.replace("?", ""));
    for (const key of Object.keys(found)) if (!known.includes(key)) throw new Error(`${at}.${key} is not in protocol.ts`);
    for (const [key, shape] of Object.entries(fields)) {
      const name = key.replace("?", "");
      if (name in found) shape(found[name], `${at}.${name}`);
      else if (!key.endsWith("?")) throw new Error(`${at}.${name} is missing`);
    }
  };
const text = is("string");
const flag = is("boolean");
const maybe =
  (shape: Shape): Shape =>
  (value, at) => {
    if (value !== null) shape(value, at);
  };

const pair: Shape = (value, at) => {
  list(is("number"))(value, at);
  if ((value as unknown[]).length !== 2) throw new Error(`${at} is not a pair`);
};

const place = record({ file: text, from: is("number"), to: is("number") });
const edits = list(record({ place, text }));
const fix = record({ does: text, edits });
const kind = one("case", "test", "property", "law");
const diagnostic = record({
  severity: one("error", "warning", "failure", "blocked"),
  code: text,
  message: text,
  place: maybe(place),
  "decl?": text,
  "at?": text,
  "expected?": text,
  "found?": text,
  "saw?": list(text),
  "counterexample?": record({ shrunk: pair }),
  fixes: list(fix),
  notes: list(text),
});
const named = list(record({ name: text, text }));
const shown = record({ text, "head?": text, "fields?": named });
const world = list(
  record({ owner: text, name: text, holds: one("map", "set", "list", "one"), rows: list(record({ "key?": text, value: shown })) }),
);
const step = record({
  call: text,
  place,
  "reply?": record({ ok: flag, text }),
  inside: list(record({ text, place, "bound?": text, "failed?": text, world })),
  world,
  lead: flag,
  broke: flag,
});
const why = record({
  at: list(record({ name: text, "step?": is("number"), "world?": is("number"), "value?": text })),
  given: list(text),
  claim: text,
  place,
  sides: list(record({ text, "value?": text })),
});
const replay = record({ from: one("initial", "allowed", "given"), start: world, steps: list(step), with: named, "why?": why });
const check = record({ kind, decl: text, label: text, status: one("pass", "fail", "blocked"), evidence: text, "diagnostic?": diagnostic });

export function checkOpened(opened: Opened): void {
  const unit = record({ decl: text, name: text, kind, place, "why?": text });
  record({ stage: one("parse", "check", "ready"), diagnostics: list(diagnostic), units: list(unit) })(opened, "opened");
}
export function checkRan(ran: Ran): void {
  record({ checks: list(check), "replay?": replay })(ran, "ran");
}
export function checkReplay(value: Replay | null): void {
  maybe(replay)(value, "replay");
}
export function checkMends(mends: Fix[]): void {
  list(fix)(mends, "mends");
}
export function checkBreaks(breaks: Break[]): void {
  list(record({ decl: text, does: text, edits }))(breaks, "breaks");
}
