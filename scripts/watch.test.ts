import { describe, expect, it } from "bun:test";
import { legsFor } from "./watch.ts";

describe("bin/watch without a command", () => {
  it("takes the legs that read what changed, the shortest first", () => {
    const printer = legsFor(["src/crates/emit-ts/src/lib.rs"]);
    expect(printer).toContain("rust-emit-ts");
    expect(printer).toContain("corpus-ts");
    expect(printer).not.toContain("corpus-ruby");
    expect(printer).not.toContain("rust-lir");
    expect(printer.indexOf("rust-lint")).toBeLessThan(printer.indexOf("rust-verbs"));
    const prose = ["docs", "parser-diff", "scripts-tests", "editors", "fences", "rust-texts", "site"];
    expect(legsFor(["docs/idea/18-prior-art.md"])).toEqual(prose);
  });
});
