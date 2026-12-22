// Asks `spec-lang test --find` of each published algorithm in rivals/ whether random histories break it, and prints the
// first found: convergence, and definition 4 (1) and (2) of the Fugue paper (arXiv:2305.00583).
//
//   bun scripts/rivals.ts [traces]     1000 traces of 25 steps each, when no number is given
import { ROOT, toolchain } from "./slg.ts";

const slg = toolchain();
const traces = process.argv[2] ?? "1000";

const ALGORITHMS = ["Rga", "Kleppmann2019", "Yjs", "Fugue", "FugueMax"];
const QUESTIONS = { agree: "two texts of the same letters", onward: "typed onward and torn", backward: "typed backward and torn" };

type Found = { result: { found: boolean; run?: { start: { reached: string[] | string }; trace: string[] } } };

for (const how of ALGORITHMS) {
  for (const [law, words] of Object.entries(QUESTIONS)) {
    const question = `${how} in t.states.last.rooms and not ${law}(t.states.last.rooms[${how}])`;
    const { stdout, stderr } = Bun.spawnSync(
      [slg, "test", "rivals", "--find", question, "--in", "rivals", "--traces", traces, "--steps", "25", "--json"],
      { cwd: ROOT },
    );
    if (stdout.length === 0) throw new Error(stderr.toString());
    const { found, run } = (JSON.parse(stdout.toString()) as Found).result;
    if (!found || !run) {
      console.log(`${how}, ${words}: none in ${traces} traces`);
      continue;
    }
    const { reached } = run.start;
    const calls = Array.isArray(reached) ? [...reached, ...run.trace] : ["(from a drawn world)", ...run.trace];
    console.log(`${how}, ${words}:\n${calls.map((call) => `    ${call.replace(/;$/, "")}`).join("\n")}`);
  }
}
