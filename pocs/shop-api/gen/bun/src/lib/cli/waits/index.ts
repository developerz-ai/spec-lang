// The `cli` library's runtime for TypeScript (libs/cli/real/ts): what `use cli;` adds to an app in which something
// waits.

import type * as rt from "../../../runtime/index.ts";
import { Out } from "../out.ts";
import { main } from "./main.ts";

export const cli = <W extends rt.Machine>(waits: rt.Waits<W>): rt.Library => ({
  name: "cli",
  handlers: { out: () => new Out() },
  main: main(waits as unknown as rt.Waits<rt.Machine>),
});
