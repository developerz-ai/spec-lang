// The `http` library's runtime for TypeScript (libs/http/real/ts): tests of whom a call reaches. They ask this machine alone.

import { expect, test } from "bun:test";
import { type AddressInfo, createServer, type Server } from "node:net";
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

async function portOf(server: Server): Promise<number> {
  await new Promise<void>((resolve) => server.listen(0, "127.0.0.1", resolve));
  return (server.address() as AddressInfo).port;
}

test("a reply in chunks of one byte leaves others their turn", async () => {
  const most = 1024 * 1024;
  const all = `HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n${"1\r\na\r\n".repeat(most)}0\r\n\r\n`;
  const here = createServer((socket) => socket.end(all));
  const port = await portOf(here);
  /** Milliseconds of a processor between two turns of somebody else, for the time of a clock is also that of other programs. */
  let longest = 0;
  let isOver = false;
  const wait = async () => {
    while (!isOver) {
      const before = process.cpuUsage();
      await Bun.sleep(0);
      const { user, system } = process.cpuUsage(before);
      longest = Math.max(longest, (user + system) / 1000);
    }
  };
  const others = wait();
  const from = { method: "GET", isSecure: false, host: "127.0.0.1", port, target: "/", headers: [] };
  const reply = await exchange({ ...from, body: new Uint8Array(), isInside: true }, {});
  isOver = true;
  await others;
  here.close();
  expect(reply.body.length).toBe(most);
  expect(longest).toBeLessThan(250);
});

test("the time is over also where every byte is there", async () => {
  const now = performance.now.bind(performance);
  const all = `HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n${"1\r\na\r\n".repeat(2_000)}0\r\n\r\n`;
  const here = createServer((socket) => {
    performance.now = () => now() + 61_000;
    socket.end(all);
  });
  const from = {
    method: "GET",
    isSecure: false,
    host: "127.0.0.1",
    port: await portOf(here),
    target: "/",
    headers: [],
  };
  const lost = await exchange({ ...from, body: new Uint8Array(), isInside: true }, {}).catch((e: unknown) => e);
  performance.now = now;
  here.close();
  expect(lost instanceof Lost ? lost.why : lost).toBe("time");
});

/** Whoever owns a name says what its addresses are, and may say otherwise each time. */
test("a name leads nobody inside", async () => {
  let came = 0;
  const here = createServer(() => came++);
  const port = await portOf(here);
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
