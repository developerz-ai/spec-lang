// A machine that answers whoever connects as it likes, byte by byte.
import { once } from "node:events";
import { type AddressInfo, connect, createServer, type Server, type Socket } from "node:net";
import { createServer as createSecure } from "node:tls";
import type { Certificate } from "./certificates.ts";

export type Stranger = {
  port: number;
  /** The head of each request, and what of its body came with it: a character for a byte. */
  heard: string[];
  /** The ports from which somebody connected, in order, whether or not they said a word. */
  callers: number[];
  close: () => void;
};

type Says = (socket: Socket, asked: string) => void;

const hasHead = (text: string): boolean => text.includes("\r\n\r\n");

/** Whether as much of the body is there as the head says that there is. */
export function isWhole(text: string): boolean {
  const end = text.indexOf("\r\n\r\n");
  const length = Number(/\r\ncontent-length: *(\d+)/i.exec(text.slice(0, Math.max(end, 0)))?.[1] ?? 0);
  return end >= 0 && text.length - end - 4 >= length;
}

/** A stranger whose `says` is asked at the end of each request, for what is asked for stands in the body. */
export const listener = (says: Says): Promise<Stranger> => stranger(says, undefined, isWhole);

/** `says` is asked at the end of each head, or as soon as `isThere` says so of what has come. */
export async function stranger(says: Says, shows?: Certificate, isThere = hasHead): Promise<Stranger> {
  const heard: string[] = [];
  const callers: number[] = [];
  const on = (socket: Socket) => {
    callers.push(socket.remotePort ?? 0);
    let text = "";
    // Whoever has heard enough goes, also in the middle of a word.
    socket.on("error", () => {});
    socket.on("data", (bytes) => {
      text += bytes.toString("latin1");
      if (!isThere(text)) return;
      heard.push(text);
      says(socket, text);
      text = "";
    });
  };
  return { heard, callers, ...(await listening(shows ? createSecure(shows, on).on("tlsClientError", () => {}) : createServer(on))) };
}

/** How many have connected until now. Connections are taken in their order, so when one from here is there, so is each before. */
export async function callersOf({ port, callers }: Stranger): Promise<number> {
  const own = connect({ port, host: "127.0.0.1" });
  own.on("error", () => {});
  await once(own, "connect");
  const mine = own.localPort ?? 0;
  while (!callers.includes(mine)) await Bun.sleep(1);
  own.destroy();
  return callers.indexOf(mine);
}

/** Takes a port of this machine that is free. */
export async function listening(server: Server, backlog?: number): Promise<{ port: number; close: () => void }> {
  const { promise, resolve } = Promise.withResolvers<void>();
  server.listen({ port: 0, host: "127.0.0.1", backlog }, resolve);
  await promise;
  return { port: (server.address() as AddressInfo).port, close: () => server.close() };
}
