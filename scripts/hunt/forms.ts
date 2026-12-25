// Which forms of the language a hunt has drawn together. A fault needs two that meet: a `where` in one corner of a program
// and an `@access` in another show nothing of a state that has both. So two forms meet where they stand in one declaration, or
// in two of which one names the other. Two that never do are where nobody has looked.

/** Whether a declaration has a form, by its text. A form that the hunt does not draw is here, too, and says so by a zero. */
type Has = (text: string) => boolean;

const like =
  (form: RegExp): Has =>
  (text) =>
    form.test(text);
/** A declaration of one of these kinds, whose head or notes are `also`. */
const of =
  (kinds: string, also?: RegExp): Has =>
  (text) =>
    new RegExp(`^(?:pub )?(?:${kinds})\\b`, "m").test(text) && (also === undefined || also.test(text));

const FORMS: Record<string, Has> = {
  "a record": of("type", /^(?:pub )?type \w+\((?!\))/m),
  "a type without fields": of("type|layout", /^(?:pub )?(?:type|layout) \w+\(\)/m),
  "a sum": of("type", /^(?:pub )?type \w+ = \w+(?:\(.*\))? \| /m),
  "a sum in itself": of("type", /^(?:pub )?type (\w+) = .*: \1\b/m),
  "a range": of("type", /^(?:pub )?type \w+ = -?\d+\.\.=/m),
  "a `where` about one value": of("type", /^(?:pub )?type \w+ = (?!Map|Set|List).* where /m),
  "a `where` about a whole collection": of("type", /^(?:pub )?type \w+ = (?:Map|Set|List)\[.* where /m),
  "a generic type": of("type", /^(?:pub )?type \w+\[/m),
  "members of a type": of("type|layout", /^(?:pub )?(?:type|layout) .*\{$/m),
  "a layout": of("layout"),
  "a layout that counts": of("layout", /\[(?:\w+, )?c\d+\]/),
  "`Float`": like(/\bFloat\b/),
  "`Decimal` or `Money`": like(/\b(?:Decimal|Money)\b/),
  "`Time`": like(/\bTime\b/),
  "`Date`": like(/\bDate\b/),
  "`Bytes`": like(/\bBytes\b/),
  "`Url`": like(/\bUrl\b/),
  "`Id`": like(/\bId\[/),
  "a sized integer": like(/\b[iu](?:8|16|32|64)\b/),
  "`Array`": like(/\bArray\[/),
  "`Set`": like(/\bSet\[/),
  "`Map`": like(/\bMap\[/),
  "`Atomic`": like(/\bAtomic\[/),
  "`@pii`": like(/@pii\b/),
  "a constant": of("const"),
  "a state": of("state"),
  "`@access` of a state": of("state", /^@access\(/m),
  "`@tenant`": like(/^@tenant\(/m),
  "a flow": of("flow"),
  "a flow that says who": of("flow", /, by: /),
  "a flow with a deadline": of("flow", /, after: /),
  "a `fn`": of("fn"),
  "a generic `fn`": of("fn", /^(?:pub )?fn \w+\[/m),
  "a `fn` with `@access`": of("fn", /^@access\(/m),
  "a rule": of("rule"),
  "a rule with `@access`": of("rule", /^@access\(/m),
  "a task": of("task"),
  "`@guard`": like(/^@guard\(/m),
  "`@pre`": like(/^@pre\(/m),
  "`@post`": like(/^@post\(/m),
  "`@cases`": like(/^@cases\(/m),
  "`@uses`": like(/^@uses\(/m),
  "`@fails`": like(/^@fails\(/m),
  "`@alloc`": like(/^@alloc\(/m),
  "`@memo`": like(/^@memo\b/m),
  "`@retry`": like(/^@retry\(/m),
  "`@idempotent`": like(/^@idempotent\b/m),
  "`@within`": like(/^@within\(/m),
  "`@assume`": like(/^@assume\(/m),
  "an event": of("event"),
  "`@on` an event": like(/^@on\((?!every)/m),
  "`@on` the clock": like(/^@on\(every/m),
  "a handler": of("handler"),
  "a body of a backend": like(/ = foreign \w+ "/),
  "a body of a machine": like(/ = machine \{/),
  "a parameter that is lent": like(/: mut /),
  "a default": of("fn|rule|task|event|type", /\(.*\w+: [^=()]+ = /),
  "a function in a local": like(/\blet \w+(?:: [^=]+)? = \(?\w+ => /),
  "a function as a value": like(/(?:\(|, |: )\(?[\w[\], ()]+ -> [\w[\], ()]+\)?[,)]/),
  "`while`": like(/^while /m),
  "`for`": like(/\bfor \w+ in /),
  "`match`": like(/\bmatch /),
  "`try_call`": like(/\btry_call\(/),
  "`race` or `all`": like(/(?<!\.)\b(?:race|all)\(/),
  "an event that is caused": like(/\.emit\(/),
  "`random`": like(/\brandom\./),
  "`now()`": like(/\bnow\(\)/),
  "`Id.fresh`": like(/\bId\.fresh\(/),
  "a law of values": (text) => of("law")(text) && !text.includes("Trace["),
  "a law of a run": (text) => of("law")(text) && text.split("Trace[").length === 2,
  "a law of two runs": (text) => of("law")(text) && text.split("Trace[").length > 2,
  "`eventually` or `within`": of("law", /\.(?:eventually|within)\(/),
  "`@given`": like(/^@given\(/m),
  "a test of values": of("test", /^test \w+\(/m),
  "a test": of("test", /^test \w+ = /m),
};
const NAMES = Object.keys(FORMS);

const NAMED = /^(?:pub )?(?:type|layout|state|const|fn|rule|task|event|handler|flow) (\w+)/m;
const isPair = (a: number, b: number): string => (a < b ? `${a} ${b}` : `${b} ${a}`);

/** The pairs of forms that meet in a program, and the single ones, each as its numbers. */
export function meetings(decls: string[]): Set<string> {
  const has = decls.map((text) => NAMES.flatMap((name, i) => (FORMS[name]?.(text) ? [i] : [])));
  const at = new Map(decls.flatMap((text, i) => (NAMED.exec(text)?.[1] ? [[NAMED.exec(text)?.[1] ?? "", i] as const] : [])));
  // What a sum or a layout holds is named by its variants alone.
  for (const [i, text] of decls.entries())
    if (/^(?:pub )?type \w+ = /m.test(text)) for (const [v] of text.matchAll(/\bV\d+\b/g)) at.set(v, i);
  const met = new Set<string>();
  for (const [i, text] of decls.entries()) {
    const own = has[i] ?? [];
    for (const a of own) {
      met.add(String(a));
      for (const b of own) if (a !== b) met.add(isPair(a, b));
    }
    for (const other of new Set([...text.matchAll(/\b\w+\b/g)].flatMap(([word]) => at.get(word) ?? [])))
      if (other !== i) for (const a of own) for (const b of has[other] ?? []) met.add(isPair(a, b));
  }
  return met;
}

/** In how many programs each two forms met, and of how many of these the prover was asked. */
export class Forms {
  private readonly programs = new Map<number, Set<string>>();

  drawn(program: number, decls: string[]): void {
    this.programs.set(program, meetings(decls));
  }

  /** `proved`: the programs of which the prover said something. One line for each form, then those it met and those it did not. */
  inWords(proved: Set<number>): string {
    const [all, asked] = [new Map<string, number>(), new Map<string, number>()];
    for (const [program, met] of this.programs)
      for (const key of met) {
        all.set(key, (all.get(key) ?? 0) + 1);
        if (proved.has(program)) asked.set(key, (asked.get(key) ?? 0) + 1);
      }
    const counted = (key: string): string => `${all.get(key) ?? 0}/${asked.get(key) ?? 0}`;
    const line = (name: string, i: number): string => {
      const pairs = NAMES.map((other, j) => ({ other, key: isPair(i, j) }));
      const met = pairs.filter(({ key }) => all.has(key)).map(({ other, key }) => `${other} ${counted(key)}`);
      const never = pairs.filter(({ key }) => !all.has(key)).map(({ other }) => other);
      return `${name}: ${counted(String(i))}\n  with ${met.join(", ")}\n  never with ${never.join(", ")}`;
    };
    return NAMES.map(line).join("\n");
  }
}
