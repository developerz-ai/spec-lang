// The packages of one release for npm, from what they say themselves: the starter names the programs that it starts, and those,
// each once and of that version, are what there is. A line for each, the starter last: <name>@<version> <its sum> <file>.
// Exit 1 when one is missing, does not belong to them or is of another version. For Node, which is where npm is.
// Usage: node scripts/release/npm-set.cjs <version> <tgz>...
const { execFileSync } = require("node:child_process");
const { createHash } = require("node:crypto");
const { readFileSync } = require("node:fs");
const { basename } = require("node:path");

const [version, ...files] = process.argv.slice(2);
if (files.length === 0) {
  console.error("usage: node scripts/release/npm-set.cjs <version> <tgz>...");
  process.exit(2);
}

const packages = files.map((file) => {
  const manifest = JSON.parse(execFileSync("tar", ["-xzOf", file, "package/package.json"], { encoding: "utf8" }));
  // As npm writes it down of a file that it takes.
  const sum = `sha512-${createHash("sha512").update(readFileSync(file)).digest("base64")}`;
  return { is: `${manifest.name}@${manifest.version}`, starts: manifest.optionalDependencies, sum, file };
});

/** What is wrong with them, or nothing. */
function* wrong() {
  const starters = packages.filter((p) => p.starts !== undefined);
  if (starters.length !== 1) return yield `there are ${starters.length} starters, not one`;
  const starts = Object.entries(starters[0].starts).map(([name, of]) => `${name}@${of}`);
  if (starts.length === 0) yield `${starters[0].is} starts no program`;
  const set = new Set([starters[0].is, ...starts]);
  for (const one of set) {
    if (!one.endsWith(`@${version}`)) yield `${one} is not of ${version}`;
    const there = packages.filter((p) => p.is === one).length;
    if (there !== 1) yield there === 0 ? `${one} is missing` : `${one} is there ${there} times`;
  }
  for (const { is, file } of packages) if (!set.has(is)) yield `${basename(file)} is ${is}, which ${starters[0].is} does not start`;
}

const found = [...wrong()];
for (const what of found) console.error(`error: ${what}`);
if (found.length > 0) process.exit(1);
packages.sort((a, b) => (a.starts !== undefined) - (b.starts !== undefined));
for (const { is, sum, file } of packages) console.log(`${is} ${sum} ${file}`);
