// The programs to start from. Each makes one point in ten seconds, and runs in the engine as it is.

import board from "../../../pocs/todo-app/src/todo/board.slg" with { type: "text" };
import laws from "../../../pocs/todo-app/src/todo/laws.slg" with { type: "text" };
import model from "../../../pocs/todo-app/src/todo/model.slg" with { type: "text" };
import render from "../../../pocs/todo-app/src/todo/render.slg" with { type: "text" };
import scenarios from "../../../pocs/todo-app/src/todo/tests/scenarios.slg" with { type: "text" };
import ledgerGuarded from "../../../src/corpus/ledger/ledger.slg" with { type: "text" };
import leap from "../../examples/leap.slg" with { type: "text" };
import ledger from "../../examples/ledger.slg" with { type: "text" };
import seats from "../../examples/seats.slg" with { type: "text" };
import type { Source } from "../engine/protocol.ts";

export type Example = {
  /** Its name in a link: `#ledger`. */
  id: string;
  name: string;
  /** What to look for. */
  prompt: string;
  files: Source[];
  /** The wrong edit that makes its point best. */
  breakFirst?: string;
};

export const EXAMPLES: [Example, ...Example[]] = [
  {
    id: "ledger",
    name: "Ledger",
    prompt: "Three tests pass and the code reads fine. There is a way to make money out of nothing.",
    files: [{ path: "ledger.slg", text: ledger }],
  },
  {
    id: "ledger-guarded",
    name: "Ledger, guarded",
    prompt: "The same ledger with one more guard. Break it and see which check notices.",
    files: [{ path: "ledger.slg", text: ledgerGuarded }],
    breakFirst: "the guard `from != to else SameAccount` is gone",
  },
  {
    id: "seats",
    name: "Seats",
    prompt: "Two people want one seat. Both tests pass, and one of the two gets cheated.",
    files: [{ path: "seats.slg", text: seats }],
  },
  {
    id: "leap",
    name: "Leap year",
    prompt: "The table on the function is its test. One row disagrees: fix the function until none does.",
    files: [{ path: "leap.slg", text: leap }],
  },
  {
    id: "todo",
    name: "Todo",
    prompt: "A whole program in five files, the one this repository builds in four languages.",
    files: [
      { path: "todo/board.slg", text: board },
      { path: "todo/laws.slg", text: laws },
      { path: "todo/model.slg", text: model },
      { path: "todo/render.slg", text: render },
      { path: "todo/tests/scenarios.slg", text: scenarios },
    ],
  },
];
