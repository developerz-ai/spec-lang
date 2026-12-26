// What an app would have written down of the calls of a test, a line for each, for `spec-lang retrace`: arguments and
// answers as the store has values (libs/cli/real/README.md, "The store"), read off the text the toolchain shows them as.

/** What `spec-lang run` says of a statement: its text and its answer. */
export type Did = { ran?: string; answer?: string };

/** A value that no store holds, or a text that is no value. */
class Unheld extends Error {}

const NANOS: Record<string, bigint> = {
  ns: 1n,
  us: 1_000n,
  ms: 1_000_000n,
  s: 1_000_000_000n,
  min: 60_000_000_000n,
  h: 3_600_000_000_000n,
  d: 86_400_000_000_000n,
};
const WORD = /^[ui](8|16|32|64)$/;
/** What the text of a value has behind a `\`. */
const ESCAPES: Record<string, string> = { n: "\n", t: "\t", r: "\r", "0": "\0", '"': '"', "\\": "\\", "'": "'" };

/** The text of a value, read into its JSON. `firsts`: what the first field of each record and variant is called. */
class Reader {
  private at = 0;
  constructor(
    private readonly text: string,
    private readonly firsts: Map<string, string>,
  ) {}

  /** The whole text as one value. */
  whole(): string {
    const value = this.value();
    this.end();
    return value;
  }

  /** The whole text as the arguments of a call whose first parameter is `first`. */
  call(first: string): string {
    const args = this.fields(first, "");
    this.end();
    return args;
  }

  private end(): void {
    if (this.at < this.text.length) throw new Unheld(this.text.slice(this.at));
  }

  /** What `form` finds here, taken off with the spaces behind it. */
  private take(form: RegExp): RegExpExecArray | undefined {
    form.lastIndex = this.at;
    const found = form.exec(this.text);
    if (found === null) return undefined;
    this.at += found[0].length;
    while (this.text[this.at] === " ") this.at++;
    return found;
  }

  private need(form: RegExp): RegExpExecArray {
    const found = this.take(form);
    if (found === undefined) throw new Unheld(this.text.slice(this.at));
    return found;
  }

  /** Items up to `close`, each read by `one`. */
  private items(close: RegExp, one: () => string): string[] {
    const all: string[] = [];
    while (this.take(close) === undefined) {
      if (all.length > 0) this.need(/,/y);
      all.push(one());
    }
    return all;
  }

  /** `3, c4: 5` as an object, up to `close` or the end. */
  private fields(first: string, close: string): string {
    const end = close === "" ? /$/y : /\)/y;
    const all = this.items(end, () => `${JSON.stringify(this.take(/([a-z]\w*): /y)?.[1] ?? first)}:${this.value()}`);
    return `{${all.join(",")}}`;
  }

  private value(): string {
    if (this.take(/\(\)/y)) return "null";
    if (this.take(/\(/y)) {
      const all = this.items(/\)/y, () => this.value());
      return all.length === 1 ? (all[0] ?? "") : `[${all.join(",")}]`;
    }
    if (this.take(/\[/y)) return `[${this.items(/\]/y, () => this.value()).join(",")}]`;
    const quoted = this.take(/(date|url)?"((?:[^"\\{]|\\u\{[0-9a-fA-F]+\}|\\[^u])*)"/y);
    if (quoted) return JSON.stringify(quoted[1] === undefined ? unescaped(quoted[2] ?? "") : quoted[2]);
    const number = this.take(/(-?\d[\d_]*)(\.\d+)?([A-Za-z]\w*)?/y);
    if (number) return numeral((number[1] ?? "").replaceAll("_", ""), number[2] ?? "", number[3] ?? "");
    const [, name = "", opens] = this.need(/([A-Za-z]\w*)(\()?/y);
    return opens === undefined ? this.bare(name) : this.built(name);
  }

  private bare(name: string): string {
    if (name === "none") return "null";
    if (name === "true" || name === "false") return name;
    // A constant is not looked up.
    if (!this.firsts.has(name) && !/^V\d+$/.test(name)) throw new Unheld(name);
    return JSON.stringify(name);
  }

  private built(name: string): string {
    if (name === "Set") return `[${this.items(/\)/y, () => this.value()).join(",")}]`;
    if (name === "Map") {
      const entry = () => {
        const key = this.value();
        this.need(/->/y);
        return `[${key},${this.value()}]`;
      };
      return `[${this.items(/\)/y, entry).join(",")}]`;
    }
    if (name === "Id" || name === "Some") {
      const isNullable = name === "Some" && /^(none|Some\(|\(\))/.test(this.text.slice(this.at));
      const inside = this.value();
      this.need(/\)/y);
      return isNullable ? `{"some":${inside}}` : inside;
    }
    if (this.take(/\)/y)) return "{}";
    const first = this.firsts.get(name);
    if (first === undefined) throw new Unheld(name);
    const fields = this.fields(first, ")");
    return /^V\d/.test(name) ? `{"${name}":${fields}}` : fields;
  }
}

