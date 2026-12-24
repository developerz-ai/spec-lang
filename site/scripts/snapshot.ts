// A board as it looks once its program was checked, drawn while the site is built by the code that draws it in a
// browser: what a reader sees before the scripts run, and all that one without scripts ever sees.

import { Window } from "happy-dom";
import type { Replay } from "../../play/src/engine/protocol.ts";
import { annotate } from "../../play/src/page/annotate.ts";
import { inviteIn, type Program } from "../../play/src/page/board.ts";
import { Editor } from "../../play/src/page/editor.ts";
import { begin, broken, type Results } from "../../play/src/page/results.ts";
import { type Actions, drawStage, onStage, type View } from "../../play/src/page/stage.ts";
import { firstLook } from "../../play/src/page/trace.ts";
import { type Judge, type Judged, type Verdict, verdictOf } from "./judge.ts";

export type Snapshot = { editor: string; stage: string; verdict: Verdict; judged: Judged; replay: Replay | null };

const { document } = new Window();
Object.assign(globalThis, { document });

const nothing = () => {};
const NO_ACTIONS: Actions = { moment: nothing, fix: nothing, look: nothing, breakIt: nothing, putBack: nothing };

export async function snapshot(judge: Judge, { files, invite }: Program): Promise<Snapshot> {
  const [file] = files;
  if (!file) throw new Error("a board needs a program");
  const judged = await judge.judge(files);
  const results: Results = { ...begin(judged.opened), finished: true };
  for (const verdict of results.verdicts) {
    verdict.ran = judged.ran[verdict.index] ?? null;
    verdict.state = "done";
  }
  const asked = invite ? inviteIn(file, invite) : null;
  if (invite && !asked) throw new Error(`${file.path} does not hold what its reader is asked about: ${invite.text}`);
  const view: View = { results, wanted: null, tour: null, moment: 0, broke: null, invite: asked, found: null };
  const replay = onStage(view)?.replay ?? null;
  if (replay) view.moment = firstLook(replay);

  const editor = new Editor(nothing);
  editor.open(file.text);
  editor.annotate(annotate(view, file.path, { mend: nothing, breakIt: nothing }));
  const stage = document.createElement("div");
  stage.replaceChildren(...(drawStage(view, NO_ACTIONS) as never[]));
  const red = results.verdicts.some(broken);
  if (red !== (verdictOf(judged).is === "red")) throw new Error(`${file.path}: the page and the build do not agree`);
  return { editor: editor.element.outerHTML, stage: stage.innerHTML, verdict: verdictOf(judged), judged, replay };
}
