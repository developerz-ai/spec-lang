// The notices of what the page holds of others. The page is one file and may have been passed on alone, so its link opens the
// text it carries, which stays packed until then.

import { decoded, inflate } from "../engine/start.ts";
import { h } from "./dom.ts";

export function showCarried(link: HTMLElement, packed: () => string): void {
  link.addEventListener("click", async (event) => {
    event.preventDefault();
    const text = new TextDecoder().decode(await inflate(decoded(packed())));
    const dialog = h(
      "dialog",
      { "aria-label": "Licences" },
      h("form", { method: "dialog" }, h("button", {}, "Close")),
      h("pre", { tabindex: 0 }, text),
    );
    // Its keys are its own: the page's would change the program behind it.
    dialog.addEventListener("keydown", (e) => e.stopPropagation());
    dialog.addEventListener("close", () => dialog.remove());
    document.body.append(dialog);
    dialog.showModal();
  });
}
