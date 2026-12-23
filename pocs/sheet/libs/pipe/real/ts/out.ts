// The `pipe` library's runtime for TypeScript (libs/pipe/real/ts): the `out` handler. What a rule writes waits here
// until the rule commits; a refused rule takes it back with its writes.

import * as rt from "../../runtime/index.ts";

export class Out implements rt.Handler {
  private written: readonly string[] = [];

  write(text: string): null {
    this.written = [...this.written, text];
    return null;
  }

  /** Read by tests only; an app has none. */
  text(): string {
    return rt.stop("E-UNSUPPORTED", "`out.text` is read by tests only");
  }

  /** Everything written so far. */
  all(): string {
    return this.written.join("");
  }

  save(): unknown {
    return this.written;
  }

  restore(saved: unknown): void {
    this.written = saved as readonly string[];
  }
}
