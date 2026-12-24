// The markup of a page with a board: the places its script fills, holding what they will show.

import type { Program } from "../../play/src/page/board.ts";
import { jsonIn } from "./html.ts";
import type { Snapshot } from "./snapshot.ts";

export function board(program: Program, { editor, stage }: Snapshot): string {
  return `<div class="live">
<section class="program" aria-label="Program">
<nav id="files" aria-label="Files"></nav>
<div id="editor">${editor}</div>
<p id="editor-help" class="unseen">Escape leaves the editor.</p>
</section>
<section id="stage" tabindex="-1" aria-label="What the checks found">${stage}</section>
</div>
<p id="said" role="status" class="unseen"></p>
<p id="heard" role="status" class="unseen"></p>
<script type="application/json" id="program">${jsonIn(program)}</script>`;
}
