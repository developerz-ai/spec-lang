// Starts the page: what the link asks for first, then the interpreter, whose answers fill the stage.

import { Checker } from "../engine/checker.ts";
import { startPool } from "../engine/start.ts";
import { find } from "./dom.ts";
import { Page } from "./page.ts";
import { startTheme } from "./theme.ts";

/** The worker's script, put in by scripts/build.ts. */
declare const ENGINE_SCRIPT: string;

startTheme();
const page = new Page();
await page.arrive();
try {
  page.run(new Checker(await startPool(find("#engine").textContent.trim(), ENGINE_SCRIPT)));
} catch (error) {
  page.fail(`This page needs WebAssembly, Web Workers and DecompressionStream. ${error}`);
}
