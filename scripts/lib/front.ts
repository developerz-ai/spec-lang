// Runs a command ahead of what else the machine does: in a control group of its own with six times the weight of the
// others. Priorities of processes (`nice`) do nothing between the groups that systemd puts a session in.
const SLICE = "landing.slice";
const WEIGHT = 600; // every other group has 100

const quiet = (command: string[]): boolean => {
  if (!Bun.which(command[0] as string)) return false;
  return Bun.spawnSync(command, { stdin: "ignore", stdout: "ignore", stderr: "ignore" }).exitCode === 0;
};

/** The command as it is to be started to run in front; the command itself, and why, where the system has no such groups. */
export function inFront(command: string[]): { command: string[]; without?: string } {
  const scope = ["systemd-run", "--user", "--scope", "--quiet", `--slice=${SLICE}`, "--"];
  if (!quiet([...scope, "true"])) return { command, without: "no systemd session here: this runs at the pace of everything else" };
  // The slice exists from the first command in it, and its weight goes when it does.
  const weighted = quiet(["systemctl", "--user", "set-property", "--runtime", SLICE, `CPUWeight=${WEIGHT}`]);
  return { command: [...scope, ...command], without: weighted ? undefined : `${SLICE} takes no weight: this may be slow` };
}
