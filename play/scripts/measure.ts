// How long the built page takes to answer an edit, as play/README.md says it: `bun play/scripts/measure.ts`, after
// play/bin/build. The page measures itself, from the editor's `input` event on; this types, and counts.

import { availableParallelism, loadavg } from "node:os";
import { ROOT } from "./parts.ts";

const EDITS = 40;
/** Between two edits, so that what the last one started is over: todo has five files and more to ask. */
const PROGRAMS = [
  { id: "ledger", pause: 400, measures: ["play:first-answer", "play:first-broken"] },
  { id: "todo", pause: 700, measures: ["play:first-answer"] },
];
/** One character at the end of the first file. */
const EDIT = `(() => {
  const text = document.querySelector("textarea");
  text.focus();
  text.setSelectionRange(text.value.length, text.value.length);
  document.execCommand("insertText", false, " ");
})()`;

const view = new Bun.WebView({ backend: "chrome", width: 1440, height: 900 });
for (const { id, pause, measures } of PROGRAMS) {
  await view.navigate("about:blank");
  await view.navigate(`file://${ROOT}/dist/index.html#${id}`);
  // The first run of all its checks is not an answer to an edit.
  await Bun.sleep(9000);
  await view.evaluate("performance.clearMeasures()");
  for (let i = 0; i < EDITS; i++) {
    await view.evaluate(EDIT);
    await Bun.sleep(pause);
  }
  for (const measure of measures) {
    const took = await view.evaluate<number[]>(`performance.getEntriesByName("${measure}").map((e) => e.duration)`);
    const sorted = took.sort((a, b) => a - b);
    const within = (share: number) => `${sorted[Math.ceil(sorted.length * share) - 1]?.toFixed(0)} ms`;
    console.log(`${id} ${measure}: median ${within(0.5)}, 90% within ${within(0.9)}, of ${sorted.length}`);
  }
}
const chrome = await view.evaluate(`/Chrome\\/(\\d+)/.exec(navigator.userAgent)?.[1]`);
console.log(`Chrome ${chrome}, ${availableParallelism()} cores, load average ${loadavg()[0]?.toFixed(1)}`);
Bun.WebView.closeAll();
