// Every worktree builds for itself, and nobody looks at the disk until something on it cannot be written.
import { statfsSync } from "node:fs";
import { join } from "node:path";
import { ROOT } from "./files.ts";

export type Disk = { free: number; size: number };

const diskOf = (path: string): Disk => {
  const { bavail, blocks, bsize } = statfsSync(path);
  return { free: bavail * bsize, size: blocks * bsize };
};

/** Less than a build or two of every agent takes: a seventh of a small disk, and 40 GB of a large one. */
export const isTight = ({ free, size }: Disk): boolean => free < Math.min(40e9, size / 7);

const GB = (bytes: number): string => `${Math.round(bytes / 1e9)} GB`;

type Ways = { say?: (text: string) => void; disk?: () => Disk; tidy?: () => void; isRunner?: boolean };

/**
 * When the disk gets tight, bin/tidy frees what nothing has read for 20 minutes; it says so, and what is left to do when that
 * is not enough. Not on a runner of CI, whose disk is small and thrown away after one job.
 */
export function makeRoom({
  say = console.log,
  disk = () => diskOf(ROOT),
  tidy = runTidy,
  isRunner = Boolean(process.env.CI),
}: Ways = {}): void {
  const before = disk();
  if (isRunner || !isTight(before)) return;
  say(`${GB(before.free)} are left on the disk: bin/tidy frees what nothing has read for 20 minutes`);
  tidy();
  const after = disk();
  say(`${GB(after.free)} are free now${isTight(after) ? "; bin/tidy --all --dry-run says what else can be built again" : ""}`);
}

function runTidy(): void {
  const { exitCode, stderr } = Bun.spawnSync([process.execPath, join(ROOT, "scripts/tidy.ts"), "--minutes", "20"], { stdin: "ignore" });
  if (exitCode !== 0) console.error(stderr.toString().trim());
}
