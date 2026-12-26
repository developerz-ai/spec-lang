// The evidence that `prove` keeps beside a program, while the program is changed: `prove --check` refuses it when `prove` would
// write another one and only then, and what `prove` writes over an older one is what it writes where there is none.
import { existsSync, mkdirSync, readFileSync, rmSync } from "node:fs";
import { join } from "node:path";
import { type Diagnostic, replyOf } from "../../corpus/reply.ts";
import { type Finding, problem } from "../sides.ts";
import type { Files } from "./draw.ts";
import { type Env, filesIn, put, run } from "./ways.ts";

const FILE = "spec-lang.ledger";
const LITTLE = ["--budget", "60", "--runs", "10", "--jobs", "1", "--json"];

export class Evidence {
  /** `side`: the side of its findings. `dir`: a folder of its own, which has the program and what was proven of it. */
  constructor(
    private readonly env: Env,
    private readonly dir: string,
    private readonly side: string,
  ) {
    mkdirSync(dir, { recursive: true });
  }

  /** `keeps`: whether there is a ledger to keep. Of a program in which something is refuted there is none. */
  private async prove(more: string[]): Promise<{ codes: string[]; keeps: boolean; died?: string }> {
    const ran = await run(this.env, ["prove", this.dir, ...LITTLE, ...more]);
    const reply = replyOf(ran.out);
    if (reply === undefined) return { codes: [], keeps: false, died: `${ran.code}: ${ran.err || ran.out}` };
    return { codes: reply.diagnostics.map((d: Diagnostic) => d.code), keeps: (reply.result as { ledger?: string | null }).ledger !== null };
  }

  private kept(): string {
    const path = join(this.dir, FILE);
    return existsSync(path) ? readFileSync(path, "utf8") : "";
  }

  /** What is wrong with it now that the program is `files`. */
  async fits(files: Files): Promise<Finding | undefined> {
    for (const path of filesIn(this.dir).keys()) if (path !== FILE && !files.has(path)) rmSync(join(this.dir, path));
    put(this.dir, files);
    const before = this.kept();
    const asked = await this.prove(["--check"]);
    const wrote = await this.prove([]);
    const died = asked.died ?? wrote.died;
    if (died !== undefined) return problem(this.side, "prove gives no answer", died);
    const now = this.kept();
    const refused = asked.codes.includes("E-LEDGER");
    if (refused !== (before !== now)) {
      const kind = refused ? "prove --check refuses what prove leaves as it is" : "prove --check takes what prove writes anew";
      return problem(this.side, kind, `before\n${before}\nnow\n${now}`);
    }
    if ((await this.prove(["--check"])).codes.includes("E-LEDGER"))
      return problem(this.side, "prove --check refuses what prove has just written", now);
    if (!wrote.keeps) return undefined;
    if (now !== "") rmSync(join(this.dir, FILE));
    await this.prove([]);
    const fresh = this.kept();
    const said = `over an older one\n${now}\nwhere there was none\n${fresh}`;
    return fresh === now ? undefined : problem(this.side, "prove writes another ledger over an older one", said);
  }
}
