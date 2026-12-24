// Starts the playground as one file: what the link asks for first, then the interpreter, whose answers fill the stage.

import { carried } from "../engine/start.ts";
import { find } from "./dom.ts";
import { openPlayground } from "./page.ts";

/** The worker's script, put in by scripts/build.ts. */
declare const WORKER: string;

await openPlayground(() => carried(find("#engine").textContent.trim(), WORKER));
