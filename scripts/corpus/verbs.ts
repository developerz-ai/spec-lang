// What each verb that only looks at a program is asked of one: a question is a command line without its number of threads.

/** `threads`: the verb takes `--jobs`. */
export type Question = { args: string[]; threads: boolean };
export type Decl = { decl: string; kind: string };

const FEW = ["--runs", "20", "--traces", "40"];
const DIAGRAMS = ["class", "state", "sequence", "modules", "effects", "calls", "impact"];

const looks = (...args: string[]): Question => ({ args, threads: false });
const works = (...args: string[]): Question => ({ args, threads: true });

/** What `test` says of a program: its whole reply, with a digest of what each check saw. */
export const tested = (program: string, few: string[] = FEW): Question =>
  works("test", program, "--json", "--digests", "--no-mends", ...few);

/** The question whose answer the others are made of: what the program declares. */
export const declares = (program: string): Question => looks("view", program, "--json");

/** The rest, of a program that declares `decls` and has these `holes`. `changed` is a program that differs from it a little. */
export function questions(program: string, decls: Decl[], holes: string[], changed: string | undefined): Question[] {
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
    ...(changed === undefined ? [] : [works("diff", program, changed, "--json", ...FEW)]),
  ];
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
  // This one is a hang: with the change its two tasks start each other for ever, and no limit ends that in time.
  "src/golden/F-BLOCKED/two-runs-that-wait": ["diff"],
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
