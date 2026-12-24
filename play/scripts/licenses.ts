// What a page with the interpreter holds of others, with the notices they ask to go with it: Rust's standard library, which
// is in the WebAssembly, and the fonts. No crate of others is in it, and this fails when one comes.

import { crates, OURS, page, std, TITLE } from "../../scripts/release/licenses.ts";
import { font } from "./parts.ts";

export async function licenses(): Promise<string> {
  const others = crates("spec-lang-play");
  if (others.length > 0)
    throw new Error(`the interpreter holds crates that LICENSES.txt does not name: ${others.map((c) => c.name).join(", ")}`);
  const fonts = {
    name: "the fonts, cut from Recursive",
    license: "OFL-1.1",
    from: "https://github.com/arrowtype/recursive",
    texts: [await font("OFL.txt").text()],
  };
  return page(TITLE, [OURS, std(), fonts]);
}
