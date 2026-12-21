// Comparing two sides of one program, check by check (README.md: what a side reports). Pure: the other files here do
// the work of producing the sides.

export type Status = "pass" | "fail" | "blocked";
/** What a side says of one check. `code` is why it did not pass; `digest` is what a passing one saw. */
export type Answer = { status: Status; code?: string; digest?: string };
/** Check name to answer, in the order the side reported them. */
export type Checks = Map<string, Answer>;

const isStatus = (s: unknown): s is Status => s === "pass" || s === "fail" || s === "blocked";

/** The JSON objects of an output that may have other lines between them. */
export function objects(jsonl: string): Record<string, unknown>[] {
  return jsonl.split("\n").flatMap((line) => {
    if (!line.startsWith("{")) return [];
    try {
      return [JSON.parse(line) as Record<string, unknown>];
    } catch {
      return [];
    }
  });
}

function collect(pairs: [string, Answer][]): Checks {
  const checks: Checks = new Map();
  for (const [name, answer] of pairs) {
    if (checks.has(name)) throw new Error(`${name}: named twice`);
    checks.set(name, answer);
  }
  return checks;
}

function answer(o: Record<string, unknown>, status: Status): Answer {
  const code = (o.diagnostic as { code?: unknown } | null | undefined)?.code;
  return {
    status,
    ...(typeof code === "string" ? { code } : {}),
    ...(typeof o.digest === "string" ? { digest: o.digest } : {}),
  };
}

/** `spec-lang test --json`: a check is its declaration's path, and row i of a `@cases` table is `<path> case[i]`. */
export function engineChecks(jsonl: string): Checks {
  const rows = new Map<string, number>();
  return collect(
    objects(jsonl).flatMap((o): [string, Answer][] => {
      if (o.stage !== "test" || typeof o.decl !== "string" || !isStatus(o.status)) return [];
      if (o.kind !== "case") return [[o.decl, answer(o, o.status)]];
      const row = rows.get(o.decl) ?? 0;
      rows.set(o.decl, row + 1);
      return [[`${o.decl} case[${row}]`, answer(o, o.status)]];
    }),
  );
}

/** Every other side: `{"check": "<name>", "status": "..."}` per line. */
export function sideChecks(jsonl: string): Checks {
  return collect(
    objects(jsonl).flatMap((o): [string, Answer][] =>
      typeof o.check === "string" && isStatus(o.status) ? [[o.check, answer(o, o.status)]] : [],
    ),
  );
}

/** Where a side differs from the engine, first difference first; empty when they agree. */
export function differences(engine: Checks, side: Checks, sideName: string): string[] {
  const out: string[] = [];
  for (const [name, wanted] of engine) {
    const other = side.get(name);
    if (other === undefined) out.push(`${name}: engine ${wanted.status}, ${sideName} missing`);
    else if (other.status !== wanted.status) out.push(`${name}: engine ${wanted.status}, ${sideName} ${other.status}`);
    else if (wanted.digest !== undefined && other.digest !== undefined && wanted.digest !== other.digest)
      out.push(`${name}: both ${wanted.status}, on other values: digest ${wanted.digest}, ${sideName} ${other.digest}`);
  }
  for (const [name, { status }] of side) if (!engine.has(name)) out.push(`${name}: engine missing, ${sideName} ${status}`);
  return out;
}

/** The checks of a program the engine must not find green, by name: `expected.tsv`. */
export type Expected = Map<string, { status: Status; code: string }>;

const said = (a: Answer): string => (a.code === undefined ? a.status : `${a.status} ${a.code}`);

/** Where the engine is not as the program says: green, but for the checks `expected.tsv` names. */
export function unexpected(engine: Checks, expected: Expected): string[] {
  const out: string[] = [];
  for (const [name, wanted] of expected) {
    const found = engine.get(name);
    if (found === undefined) out.push(`${name}: expected.tsv names no check of the program`);
    else if (found.status !== wanted.status || found.code !== wanted.code)
      out.push(`${name}: expected ${said(wanted)}, engine ${said(found)}`);
  }
  for (const [name, found] of engine) {
    // Only a backend runs a foreign body, so a check blocked by one is as green as the engine can make it.
    const green = found.status === "pass" || (found.status === "blocked" && found.code === "B-FOREIGN");
    if (!green && !expected.has(name)) out.push(`${name}: expected pass, engine ${said(found)}`);
  }
  return out;
}

/** What the stages of `spec-lang test --json` that end in error say: nothing when the program reached its tests. */
export function stagesInError(jsonl: string): string[] {
  const all = objects(jsonl);
  const failed = new Set(all.filter((o) => o.status === "error").map((o) => o.stage));
  return all.filter((o) => typeof o.severity === "string" && failed.has(o.stage)).map((o) => `${o.severity}[${o.code}] ${o.message}`);
}

/** The codes of the diagnostics of an output, each once. */
export function codesOf(jsonl: string): string[] {
  return [...new Set(objects(jsonl).flatMap((o) => (typeof o.code === "string" ? [o.code] : [])))];
}

/** What a side that prints nothing says: the codes of its diagnostics, and their text. */
export type Refusal = { codes: string[]; why: string };

/** Where a side that must refuse the program with `code` does something else; empty when it refuses as it must. */
export function refusalProblems(code: string, refusal: Refusal | undefined): string[] {
  if (refusal === undefined) return [`must refuse this program with ${code}, and takes it`];
  if (refusal.codes.length === 1 && refusal.codes[0] === code) return [];
  return [
    `must refuse this program with ${code}, and refuses it with ${refusal.codes.join(", ") || "no code"}`,
    ...lastLines(refusal.why, 15),
  ];
}

export const lastLines = (text: string, n: number): string[] => text.trimEnd().split("\n").slice(-n);
