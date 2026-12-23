// The ten lessons of docs/learn/, to read and to change where they run.

import cards from "../../../docs/learn/cards.slg" with { type: "text" };
import counter from "../../../docs/learn/counter.slg" with { type: "text" };
import cupPrice from "../../../docs/learn/cup_price.slg" with { type: "text" };
import freeCup from "../../../docs/learn/free_cup.slg" with { type: "text" };
import fullCard from "../../../docs/learn/full_card.slg" with { type: "text" };
import sizes from "../../../docs/learn/sizes.slg" with { type: "text" };
import sleeve from "../../../docs/learn/sleeve.slg" with { type: "text" };
import stamps from "../../../docs/learn/stamps.slg" with { type: "text" };
import tenCups from "../../../docs/learn/ten_cups.slg" with { type: "text" };
import twoCards from "../../../docs/learn/two_cards.slg" with { type: "text" };
import type { Example } from "./examples.ts";

const PROGRAMS: [file: string, text: string][] = [
  ["cup_price", cupPrice],
  ["sleeve", sleeve],
  ["sizes", sizes],
  ["ten_cups", tenCups],
  ["stamps", stamps],
  ["full_card", fullCard],
  ["cards", cards],
  ["free_cup", freeCup],
  ["two_cards", twoCards],
  ["counter", counter],
];

/** `#lesson-9` is a link to the ninth. Its first line has its title; the marks of the gate are not for a reader. */
export const LESSONS: Example[] = PROGRAMS.map(([file, text], i) => {
  const title = text.slice(0, text.indexOf("\n")).replace(/^\/\/ \d+\. /, "");
  return {
    id: `lesson-${i + 1}`,
    name: `${i + 1}`,
    prompt: `Lesson ${i + 1} of ${PROGRAMS.length}: ${title}. The comments in the program say what is new, and what to try.`,
    files: [{ path: `${file}.slg`, text: text.replace(/ *\/\/~ .*$/gm, "") }],
  };
});
