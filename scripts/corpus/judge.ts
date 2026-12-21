// Comparing two sides of one program, check by check. Pure: run.ts does the work of producing the sides.

export type Status = "pass" | "fail" | "blocked";
/** Check name to status, in the order the side reported them. */
export type Checks = Map<string, Status>;

const isStatus = (s: unknown): s is Status => s === "pass" || s === "fail" || s === "blocked";

function objects(jsonl: string): Record<string, unknown>[] {
  return jsonl.split("\n").flatMap((line) => {
    if (!line.startsWith("{")) return [];
    try {
      return [JSON.parse(line) as Record<string, unknown>];
    } catch {
      return [];
    }
  });
}

function collect(pairs: [string, Status][]): Checks {
  const checks: Checks = new Map();
  for (const [name, status] of pairs) {
    if (checks.has(name)) throw new Error(`${name}: named twice`);
    checks.set(name, status);
  }
  return checks;
}

/** `spec-lang test --json`: a check is its declaration's path, and row i of a `@cases` table is `<path> case[i]`. */
export function engineChecks(jsonl: string): Checks {
  const rows = new Map<string, number>();
  return collect(
    objects(jsonl).flatMap((o): [string, Status][] => {
      if (o.stage !== "test" || typeof o.decl !== "string" || !isStatus(o.status)) return [];
      if (o.kind !== "case") return [[o.decl, o.status]];
      const row = rows.get(o.decl) ?? 0;
      rows.set(o.decl, row + 1);
      return [[`${o.decl} case[${row}]`, o.status]];
    }),
  );
}

/** Every other side: `{"check": "<name>", "status": "..."}` per line; other fields are ignored. */
export function sideChecks(jsonl: string): Checks {
  return collect(
    objects(jsonl).flatMap((o): [string, Status][] => (typeof o.check === "string" && isStatus(o.status) ? [[o.check, o.status]] : [])),
  );
}

/** Where a side differs from the engine, first difference first; empty when they agree. */
export function differences(engine: Checks, side: Checks, sideName: string): string[] {
  const out: string[] = [];
  for (const [name, status] of engine) {
    const other = side.get(name);
    if (other === undefined) out.push(`${name}: engine ${status}, ${sideName} missing`);
    else if (other !== status) out.push(`${name}: engine ${status}, ${sideName} ${other}`);
  }
  for (const [name, status] of side) if (!engine.has(name)) out.push(`${name}: engine missing, ${sideName} ${status}`);
  return out;
}
