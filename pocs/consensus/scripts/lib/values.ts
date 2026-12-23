// Reads values as `spec-lang test` prints them: `TimeOut(1)`, `Deliver(3, keep: true)`, `[0, 7]`. A variant or a record is
// its name and its arguments in order; the names before a colon say what the order says already.

export type Value = bigint | boolean | string | Value[] | { name: string; args: Value[] };

/** The one value `text` is, and nothing after it. */
export function read(text: string): Value {
  let at = 0;
  const fail = (what: string): never => {
    throw new Error(`${what} expected at ${at} of ${JSON.stringify(text)}`);
  };
  const token = (pattern: RegExp): string | undefined => {
    const found = new RegExp(`\\s*(${pattern.source})\\s*`, "y");
    found.lastIndex = at;
    const match = found.exec(text);
    if (match) at = found.lastIndex;
    return match?.[1];
  };
  const list = (end: RegExp): Value[] => {
    const items: Value[] = [];
    while (!token(end)) {
      token(/[a-z_]+:/);
      items.push(value());
      if (!token(/,/) && !text.startsWith(end.source.slice(1), at)) fail(`"," or "${end.source.slice(1)}"`);
    }
    return items;
  };
  const value = (): Value => {
    const number = token(/-?\d+/);
    if (number !== undefined) return BigInt(number);
    if (token(/\[/)) return list(/\]/);
    const name = token(/[A-Za-z_][\w.]*/) ?? fail("a value");
    if (name === "true" || name === "false") return name === "true";
    return token(/\(/) ? { name, args: list(/\)/) } : { name, args: [] };
  };
  const read = value();
  return at === text.length ? read : fail("the end");
}
