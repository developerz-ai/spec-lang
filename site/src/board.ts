// A board in a page of the site: the program is in the page, and what is drawn there already gives way to the real thing.

import { NEEDS, startChecker } from "../../play/src/engine/start.ts";
import { Board, type Listener, type Program } from "../../play/src/page/board.ts";
import { find } from "../../play/src/page/dom.ts";
import { parts } from "./parts.ts";

export async function openBoard(hears: Omit<Listener, "say"> = {}): Promise<void> {
  const said = find("#said");
  const board = new Board(
    { editor: find("#editor"), stage: find("#stage"), files: find("#files"), heard: find("#heard") },
    {
      say: (message) => {
        said.textContent = message;
      },
      ...hears,
    },
  );
  // The button in the picture is pressed before the board has drawn its own.
  find("#stage")
    .querySelector(".loud")
    ?.addEventListener("click", () => void board.breakIt());
  board.open(JSON.parse(find("#program").textContent) as Program);
  try {
    board.run(await startChecker(await parts()));
  } catch (error) {
    board.fail(`${NEEDS} ${error}`);
  }
}
