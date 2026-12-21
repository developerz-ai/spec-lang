// Whiteboard or blackboard: the system's choice until the reader makes one.

import { find } from "./dom.ts";

export function startTheme(): void {
  const root = document.documentElement;
  const button = find("#theme");
  const system = matchMedia("(prefers-color-scheme: dark)");
  const dark = () => (root.dataset.theme ? root.dataset.theme === "dark" : system.matches);
  const draw = () => {
    button.textContent = dark() ? "Whiteboard" : "Blackboard";
    button.title = dark() ? "Light colours" : "Dark colours";
  };
  button.addEventListener("click", () => {
    root.dataset.theme = dark() ? "light" : "dark";
    draw();
  });
  system.addEventListener("change", draw);
  draw();
}
