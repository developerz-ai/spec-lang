import { join } from "node:path";

/** The folder of this proof of concept. */
export const ROOT = join(import.meta.dir, "..");

/** The path of the toolchain, as bin/toolchain finds or builds it. */
export function toolchain(): string {
  const { stdout, stderr, exitCode } = Bun.spawnSync([join(ROOT, "../../bin/toolchain")]);
  if (exitCode !== 0) throw new Error(stderr.toString());
  return stdout.toString().trim();
}
