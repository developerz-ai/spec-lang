// What failed, by name, in the log of a red leg, and the one command that repeats it.

/** `FAIL [   0.1s] (3/9) spec-lang-cli::edit a_test`, as nextest says it; the crate with the test's binary, then the test. */
const TEST = /^\s*(?:TRY \d+ )?(?:FAIL|TIMEOUT|SIG[A-Z]+|ABORT|LEAK-FAIL) \[[^\]]*\] (?:\([^)]*\) )?spec-lang-([a-z-]+)(::\S+)? (\S+)$/gm;
/** `f02-sums, cpp:`, as the judge starts what is wrong with a program on a side; engine and index are held to the program itself. */
const PROGRAM = /^([a-z0-9-]+)(?:, (rust|ts|ruby|cpp|lir):|: (the engine|the index) is not as the program says)$/gm;
/** `(fail) a group > a test [1.2ms]`, as bun says it. */
const BUN = /^\(fail\) (.+?)(?: \[[\d.]+ms\])?$/gm;

/** Whether a line says something: not what a build or a test run says while nothing is wrong. */
export const tells = (line: string): boolean => !/^\s*(PASS|SLOW|Compiling|Checking|Downloaded|Downloading|Finished|Fresh)\b/.test(line);

/** The tests and programs that failed; none when the log names none. */
export function failures(log: string): string[] {
  const second = secondTry(log);
  const found = [
    ...[...log.matchAll(TEST)].map(([, crate, binary = "", test]) => `${crate}${binary} ${test}`),
    ...[...log.matchAll(PROGRAM)].map(([, program, side, own]) => `${program} on ${side ?? own}`),
    ...[...log.matchAll(BUN)].map(([, test = ""]) => test),
  ];
  return [...new Set(found)].filter((name) => !second.includes(name)).sort();
}

/** What is red in a leg, a line each, as the queue tells it and remembers it. */
export const redIn = ({ leg, failed }: { leg: string; failed: string[] }): string[] =>
  failed.length > 0 ? failed.map((f) => `${leg}: ${f}`) : [leg];

/** Tests that were red and then green, where nextest was told to try again (NEXTEST_RETRIES). */
const secondTry = (log: string): string[] => [
  ...new Set([...log.matchAll(/^\s*FLAKY \S+ \[[^\]]*\] (?:\([^)]*\) )?spec-lang-(.+)$/gm)].map(([, test = ""]) => test)),
];

/** The same, each with what its first try was: a limit of time says another thing than a failure. */
export const triedTwice = (log: string): string[] => {
  const first = new Map(
    [...log.matchAll(/^\s*TRY 1 (\S+) \[ *([\d.]+s)\] (?:\([^)]*\) )?spec-lang-(.+)$/gm)].map(([, how, after, test = ""]) => [
      test,
      `${how} after ${after}`,
    ]),
  );
  return secondTry(log).map((test) => `${test} (${first.get(test) ?? "red"})`);
};

export function again(leg: string, command: string, log: string): string {
  const second = secondTry(log);
  const test = [...log.matchAll(TEST)].find(([, crate, binary = "", name]) => !second.includes(`${crate}${binary} ${name}`));
  if (test) return `bin/test ${test[1]} ${test[3]}`;
  const [program] = log.matchAll(PROGRAM);
  if (program?.[3] === "the index") return `src/bin/corpus --index ${program[1]}`;
  if (program) return `src/bin/corpus ${program[1]}${program[2] === undefined || program[2] === "lir" ? "" : ` --target ${program[2]}`}`;
  // A command that needs nothing from the gate says more than the leg it is in.
  return /[$"']/.test(command) ? `bin/check ${leg}` : command;
}

/** What runs here what a job of CI ran: its name is its legs. The first job may have run some itself, and says which. */
export const gateOf = (job: string): string => ({ scope: "bin/check", toolchain: "bin/toolchain" })[job] ?? `bin/check ${job}`;