function numeral(whole: string, part: string, unit: string): string {
  const nanos = NANOS[unit];
  if (nanos !== undefined && part === "") return `"${BigInt(whole) * nanos}"`;
  if (unit === "USD" || (unit === "" && part !== "")) return `"${whole}${part}${unit}"`;
  if (unit !== "" && !WORD.test(unit)) throw new Unheld(unit);
  // A larger one has no place in a store.
  if (BigInt(whole) > 2n ** 53n || BigInt(whole) < -(2n ** 53n)) throw new Unheld(whole);
  return whole;
}

const unescaped = (text: string): string =>
  text.replace(/\\(?:u\{([0-9a-fA-F]+)\}|(.))/g, (_, code?: string, sign = "") => {
    if (code !== undefined) return String.fromCodePoint(Number.parseInt(code, 16));
    const is = ESCAPES[sign];
    if (is === undefined) throw new Unheld(sign);
    return is;
  });

/** The line that a log begins with, of the first values that `run` said of the `states`: none where no store holds one. */
export function storeOf(decls: string[], states: string[], did: Did[]): string | undefined {
  const firsts = firstsOf(decls);
  try {
    const values = states.map((name, i) => `,${JSON.stringify(name)}:${new Reader(did[i]?.answer ?? "", firsts).whole()}`);
    return `{"world":{"version":1${values.join("")}}}`;
  } catch (e) {
    if (e instanceof Unheld) return undefined;
    throw e;
  }
}

/** What the first field of each record and variant is called. */
function firstsOf(decls: string[]): Map<string, string> {
  const fields = decls.filter((d) => /^(?:@.*\n)*type /.test(d)).flatMap((d) => [...d.matchAll(/\b([A-Z]\w*)\((?:@\w+ )*([a-z]\w*): /g)]);
  return new Map(fields.map(([, name = "", field = ""]) => [name, field]));
}

const CALL = /^(?:let \w+ = )?(?:try_call\((\w+)\((.*)\)\)|(\w+)\((.*)\))$/s;

/**
 * The log of a run that had only calls of rules, one line for each. None when a statement is something else, or a value
 * is one that no store holds.
 */
export function logOf(decls: string[], did: Did[]): string[] | undefined {
  const firsts = firstsOf(decls);
  const heads = decls.flatMap((d) => [...d.matchAll(/^(?:pub )?rule (\w+)\((?:@\w+ )*(\w+)?/gm)]);
  const params = new Map(heads.map(([, name = "", first = ""]) => [name, first]));
  const read = (text: string) => new Reader(text, firsts);
  try {
    return did.map(({ ran = "", answer = "" }) => {
      const [, tried, triedArgs, called, calledArgs] = CALL.exec(ran) ?? [];
      const rule = tried ?? called;
      const first = params.get(rule ?? "");
      if (rule === undefined || first === undefined) throw new Unheld(ran);
      const args = read(triedArgs ?? calledArgs ?? "").call(first);
      const failed = /^Err\(fail (\w+)/.exec(answer)?.[1];
      const gave = tried === undefined ? answer : answer.replace(/^Ok\((.*)\)$/s, "$1");
      const said = failed === undefined ? `"ok":${gave === "" ? "null" : read(gave).whole()}` : `"fails":"${failed}"`;
      return `{"rule":"m.${rule}","args":${args},${said}}`;
    });
  } catch (e) {
    if (e instanceof Unheld) return undefined;
    throw e;
  }
}
