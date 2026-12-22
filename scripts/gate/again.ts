// The one command that repeats a failure, as narrow as the log of the leg allows.

/** `FAIL [   0.1s] (3/9) spec-lang-cli::edit a_test`, as nextest says it; the crate, then the test. */
const TEST = /^\s*(?:FAIL|TIMEOUT|SIG[A-Z]+|ABORT) \[[^\]]*\] (?:\(\s*\d+\/\d+\) )?spec-lang-([a-z-]+)(?:::\S+)? (\S+)$/m;
/** `f02-sums, cpp:`, as the judge starts what is wrong with a program on a side. */
const PROGRAM = /^([a-z0-9-]+), (rust|ts|ruby|cpp|lir):$/m;

export function again(leg: string, command: string, log: string): string {
  const test = TEST.exec(log);
  if (test) return `bin/test ${test[1]} ${test[2]}`;
  const program = PROGRAM.exec(log);
  if (program) return `src/bin/corpus ${program[1]}${program[2] === "lir" ? "" : ` --target ${program[2]}`}`;
  // A command that needs nothing from the gate says more than the leg it is in.
  return /[$"']/.test(command) ? `bin/check ${leg}` : command;
}
