// LICENSES.txt: our licence, and what a copy of the toolchain holds of others with the notices they ask to go with it: the crates
// of src/Cargo.lock that are built into it on some system, Rust's standard library, and on Linux musl. Each text stands there once.
// Usage: bun scripts/release/licenses.ts > LICENSES.txt   The playground holds no crate of others: play/scripts/licenses.ts
import { existsSync, readFileSync } from "node:fs";
import { basename, dirname, join } from "node:path";
import { ROOT } from "../lib/files.ts";

export type Part = { name: string; license: string; from: string; texts: string[] };

const read = (...path: string[]): string => readFileSync(join(...path), "utf8").replaceAll("\r\n", "\n");

/** A list of the parts, each with the numbers of its texts, then the texts. */
export function page(title: string, parts: Part[]): string {
  const texts = new Map<string, { number: number; text: string }>();
  const numberOf = (text: string): number => {
    // Many copies of a licence differ in nothing but where a line ends.
    const key = text.replace(/\s+/g, " ").trim();
    const known = texts.get(key) ?? { number: texts.size + 1, text: text.replace(/^\n+/, "").trimEnd() };
    texts.set(key, known);
    return known.number;
  };
  const lines = parts.map(({ name, license, from, texts }) => {
    const numbers = [...new Set(texts.map(numberOf))].sort((a, b) => a - b);
    return `- ${name}: ${license}, ${from} ${numbers.map((n) => `[${n}]`).join(" ")}`;
  });
  const all = [...texts.values()].map(({ number, text }) => `${"-".repeat(80)}\n[${number}]\n\n${text}\n`);
  return `${title}\n\n${lines.join("\n")}\n\n${all.join("\n")}`;
}

type Package = {
  id: string;
  name: string;
  version: string;
  source: string | null;
  license: string | null;
  repository: string | null;
  manifest_path: string;
};
type Metadata = {
  packages: Package[];
  resolve: { nodes: { id: string; deps: { pkg: string; dep_kinds: { kind: string | null }[] }[] }[] };
};

/** The crates of others that `root` is linked with on some system; what only builds or tests it is not in it. */
export function linked({ packages, resolve }: Metadata, root: string): Package[] {
  const nodes = new Map(resolve.nodes.map((n) => [n.id, n]));
  const found = new Set<string>();
  const visit = (id: string): void => {
    if (found.has(id)) return;
    found.add(id);
    for (const dep of nodes.get(id)?.deps ?? []) if (dep.dep_kinds.some((k) => k.kind === null)) visit(dep.pkg);
  };
  for (const p of packages) if (p.name === root) visit(p.id);
  return packages.filter((p) => found.has(p.id) && p.source !== null).sort((a, b) => (a.name + a.version < b.name + b.version ? -1 : 1));
}

const IS_NOTICE = /^(licen[cs]e|copying|copyright|notice|unlicense)/i;

/** A crate with its notices. One that brings none has to be under Apache-2.0, which asks for its text and no line of its own. */
function crate({ name, version, license, repository, manifest_path }: Package, apache: string): Part {
  const dir = dirname(manifest_path);
  // C code that a crate brings along has a notice of its own, in the folder it stands in.
  const texts = [...new Bun.Glob("**/*").scanSync(dir)]
    .filter((f) => IS_NOTICE.test(basename(f)))
    .sort()
    .map((f) => read(dir, f));
  if (license === null || (texts.length === 0 && !license.includes("Apache-2.0")))
    throw new Error(`${name} ${version} brings no licence: ${manifest_path}`);
  return {
    name: `${name} ${version}`,
    license,
    from: repository ?? `https://crates.io/crates/${name}`,
    texts: texts.length > 0 ? texts : [apache],
  };
}

const unescaped = (html: string): string =>
  html
    .replace(/&#(\d+);/g, (_, code) => String.fromCodePoint(Number(code)))
    .replace(/&(lt|gt|quot|amp);/g, (_, n) => ({ lt: "<", gt: ">", quot: '"', amp: "&" })[n as "lt"]);

/** What Rust says of its standard library, in the page that comes with the compiler. */
export function library(html: string): Part {
  const texts = [...html.matchAll(/<pre>(.*?)<\/pre>/gs)].map(([, text = ""]) => unescaped(text));
  if (texts.length < 10) throw new Error("COPYRIGHT-library.html of Rust has another form than this reads");
  return {
    name: "the standard library of Rust, with what it is built from",
    license: "MIT OR Apache-2.0, and those of its parts",
    from: "https://github.com/rust-lang/rust",
    texts,
  };
}

const ran = (...command: string[]): string => {
  const { exitCode, stdout, stderr } = Bun.spawnSync(command, { cwd: join(ROOT, "src") });
  if (exitCode !== 0) throw new Error(`${command.join(" ")}: ${stderr}`);
  return stdout.toString();
};

/** The title of such a page. */
export const TITLE = "What this holds, under which licence, and the notices that go with it.";

export const OURS: Part = {
  name: "spec-lang",
  license: "MIT",
  from: "https://github.com/developerz-ai/spec-lang",
  texts: [read(ROOT, "LICENSE")],
};

/** A text that comes with the compiler. */
function ofRust(...path: string[]): string {
  const docs = join(ran("rustc", "--print", "sysroot").trim(), "share/doc/rust");
  if (!existsSync(docs)) throw new Error(`Rust brought no notices: ${docs}`);
  return read(docs, ...path);
}
const licence = (name: string): string => ofRust("licenses", `${name}.txt`);

/** The standard library of the compiler that is there. */
export function std(): Part {
  const part = library(ofRust("COPYRIGHT-library.html"));
  return { ...part, texts: [licence("MIT"), licence("Apache-2.0"), ...part.texts] };
}

/** The crates of others in a crate of ours. */
export const crates = (root: string): Package[] =>
  linked(JSON.parse(ran("cargo", "metadata", "--locked", "--all-features", "--format-version", "1")) as Metadata, root);

if (import.meta.main) {
  const apache = licence("Apache-2.0");
  const parts = [
    OURS,
    ...crates("spec-lang-cli").map((p) => crate(p, apache)),
    { name: "musl libc, on Linux", license: "MIT", from: "https://musl.libc.org", texts: [read(import.meta.dir, "musl.txt")] },
    {
      name: "libunwind of LLVM, on Linux",
      license: "Apache-2.0 WITH LLVM-exception",
      from: "https://github.com/llvm/llvm-project",
      texts: [apache, licence("LLVM-exception")],
    },
    std(),
  ];
  process.stdout.write(page(TITLE, parts));
}
