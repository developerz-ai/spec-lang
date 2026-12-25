import { describe, expect, it } from "bun:test";
import { buttonsOf, named } from "./pad.ts";

const run = (at: string, ...lines: string[]) =>
  [...["0 level meadow", "1 land"], ...lines, `end 15 playing gems 0/3 lives 3 at ${at}`, ""].join("\n");

describe("the buttons a run saw", () => {
  it("is each way the hero went", () => {
    expect(buttonsOf(run("-96,0,0"))).toEqual(["left"]);
    expect(buttonsOf(run("96,0,0"))).toEqual(["right"]);
    expect(buttonsOf(run("0,0,-96"))).toEqual(["forward"]);
    expect(buttonsOf(run("0,0,96"))).toEqual(["back"]);
  });
  it("is two at once, and a jump beside a way", () => {
    expect(buttonsOf(run("60,0,-60"))).toEqual(["right", "forward"]);
    expect(buttonsOf(run("60,40,0", "2 jump"))).toEqual(["right", "jump"]);
  });
  it("is none where nothing moved, and not known where the run did not end", () => {
    expect(buttonsOf(run("0,0,0"))).toEqual([]);
    expect(buttonsOf("0 level meadow\n1 land\n")).toBeUndefined();
    expect(named([])).toBe("no button");
    expect(named(["right", "forward", "right"])).toBe(named(["forward", "right"]));
  });
});
