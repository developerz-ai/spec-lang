// What the interpreter says of a program, asked while the site is built: the same WebAssembly that the pages run.

import { readdir, rm } from "node:fs/promises";
import { join } from "node:path";
import { Interpreter } from "../../play/src/engine/interpreter.ts";
import type { Check, Diagnostic, Opened, Ran, Source } from "../../play/src/engine/protocol.ts";

/** `ran`: of each unit, in the order of `opened.units`. */
export type Judged = { opened: Opened; ran: Ran[] };

/** `runs`: loads, and every check passes. `red`: loads, and the checks of these names do not. `wrong`: does not load, for
 * the mistake it is there to show. `refused`: the toolchain does not run a form of it. `part`: it needs what is not in it. */
export type Verdict =
  | { is: "runs"; checks: number }
  | { is: "red"; broken: string[] }
  | { is: "wrong"; code: string; why: string }
  | { is: "refused"; why: string }
  | { is: "part"; why: string };

/** What earlier builds were told, in a folder for the interpreter: the same question to the same one has the same answer. */
const KEPT = join(import.meta.dir, "../tmp/judged");

const hash = (content: string | Uint8Array): string => new Bun.CryptoHasher("sha256").update(content).digest("hex").slice(0, 20);

export class Judge {
  #module: WebAssembly.Module;
  #interpreter: Interpreter;
  #kept: string;

  private constructor(module: WebAssembly.Module, interpreter: Interpreter, kept: string) {
    this.#module = module;
    this.#interpreter = interpreter;
    this.#kept = kept;
  }

  static async start(wasm: Uint8Array<ArrayBuffer>): Promise<Judge> {
    const module = await WebAssembly.compile(wasm);
    const own = hash(wasm);
    for (const other of await readdir(KEPT).catch(() => [])) if (other !== own) await rm(join(KEPT, other), { recursive: true });
    return new Judge(module, await Interpreter.start(module), join(KEPT, own));
  }

  async judge(files: Source[]): Promise<Judged> {
    const kept = Bun.file(join(this.#kept, `${hash(JSON.stringify(files))}.json`));
    if (await kept.exists()) return kept.json();
    const judged = await this.#ask(files);
    await Bun.write(kept, JSON.stringify(judged));
    return judged;
  }

  /** Every check of a program, as `spec-lang test` runs them. */
  async #ask(files: Source[]): Promise<Judged> {
    try {
      const opened = this.#interpreter.open(files);
      const ran = opened.stage === "ready" ? opened.units.map((_, unit) => this.#interpreter.run(unit)) : [];
      return { opened, ran };
    } catch (error) {
      // It trapped, and is of no more use.
      this.#interpreter = await Interpreter.start(this.#module);
      throw new Error(`the interpreter stopped on ${files.map((f) => f.path).join(", ")}: ${error}`);
    }
  }
}

export const checksOf = ({ ran }: Judged): Check[] => ran.flatMap((r) => r.checks);

/** `shows`: the codes of the mistakes that the program is there to show. */
export function verdictOf(judged: Judged, shows: string[] = []): Verdict {
  const { opened } = judged;
  const checks = checksOf(judged);
  if (opened.stage === "ready") {
    const broken = opened.units.filter((_, i) => judged.ran[i]?.checks.some((c) => c.status !== "pass")).map((u) => u.name);
    return broken.length === 0 ? { is: "runs", checks: checks.length } : { is: "red", broken };
  }
  const errors = opened.diagnostics.filter((d) => d.severity === "error");
  const shown = errors.find((d) => shows.includes(d.code));
  if (shown) return { is: "wrong", code: shown.code, why: shown.message };
  const refused = errors.find((d) => d.code === "E-UNSUPPORTED");
  if (refused) return { is: "refused", why: refused.message };
  return { is: "part", why: errors[0]?.message ?? "" };
}

/** Everything a judged program was told. */
export const diagnosticsOf = (judged: Judged): Diagnostic[] => [
  ...judged.opened.diagnostics,
  ...checksOf(judged).flatMap((c) => c.diagnostic ?? []),
];
