import { expect, it } from "bun:test";
import { once } from "node:events";
import { connect } from "node:net";
import { listener } from "./stranger.ts";

const HEAD = "POST /7 HTTP/1.1\r\nHost: here\r\nContent-Length: 6\r\n\r\n";

it("is told of a request when all of its body has come, and once", async () => {
  const told: string[] = [];
  const { port, close } = await listener((socket, asked) => {
    told.push(asked);
    socket.end("HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n");
  });
  const socket = connect({ port, host: "127.0.0.1" });
  const said = once(socket, "data");
  await once(socket, "connect");
  for (const piece of [HEAD.slice(0, 20), HEAD.slice(20), "cha", "rge"]) {
    expect(told).toEqual([]);
    socket.write(piece);
    await Bun.sleep(20);
  }
  await said;
  expect(told).toEqual([`${HEAD}charge`]);
  socket.destroy();
  close();
});
