// The `http` library's runtime for TypeScript (libs/http/real/ts): tests of whom a call reaches. They ask this machine alone.

import { expect, test } from "bun:test";
import { type AddressInfo, createServer } from "node:net";
import { isPublic } from "./address.ts";
import { exchange, Lost, type Resolve } from "./client.ts";

test("only what everybody reaches is public", () => {
  const all = "8.8.8.8 172.15.0.1 172.32.0.1 100.128.0.1 2606:4700::1111";
  const none =
    "127.0.0.1 0.0.0.0 10.0.0.7 172.16.0.1 172.31.255.255 169.254.169.254 255.255.255.255 :: ::1 fe80::1%lo fd00::1 " +
    "::ffff:127.0.0.1 ::ffff:8.8.8.8 64:ff9b::7f00:1 2002:7f00:1:: 2001:db8::1 2620:4f:8000::1";
  expect(all.split(" ").filter((address) => !isPublic(address))).toEqual([]);
  expect(none.split(" ").filter(isPublic)).toEqual([]);
});

/** Whoever owns a name says what its addresses are, and may say otherwise each time. */
test("a name leads nobody inside", async () => {
  let came = 0;
  const here = createServer(() => came++);
  await new Promise<void>((resolve) => here.listen(0, "127.0.0.1", resolve));
  const { port } = here.address() as AddressInfo;
  /** Why a call of a name that has these addresses is lost. */
  const why = async (isInside: boolean, resolve: Resolve) => {
    const from = { method: "GET", isSecure: false, host: "a.example", port, target: "/" };
    const lost = await exchange({ ...from, headers: [], body: new Uint8Array(), isInside }, {}, resolve).catch(
      (e: unknown) => e,
    );
    return lost instanceof Lost ? lost.why : lost;
  };
  for (const names of [["127.0.0.1"], ["::1"], ["::ffff:127.0.0.1"], ["8.8.8.8", "127.0.0.1"]]) {
    expect(await why(false, async () => names)).toBe("inside");
  }
  let asked = 0;
  // Looked up once, and it goes to what it was told.
  expect(await why(true, async () => (++asked === 1 ? ["::1"] : ["127.0.0.1"]))).toBe("connect");
  expect(await why(false, async () => [])).toBe("address");
  expect([asked, came]).toEqual([1, 0]);
  here.close();
});
