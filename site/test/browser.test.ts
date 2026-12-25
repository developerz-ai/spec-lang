// The built pages in a real browser: what a visitor does in the first minute, with a pointer and with keys alone.

import { afterAll, afterEach, beforeAll, beforeEach, describe, expect, test } from "bun:test";
import { join } from "node:path";
import { EXAMPLES } from "../../play/src/page/examples.ts";
import { toFragment } from "../../play/src/page/share.ts";
import { serve } from "../scripts/serve.ts";
import { descendants, ended } from "./processes.ts";

const WIDTHS = [1440, 768, 390];
/** One page of each kind. */
const PAGES = [
  "",
  "learn/",
  "learn/two_cards",
  "play/",
  "docs/idea/",
  "docs/idea/01-language-card",
  "src/",
  "errors/",
  "errors/F-LAW",
  "nowhere",
];

/** Chrome starts for root, whom a bare container has alone, only without its sandbox. The pages are our own. */
const CHROME: Bun.WebView.Backend = process.getuid?.() === 0 ? { type: "chrome", argv: ["--no-sandbox"] } : "chrome";

let server: ReturnType<typeof serve>;
let view: Bun.WebView;

beforeAll(() => {
  server = serve();
});
// A view for each test: when a link has led to a page, Chrome changes the process behind it a little later, and a view
// loses what it is told in that moment.
beforeEach(async () => {
  view = new Bun.WebView({ backend: CHROME, width: 1440, height: 900 });
  // What a page says while it loads is kept from its first line on: errors, and whatever the policy of the page refused.
  await view.navigate("about:blank");
  await view.cdp("Page.enable");
  await view.cdp("Page.addScriptToEvaluateOnNewDocument", {
    source: `globalThis.wrong = [];
      addEventListener("error", (e) => wrong.push(String(e.message)));
      addEventListener("unhandledrejection", (e) => wrong.push(String(e.reason)));
      addEventListener("securitypolicyviolation", (e) => wrong.push(e.violatedDirective + " " + e.blockedURI));`,
  });
});
afterEach(() => view.close());
// Chrome is killed, and its helpers live a moment longer: the one for the network then writes its files once more.
afterAll(async () => {
  const helpers = descendants(process.pid);
  Bun.WebView.closeAll();
  server.stop(true);
  await ended(helpers, 30_000);
});

const run = <T>(script: string): Promise<T> => view.evaluate<T>(script);
const text = (selector: string) => run<string>(`document.querySelector(${JSON.stringify(selector)})?.textContent ?? ""`);
const press = (key: string) => view.press(key);

async function open(address: string, width = 1440): Promise<void> {
  await view.cdp("Emulation.setDeviceMetricsOverride", { width, height: 900, deviceScaleFactor: 1, mobile: width < 700 });
  // A page that differs only in its fragment is not loaded again.
  await view.navigate("about:blank");
  await view.navigate(`${server.url}spec-lang/${address}`);
}

/** Wait until an expression of the page is true. */
async function until(expression: string): Promise<void> {
  const end = Date.now() + 40_000;
  while (!(await run<boolean>(`Boolean(${expression})`))) {
    if (Date.now() > end) throw new Error(`never came true: ${expression}\nthe stage: ${await text("#stage")}`);
    await Bun.sleep(25);
  }
}

/** Press Enter on a link and wait until the page it leads to has loaded. */
async function follow(end: string): Promise<void> {
  await press("Enter").catch(wasCutOff);
  const there = `document.readyState === "complete" && location.href.endsWith(${JSON.stringify(end)})`;
  const limit = Date.now() + 40_000;
  while (!(await run<boolean>(there).catch(wasCutOff))) {
    if (Date.now() > limit) throw new Error(`never came to ${end}, but is at ${await run("location.href")}`);
    await Bun.sleep(25);
  }
}

/** What is asked of a page while it is being left has no answer, and Chrome says so in these words. */
function wasCutOff(error: Error): false {
  if (!error.message.includes("Inspected target navigated or closed")) throw error;
  return false;
}

const says = (selector: string, part: string) =>
  `document.querySelector(${JSON.stringify(selector)})?.textContent.includes(${JSON.stringify(part)})`;

describe("the front page", () => {
  test("lets its reader break the law, says when it broke, and takes the guard back", async () => {
    await open("");
    expect(await text("#stage h2")).toBe("Nothing broke it");
    // At once: whoever is faster than the interpreter arrives is answered when it is there.
    await run(`document.querySelector("#stage .loud").click()`);
    await until(says("#stage .verdict", "False after 2 calls."));
    // The law can break before the last test is known, and only then are they counted.
    await until(says("#measured", "still pass"));
    expect(await text("#measured")).toMatch(/^money_is_conserved broke [\d.]+ m?s after your edit\. 3 tests still pass\./);
    expect(await run("document.querySelectorAll('.on-broken').length")).toBe(1);
    expect(await text("#next")).toBe("Now mend it.");
    await until("document.querySelector('#stage .fixes button')");
    expect(await text("#stage .fixes button")).toBe("@guard(from != to else SamePerson), a new clause of ledger.transfer");
    await run(`document.querySelector("#stage .fixes button").click()`);
    await until(says("#measured", "Everything held"));
    expect(await run("[...document.querySelectorAll('.landed')].map((m) => m.className)")).toEqual(["landed on-broken", "landed on-held"]);
    expect(await text("#next")).toBe("Now change what you like.");
  });

  test("answers a press where there is one worker, and has nothing to say to a second one", async () => {
    await view.cdp("Page.addScriptToEvaluateOnNewDocument", {
      source: `Object.defineProperty(navigator, "hardwareConcurrency", { value: 2 });`,
    });
    await open("");
    await run(`[1, 2].forEach(() => document.querySelector("#stage .loud").click())`);
    await until(says("#stage .verdict", "False after 2 calls."));
    expect(await text("#said")).toBe("");
  });

  test("shows on a phone the whole run that broke the law, and the program below it", async () => {
    await open("", 390);
    await run(`document.querySelector("#stage .loud").click()`);
    await until("document.querySelector('#stage .trace')");
    const bottom = (selector: string) => run<number>(`document.querySelector("${selector}").getBoundingClientRect().bottom`);
    const board = await bottom(".live");
    expect(await bottom("#stage .trace")).toBeLessThanOrEqual(board);
    expect(await bottom(".live .editor")).toBeLessThanOrEqual(board);
  });

  test("can be read without scripts", async () => {
    await view.cdp("Emulation.setScriptExecutionDisabled", { value: true });
    try {
      await open("");
      const { root } = await view.cdp<{ root: { nodeId: number } }>("DOM.getDocument");
      const { outerHTML } = await view.cdp<{ outerHTML: string }>("DOM.getOuterHTML", root);
      expect(outerHTML).toContain("With scripts, this is live.");
      expect(outerHTML).toContain("False after 2 calls.");
    } finally {
      await view.cdp("Emulation.setScriptExecutionDisabled", { value: false });
    }
  });
});

