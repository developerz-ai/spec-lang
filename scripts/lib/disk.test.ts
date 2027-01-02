import { expect, it } from "bun:test";
import { type Disk, isTight, makeRoom } from "./disk.ts";

it("calls a disk tight by its size, up to 40 GB", () => {
  const tight = (free: number, size: number): boolean => isTight({ free: free * 1e9, size: size * 1e9 });
  expect([tight(30, 232), tight(35, 232), tight(39, 2000), tight(41, 2000), tight(13, 100)]).toEqual([true, false, true, false, true]);
});

it("tidies a tight disk alone, and says what is left to do when that is not enough", () => {
  const told = (free: number[], isRunner = false): string[] => {
    const said: string[] = [];
    let tidied = 0;
    const disk = (): Disk => ({ free: (free.shift() as number) * 1e9, size: 232e9 });
    makeRoom({ say: (text) => said.push(text), disk, tidy: () => tidied++, isRunner });
    return [`tidied ${tidied}`, ...said];
  };
  expect(told([80])).toEqual(["tidied 0"]);
  expect(told([20], true)).toEqual(["tidied 0"]);
  expect(told([20, 60])).toEqual([
    "tidied 1",
    "20 GB are left on the disk: bin/tidy frees what nothing has read for 20 minutes",
    "60 GB are free now",
  ]);
  expect(told([20, 21]).at(-1)).toBe("21 GB are free now; bin/tidy --all --dry-run says what else can be built again");
});
