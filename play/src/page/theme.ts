// Whiteboard or blackboard: the system's choice until the reader makes one, which this browser then keeps.

import { find } from "./dom.ts";

const KEPT = "theme";

export function startTheme(): void {
  const root = document.documentElement;
  const button = find("#theme");
  const system = matchMedia("(prefers-color-scheme: dark)");
  const dark = () => (root.dataset.theme ? root.dataset.theme === "dark" : system.matches);
  const draw = () => {
    button.textContent = dark() ? "Whiteboard" : "Blackboard";
    button.title = dark() ? "Light colours" : "Dark colours";
  };
  root.dataset.theme = kept() ?? "";
  button.addEventListener("click", () => {
    root.dataset.theme = dark() ? "light" : "dark";
    keep(root.dataset.theme);
    draw();
  });
  system.addEventListener("change", draw);
  draw();
}

// A browser may refuse a page its storage: the choice then lasts as long as the page.

function kept(): string | null {
  try {
    return localStorage.getItem(KEPT);
  } catch {
    return null;
  }
}

function keep(theme: string): void {
  try {
    localStorage.setItem(KEPT, theme);
  } catch {}
}
