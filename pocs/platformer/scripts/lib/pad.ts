// Which buttons a window of `play` saw, read from outside: from where the hero went and whether he jumped.

export type Button = "left" | "right" | "forward" | "back" | "jump";

const END = /^end \d+ \w+ gems \d+\/\d+ lives \d+ at (-?\d+),-?\d+,(-?\d+)$/m;

/** The buttons behind the lines of one run that began at 0,0,0; undefined when it did not say where it ended. */
export function buttonsOf(printed: string): Button[] | undefined {
  const end = END.exec(printed);
  if (!end) return undefined;
  const [x, z] = [Number(end[1]), Number(end[2])];
  const seen: Button[] = [];
  if (x < 0) seen.push("left");
  if (x > 0) seen.push("right");
  if (z < 0) seen.push("forward");
  if (z > 0) seen.push("back");
  if (/^\d+ jump$/m.test(printed)) seen.push("jump");
  return seen;
}

/** The same buttons have the same text, in whatever order they came. */
export const named = (buttons: readonly Button[]): string =>
  buttons.length === 0 ? "no button" : [...new Set(buttons)].sort().join(" and ");
