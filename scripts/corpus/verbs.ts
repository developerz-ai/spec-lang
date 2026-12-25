// What each verb is asked of a program without changing it: a question is a command line without its number of threads.

/** `threads`: the verb takes `--jobs`. `end`: only the end of its text is compared ([`theEnd`]). */
export type Question = { args: string[]; threads: boolean; end?: true };
export type Decl = { decl: string; kind: string; form?: string };
/** What stands beside a program for the verbs that need more than one: a program that differs from it a little, the same in a
 * repository of git whose last commit is the program, and a log of calls. Each only where it can be made. */
export type Beside = { changed?: string; repository?: string; log?: string };

const FEW = ["--runs", "20", "--traces", "40"];
const DIAGRAMS = ["class", "state", "sequence", "modules", "effects", "calls", "impact"];

const looks = (...args: string[]): Question => ({ args, threads: false });
const works = (...args: string[]): Question => ({ args, threads: true });

/** What `test` says of a program: its whole reply, with a digest of what each check saw. */
export const tested = (program: string, few: string[] = FEW): Question =>
  works("test", program, "--json", "--digests", "--no-mends", ...few);

/** The question whose answer the others are made of: what the program declares. */
export const declares = (program: string): Question => looks("view", program, "--json");

/** The declaration in full: `edit` is asked to put another one in its place. */
export const written = (program: string, decl: string): Question => looks("view", program, decl, "--json");

/** The rest, of a program that declares `decls` and has these `holes`. `other` is one of its declarations, a little changed. */
export function questions(
  program: string,
  decls: Decl[],
  holes: string[],
  { changed, repository, log }: Beside,
  other?: { decl: string; source: string },
): Question[] {
  const tries = (...args: string[]) => works("edit", program, ...args, "--dry-run", "--json", ...FEW);
  const modules = [...new Set(decls.map((d) => d.decl.slice(0, d.decl.lastIndexOf("."))))].sort();
  const called = decls.filter((d) => d.kind === "fn" || d.kind === "rule").map((d) => d.decl);
  return [
    looks("view", program, "--as", "pseudo"),
    ...DIAGRAMS.map((kind) => looks("view", program, "--as", "diagram", "--kind", kind)),
    looks("lir", program, "--json"),
    works("lir", program, "--eval", "--json", "--digests", ...FEW),
    works("test", program, "--json", ...FEW),
    works("test", program, "--json", "--coverage", "--no-mends", ...FEW),
    works("test", program, "--json", "--mutate", "--no-mends", "--runs", "10", "--traces", "10"),
    works("laws", program, "--json", ...FEW),
    works("ask", program, "--json", ...FEW),
    works("prove", program, "--json", "--all", "--check"),
    ...(modules.length === 0 ? [] : [works("story", program, ...modules, "--json", ...FEW)]),
    ...called.map((name) => works("edges", program, name, "--json", ...FEW)),
    ...holes.map((name) => works("fill", program, name, "--json")),
    { ...works("test", program, ...FEW), end: true },
    ...called.slice(0, 1).map((name) => tries("--rename", name, "--to", `${name.slice(name.lastIndexOf(".") + 1)}_too`)),
    ...(other === undefined ? [] : [tries("--replace", other.decl, "--with", other.source)]),
    ...(changed === undefined ? [] : [works("diff", program, changed, "--json", ...FEW)]),
    ...(repository === undefined ? [] : [works("land", "HEAD", repository, "--json", ...FEW)]),
    ...(log === undefined ? [] : [looks("retrace", log, program, "--json")]),
  ];
}

/**
 * The end of what `test` says to a person: what mends the first red checks, the verdict and the counts, without how long it
 * took. The checks before it are said as they end, which is another order each time. All of it where nothing was tested.
 */
export function theEnd(text: string): string {
  const at = /^(mends$|test {2,}\w)/m.exec(text)?.index ?? 0;
  return text.slice(at).replace(/ in \d+\.\d+s\b/g, "");
}

/** A value of a parameter as a log has it; `undefined` for a type that this does not know. */
function value(type: string): unknown {
  const bound = /^(-?\d+)\.\.[=<]?-?\d+$/.exec(type);
  if (bound !== null) return Number(bound[1]);
  return { Int: 1, Text: "a", Bool: true }[type];
}

/**
 * A log of calls for `retrace`: every rule whose arguments are easily made, three times over, each said to have replied with
 * nothing. Where a rule does reply something the app was wrong, and `retrace` looks for the test that says so.
 */
export function calls(decls: Decl[]): string | undefined {
  const lines = decls.flatMap(({ decl, kind, form = "" }) => {
    const params = /^\w+\(([^()]*)\)/.exec(form)?.[1];
    if (kind !== "rule" || params === undefined) return [];
    const args = params.split(", ").filter((p) => p !== "" && !p.includes(" = "));
    const values = args.map((p) => [p.slice(0, p.indexOf(":")), value(p.slice(p.indexOf(":") + 2))] as const);
    return values.some(([, v]) => v === undefined) ? [] : [{ rule: decl, args: Object.fromEntries(values), ok: null }];
  });
  const all = [lines, lines, lines].flat().map((line, i) => JSON.stringify({ ...line, at: String((i + 1) * 1_000_000) }));
  return all.length === 0 ? undefined : `${all.join("\n")}\n`;
}

/**
 * What nobody asks, by program: the verb, and the option that makes it another question. Each took more than 60 s of
 * processor time on a runner. Any other that gets no answer in time makes src/bin/same red, so a new line here is a
 * decision: why it takes so long, and that it is no hang.
 */
export const LEFT_OUT: Record<string, string[]> = {
  "pocs/chess/src": ["ask", "prove", "test --mutate"],
  "pocs/consensus/src": ["ask"],
  "pocs/drone/src": ["ask", "test --mutate"],
  "pocs/platformer/src": ["ask", "laws"],
  "pocs/sheet/src": ["ask", "prove", "test --mutate"],
  "pocs/together/src": ["ask", "prove", "test --mutate"],
  // These two are hangs: what is copied is not paid for in evaluation steps, so no limit ends them in time. With the change
  // the two tasks start each other for ever, and a loop goes on for ever that adds to a list behind a `mut` parameter.
  "src/golden/F-BLOCKED/two-runs-that-wait": ["diff", "land"],
  "src/corpus/machine-lent": ["edit --replace", "land"],
};

/** `questions` of this program without those left out. A line of the list that names none of them is an error. */
export function asked(program: string, questions: Question[], leftOut = LEFT_OUT): Question[] {
  const out = new Set<Question>();
  for (const line of leftOut[program] ?? []) {
    const [verb, ...options] = line.split(" ");
    const of = questions.filter(({ args }) => args[0] === verb && options.every((o) => args.includes(o)));
    if (of.length === 0) throw new Error(`LEFT_OUT has \`${line}\` for ${program}, which nobody asks`);
    for (const question of of) out.add(question);
  }
  return questions.filter((q) => !out.has(q));
}

/** The first small change that a source allows: one bound, sign or number another. Whether it checks, `diff` says. */
export function changed(source: string): string | undefined {
  const body = /^(?!\s*\/\/)(?=.*(<=|\+ 1\b|\b2\b))(.*)$/m.exec(source);
  if (body === null) return undefined;
  const line = body[0].replace(/<=|\+ 1\b|\b2\b/, (was) => (was === "<=" ? "<" : was === "2" ? "3" : "- 1"));
  return source.slice(0, body.index) + line + source.slice(body.index + body[0].length);
}
