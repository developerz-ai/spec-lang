// What failed, by name, in the log of a red leg, and the one command that repeats it.

/** `FAIL [   0.1s] (3/9) spec-lang-cli::edit a_test`, as nextest says it; the crate with the test's binary, then the test. */
const TEST = /^\s*(?:FAIL|TIMEOUT|SIG[A-Z]+|ABORT|LEAK-FAIL) \[[^\]]*\] (?:\(\s*\d+\/\d+\) )?spec-lang-([a-z-]+)(::\S+)? (\S+)$/gm;
/** `f02-sums, cpp:`, as the judge starts what is wrong with a program on a side. */
const PROGRAM = /^([a-z0-9-]+), (rust|ts|ruby|cpp|lir):$/gm;
/** `(fail) a group > a test [1.2ms]`, as bun says it. */
const BUN = /^\(fail\) (.+?)(?: \[[\d.]+ms\])?$/gm;

/** The tests and programs that failed; none when the log names none. */
export function failures(log: string): string[] {
  const found = [
    ...[...log.matchAll(TEST)].map(([, crate, binary = "", test]) => `${crate}${binary} ${test}`),
    ...[...log.matchAll(PROGRAM)].map(([, program, side]) => `${program} on ${side}`),
    ...[...log.matchAll(BUN)].map(([, test = ""]) => test),
  ];
  return [...new Set(found)].sort();
}

/** Tests that were red and then green, where nextest was told to try again (NEXTEST_RETRIES). */
export const secondTry = (log: string): string[] => [
  ...new Set([...log.matchAll(/^\s*FLAKY \S+ \[[^\]]*\] (?:\(\s*\d+\/\d+\) )?spec-lang-(.+)$/gm)].map(([, test = ""]) => test)),
];

export function again(leg: string, command: string, log: string): string {
  const [test] = log.matchAll(TEST);
  if (test) return `bin/test ${test[1]} ${test[3]}`;
  const [program] = log.matchAll(PROGRAM);
  if (program) return `src/bin/corpus ${program[1]}${program[2] === "lir" ? "" : ` --target ${program[2]}`}`;
  // A command that needs nothing from the gate says more than the leg it is in.
  return /[$"']/.test(command) ? `bin/check ${leg}` : command;
}
