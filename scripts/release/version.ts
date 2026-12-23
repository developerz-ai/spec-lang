// The version this commit releases, the one in src/Cargo.toml. What has to repeat it is written by bump.ts, and a test holds it to that.
import { join } from "node:path";

export const version = (): string =>
  Bun.spawnSync([join(import.meta.dir, "version.sh")])
    .stdout.toString()
    .trim();
