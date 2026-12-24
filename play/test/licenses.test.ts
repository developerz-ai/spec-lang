import { expect, test } from "bun:test";
import { std } from "../../scripts/release/licenses.ts";
import { ROOT } from "../scripts/parts.ts";

const built = (name: string) => Bun.file(`${ROOT}/dist/${name}`).text();
const inWords = (text: string) => text.replace(/\s+/g, " ").trim();

test("the notices of what the page holds lie beside it, each whole", async () => {
  const all = inWords(await built("LICENSES.txt"));
  const { texts } = std();
  expect(texts.length).toBeGreaterThan(10);
  for (const text of [...texts, await Bun.file(`${ROOT}/fonts/OFL.txt`).text()]) expect(all).toContain(inWords(text));
});

test("the page, which may be passed on alone, carries the same text and a link to it", async () => {
  const page = await built("index.html");
  const [, packed = ""] = /<script type="text\/plain" id="notices">([^<]+)<\/script>/.exec(page) ?? [];
  expect(new TextDecoder().decode(Bun.gunzipSync(Buffer.from(packed, "base64")))).toBe(await built("LICENSES.txt"));
  expect(page).toContain('<a id="licenses" href="LICENSES.txt">Licences</a>');
});
