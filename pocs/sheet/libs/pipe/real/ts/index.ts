// The `pipe` library's runtime for TypeScript (libs/pipe/real/ts): what `use pipe;` adds to an app.

import type * as rt from "../../runtime/index.ts";
import { main } from "./main.ts";
import { Out } from "./out.ts";

export const pipe: rt.Library = {
  name: "pipe",
  handlers: { out: () => new Out() },
  main,
};
