// The Homebrew formula of a release, from its sums. Usage: bun scripts/release/homebrew.ts <dir with SHA256SUMS> [url of the files]
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { archive, PLATFORMS } from "./platforms.ts";
import { version } from "./version.ts";

const SYSTEMS = { darwin: "on_macos", linux: "on_linux" };
const MACHINES = { arm64: "on_arm", x64: "on_intel" };

/** What the files of the release are: by name, their SHA-256. */
export function sums(text: string): Map<string, string> {
  return new Map([...text.matchAll(/^([0-9a-f]{64}) [ *](.+)$/gm)].map(([, sum = "", name = ""]) => [name, sum]));
}

export function formula(number: string, from: string, files: Map<string, string>): string {
  const block = (os: keyof typeof SYSTEMS): string => {
    const machines = PLATFORMS.filter((p) => p.os === os).toSorted((a, b) => (String(a.cpu) < String(b.cpu) ? -1 : 1));
    const rows = machines.map((p) => {
      const sum = files.get(archive(p));
      if (sum === undefined) throw new Error(`SHA256SUMS does not name ${archive(p)}`);
      return `    ${MACHINES[p.cpu[0] as keyof typeof MACHINES]} do\n      url "${from}/${archive(p)}"\n      sha256 "${sum}"\n    end`;
    });
    return `  ${SYSTEMS[os]} do\n${rows.join("\n")}\n  end`;
  };
  return `# Written by scripts/release/homebrew.ts of developerz-ai/spec-lang for every release: do not edit.
class SpecLang < Formula
  desc "Language for AI authors: rules, tests and laws, printed as four languages"
  homepage "https://github.com/developerz-ai/spec-lang"
  version "${number}"
  license "MIT"

${block("darwin")}

${block("linux")}

  def install
    bin.install "spec-lang"
    prefix.install "LICENSES.txt"
    generate_completions_from_executable(bin/"spec-lang", "completions")
  end

  test do
    assert_match version.to_s, shell_output("#{bin}/spec-lang --version")
    system bin/"spec-lang", "init", "hello"
    system bin/"spec-lang", "test", "hello"
  end
end
`;
}

if (import.meta.main) {
  const [dir, from] = process.argv.slice(2);
  if (!dir) {
    console.error("usage: bun scripts/release/homebrew.ts <dir with SHA256SUMS> [url of the files]");
    process.exit(2);
  }
  const files = sums(readFileSync(join(dir, "SHA256SUMS"), "utf8"));
  const released = `https://github.com/developerz-ai/spec-lang/releases/download/v${version()}`;
  process.stdout.write(formula(version(), from ?? released, files));
}
