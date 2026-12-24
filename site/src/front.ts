// The front page: a board, one second on which its answers land, and what to do next.

import type { Answer } from "../../play/src/page/board.ts";
import { find } from "../../play/src/page/dom.ts";
import { openBoard } from "./board.ts";
import { startSecond } from "./second.ts";

/** What is asked of the reader after an answer; while they type, what was asked before. */
const NEXT: Partial<Record<Answer["found"], string>> = { broken: "Now mend it.", held: "Now change what you like." };

const second = startSecond();
const next = find("#next");
await openBoard({
  answered: (answer) => {
    second.answered(answer);
    next.textContent = NEXT[answer.found] ?? next.textContent;
  },
  finished: second.finished,
});
