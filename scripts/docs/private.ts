// House rule: private stays private. No home directories, machine paths or e-mail addresses in any text of the
// repository, and no key or token in any file. Usage: bun scripts/docs/private.ts
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import { basename, join } from "node:path";
import { asked } from "../lib/asked.ts";
import { ROOT, treeFiles } from "../lib/files.ts";

const TEXT = /\.(md|slg|rs|ts|rb|cpp|hpp|h|py|json|toml|yml|yaml|txt|sh)$|^(bin|exe)\//;
const PATTERNS: [RegExp, string][] = [
  [/\/(home|Users)\/[a-z0-9._-]+\//i, "a home directory path"],
  [/\b[A-Z0-9._%+-]+@[A-Z0-9.-]+\.[A-Z]{2,}\b/i, "an e-mail address"],
];
/** `.example` belongs to nobody, as `example.com` does. */
const ALLOW = [/noreply@anthropic\.com/, /@[a-z]+\/[a-z-]+/, /example\.(com|org)/, /\.example$/];
/** What others have published and this repository keeps as it is, by its content: nothing can be added to it unseen. */
const PUBLISHED = new Map([
  // The test data of the URL standard: addresses with users and paths that its authors made up.
  ["src/crates/ir/vectors/urltestdata.json", "3a3b289969b327a7801c62cc05001a441bb4b8acd64ef33c4b8b761f04640af3"],
]);
const SECRET = /\b(ghp|gho|ghs|github_pat|sk-ant|xox[bp]|AKIA)[A-Za-z0-9_-]{16,}|BEGIN ([A-Z]+ )?PRIVATE KEY/;
const SECRET_FILE = /(^|\/)(\.env(\.(?!example$)[^/]*)?|[^/]*credentials[^/]*|[^/]*\.(pem|key)|id_(rsa|ed25519)[^/]*)$/i;

/** What in a file must not be published, a line each; a secret is named by its place, never repeated. */
export function privateIn(file: string, bytes: Uint8Array): string[] {
  const hits = SECRET_FILE.test(file) ? [`${file}: a file that holds secrets, by its name`] : [];
  if (bytes.subarray(0, 8000).includes(0)) return hits; // no text
  const published = PUBLISHED.has(file) && PUBLISHED.get(file) === createHash("sha256").update(bytes).digest("hex");
  const personal = !published && (TEXT.test(basename(file)) || TEXT.test(file));
  for (const [i, text] of new TextDecoder().decode(bytes).split("\n").entries()) {
    if (SECRET.test(text)) hits.push(`${file}:${i + 1}: a key or a token`);
    for (const [re, what] of personal ? PATTERNS : []) {
      const m = re.exec(text);
      if (m && !ALLOW.some((a) => a.test(m[0]))) hits.push(`${file}:${i + 1}: ${what}: ${m[0]}`);
    }
  }
  return hits;
}

if (import.meta.main) {
  const files = treeFiles();
  const hits = files.flatMap((file) => privateIn(file, readFileSync(join(ROOT, file))));
  for (const h of hits) console.error(h);
  asked(files.length, "files for anything private");
  console.log(`private: ${hits.length} hits`);
  process.exit(hits.length ? 1 : 0);
}