test("a lesson runs what its reader types", async () => {
  await open("learn/cup_price");
  await run(`(() => {
    const input = document.querySelector("textarea");
    input.focus();
    const at = input.value.indexOf("2 -> 6") + "2 -> ".length;
    input.setSelectionRange(at, at + 1);
  })()`);
  await view.type("7");
  await until(says("#stage .verdict", "1 of 2 rows disagrees."));
  await press("Escape");
  expect(await run("document.activeElement.id")).toBe("stage");
});

describe("the licences of what the pages hold", () => {
  const holdsBoth = (text: string) => {
    expect(text).toContain("the standard library of Rust, with what it is built from");
    expect(text).toContain("Copyright 2020 The Recursive Project Authors");
    expect(text).toContain("SIL OPEN FONT LICENSE Version 1.1");
  };

  test.each(["", "play/", "learn/two_cards", "docs/idea/", "nowhere"])("are where the link of %j leads", async (address) => {
    await open(address);
    const link = await run<string>(`[...document.links].find((a) => a.href.endsWith("/LICENSES.txt"))?.href ?? ""`);
    holdsBoth(await (await fetch(link)).text());
  });

  test("open in the playground that somebody was sent as a file, and take the keys while they are open", async () => {
    await view.navigate(`file://${join(import.meta.dir, "../../play/dist/index.html")}#leap`);
    await run(`document.querySelector("#licenses").click()`);
    await until("document.querySelector('dialog[open] pre')");
    holdsBoth(await text("dialog pre"));
    await press("1");
    expect(await run("location.hash")).toBe("#leap");
    await press("Escape");
    await until("!document.querySelector('dialog')");
    await press("1");
    expect(await run("location.hash")).toBe("#ledger");
  });
});

describe("the playground", () => {
  test("opens a program that a link carries", async () => {
    await open(`play/${await toFragment([{ path: "m.slg", text: "@cases(1 -> 3)\nfn f(n: Int) -> Int = n + 1;\n" }])}`);
    await until(says("#stage .verdict", "1 of 1 row disagrees."));
    expect(await text("#prompt")).toStartWith("A program from a link.");
  });

  test("opens a lesson by its number, and is driven by keys alone", async () => {
    await open("play/#lesson-9");
    await until(says("#stage .verdict", "False after 2 calls."));
    await press("ArrowRight");
    expect(await text(".trace [aria-pressed='true'] .what")).toContain("cards[to]");
    await press("2");
    expect(await run("location.hash")).toBe(`#${EXAMPLES[1]?.id}`);
    await until(says("#stage h2", "Nothing broke it"));
    await press("b");
    await until(says("#stage .broken", "Caught by money_is_conserved"));
    const first = await text("#stage .broken p");
    await press("b");
    await until(
      `${says("#stage .broken", "Caught by")} && document.querySelector("#stage .broken p").textContent !== ${JSON.stringify(first)}`,
    );
    await press("u");
    await until(says("#stage h2", "Nothing broke it"));
  });
});

test.each(["light", "dark"])("the bar of a phone has the name, the search and the theme in one row, %s", async (value) => {
  await view.cdp("Emulation.setEmulatedMedia", { features: [{ name: "prefers-color-scheme", value }] });
  await open("docs/", 360);
  const middles = await run<number[]>(`[".bar .name", ".find", "#theme"].map((s) => {
    const { top, bottom } = document.querySelector(s).getBoundingClientRect();
    return Math.round((top + bottom) / 2);
  })`);
  expect(Math.max(...middles) - Math.min(...middles)).toBeLessThan(6);
});

test("the search leads to a message by its code", async () => {
  await open("docs/");
  await press("/");
  await view.type("F-LAW");
  await until("document.querySelector('#found [aria-selected=\"true\"] a')");
  await follow("/spec-lang/errors/F-LAW");
});

test("the search leads whoever wants to install it to how that is done", async () => {
  await open("docs/idea/");
  await press("/");
  await view.type("install");
  await until("document.querySelector('#found [aria-selected=\"true\"] a')");
  await follow("/spec-lang/#install");
});

test.each(PAGES)("%j fits every width, and nothing in it goes wrong", async (address) => {
  for (const width of WIDTHS) {
    await open(address, width);
    const over = await run<number>("document.documentElement.scrollWidth - document.documentElement.clientWidth");
    expect({ width, over, wrong: await run<string[]>("wrong") }).toEqual({ width, over: 0, wrong: [] });
  }
});
