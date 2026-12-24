// The server of the built pages: what it gives, and what it keeps to itself.

import { afterAll, expect, test } from "bun:test";
import { serve } from "../scripts/serve.ts";

const server = serve();
afterAll(() => server.stop(true));
const status = async (address: string) => (await fetch(`${server.url}spec-lang/${address}`)).status;

test("a page is there with and without its ending, and what is not there is a 404", async () => {
  expect(await Promise.all(["", "docs/idea/", "errors/F-LAW", "errors/F-LAW.html", "nowhere"].map(status))).toEqual([
    200, 200, 200, 200, 404,
  ]);
});

test("no address leads out of the built folder", async () => {
  // site/README.md is there, beside dist/.
  for (const out of [
    "..%2fREADME.md",
    "docs/..%2f..%2fREADME.md",
    "..%2f..%2fsite%2fREADME.md",
    "..%2f..%2f..%2f..%2f..%2f..%2f..%2f..%2fetc%2fpasswd",
  ]) {
    expect([out, await status(out)]).toEqual([out, 404]);
  }
});
