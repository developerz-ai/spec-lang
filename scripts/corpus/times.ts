// Where the time of a run goes, by side and phase: `--times`.
import type { Cost } from "./process.ts";

export type Phase = "print" | "build" | "run";
type Row = { side: string; phase: Phase; program?: string; cost: Cost };

const PHASES: Phase[] = ["print", "build", "run"];
const LONGEST = 5;

export class Times {
  private readonly rows: Row[] = [];

  add(side: string, phase: Phase, cost: Cost, program?: string): void {
    this.rows.push({ side, phase, program, cost });
  }

  /** CPU seconds a program's runs took on a side, when it ran. */
  runs(side: string): Map<string, number> {
    const out = new Map<string, number>();
    for (const r of this.rows)
      if (r.side === side && r.phase === "run" && r.program !== undefined) out.set(r.program, (out.get(r.program) ?? 0) + r.cost.cpu);
    return out;
  }

  /** CPU seconds per side and phase, then each side's most expensive runs. */
  report(sides: string[], wall: number): string {
    const sum = (side: string, phase: Phase) =>
      this.rows.filter((r) => r.side === side && r.phase === phase).reduce((n, r) => n + r.cost.cpu, 0);
    const width = Math.max(...sides.map((s) => s.length));
    const cell = (n: number) => n.toFixed(1).padStart(7);
    const lines = [`${"".padEnd(width)}  ${PHASES.map((p) => p.padStart(7)).join("")}  longest runs`];
    for (const side of sides) {
      const longest = [...this.runs(side)].sort((a, b) => b[1] - a[1]).slice(0, LONGEST);
      const named = longest.map(([program, cpu]) => `${program} ${cpu.toFixed(1)}`).join(", ");
      lines.push(`${side.padEnd(width)}  ${PHASES.map((p) => cell(sum(side, p))).join("")}  ${named}`);
    }
    const total = this.rows.reduce((n, r) => n + r.cost.cpu, 0);
    return `${lines.join("\n")}\nCPU seconds; ${total.toFixed(1)} of them in ${wall.toFixed(1)} s`;
  }
}
