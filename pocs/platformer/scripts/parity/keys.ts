// Press keys in the window of every backend and say which buttons the game saw. Usage: parity/README.md.

import { asked } from "../../../../scripts/lib/asked.ts";
import { type Backend, backends, baseEnv, ROOT } from "../lib/backends.ts";
import { type Key, Keyboard } from "../lib/keyboard.ts";
import { type Button, buttonsOf, named } from "../lib/pad.ts";
import { startDisplay } from "./display.ts";

const BUTTONS: Record<Exclude<Key, "Escape">, Button> = {
  Left: "left",
  a: "left",
  Right: "right",
  d: "right",
  Up: "forward",
  w: "forward",
  Down: "back",
  s: "back",
  space: "jump",
};
type PadKey = keyof typeof BUTTONS;

const ALONE = Object.keys(BUTTONS) as PadKey[];
/** Every key once more beside another: two ways at once, a way and a jump, and both keys of one button. */
const TOGETHER: PadKey[][] = [
  ["Up", "Right"],
  ["w", "a"],
  ["Down", "d"],
  ["s", "Left"],
  ["Right", "space"],
  ["Left", "a"],
];

/** How long the keys are held, in ms. A slow machine may draw no frame in the first; what did move is judged at once. */
const HOLDS = [250, 1_000, 4_000];
/** Until a window has opened and played its first tick, or closed after Esc. */
const PATIENCE = 60_000;

/** What a run of `play` prints while these keys are held for so long. */
async function played(b: Backend, display: string, keyboard: Keyboard, keys: PadKey[], ms: number): Promise<string> {
  const game = Bun.spawn([b.exe, "play"], { cwd: ROOT, env: baseEnv(display), stdin: "ignore", stdout: "pipe", stderr: "pipe" });
  const late = setTimeout(() => game.kill(), PATIENCE);
  const wrong = new Response(game.stderr).text();
  let printed = "";
  let held = false;
  const decoder = new TextDecoder();
  for await (const bytes of game.stdout) {
    printed += decoder.decode(bytes, { stream: true });
    if (held || !printed.includes(" land\n")) continue;
    held = true;
    keyboard.hold(...keys);
    await Bun.sleep(ms);
    // Before the keys go up, or a slow game would have time to stand still again.
    keyboard.hold("Escape");
  }
  const code = await game.exited;
  clearTimeout(late);
  keyboard.release(...keys, "Escape");
  if (code !== 0) throw new Error(`play ended with ${code}: ${(await wrong).trim() || printed.trim() || "nothing said"}`);
  return printed;
}

/** What is wrong with these keys, or undefined. */
async function wrongOf(b: Backend, display: string, keyboard: Keyboard, keys: PadKey[]): Promise<string | undefined> {
  const wanted = named(keys.map((k) => BUTTONS[k]));
  let seen: Button[] = [];
  for (const ms of HOLDS) {
    const buttons = buttonsOf(await played(b, display, keyboard, keys, ms));
    if (buttons === undefined) return "the game did not say where it ended";
    seen = buttons;
    if (seen.length > 0) break;
  }
  return named(seen) === wanted ? undefined : `the game saw ${named(seen)}, not ${wanted}`;
}

/** Each backend has an X server of its own: a key goes to one window. */
async function judge(b: Backend): Promise<string[]> {
  const display = await startDisplay();
  const failures: string[] = [];
  try {
    const keyboard = new Keyboard(display.name);
    const all = [...ALONE.map((k) => [k]), ...TOGETHER];
    for (const keys of all) {
      const wrong = await wrongOf(b, display.name, keyboard, keys).catch((e: Error) => e.message);
      if (wrong !== undefined) failures.push(`${b.name}: ${keys.join(" and ")}: ${wrong}`);
    }
    keyboard.close();
    console.log(`${b.name.padEnd(8)} ${all.length - failures.length}/${all.length} keys and pairs`);
  } finally {
    display.stop();
  }
  return failures;
}

const list = backends(process.argv.slice(2));
const failures = (await Promise.all(list.map(judge))).flat();
for (const f of failures) console.error(`FAIL ${f}`);
asked(list.length * (ALONE.length + TOGETHER.length), "keys and pairs");
process.exit(failures.length === 0 ? 0 : 1);
