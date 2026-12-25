// A machine that answers whoever connects as it likes, byte by byte.
import { type AddressInfo, createServer, type Server, type Socket } from "node:net";
import { createServer as createSecure } from "node:tls";
import type { Certificate } from "./certificates.ts";

export type Stranger = {
  port: number;
  /** The head of each request, and what of its body came with it: a character for a byte. */
  heard: string[];
  close: () => void;
};

/** `says` is asked at the end of each head. */
export async function stranger(says: (socket: Socket, asked: string) => void, shows?: Certificate): Promise<Stranger> {
  const heard: string[] = [];
  const on = (socket: Socket) => {
    let text = "";
    // Whoever has heard enough goes, also in the middle of a word.
    socket.on("error", () => {});
    socket.on("data", (bytes) => {
      text += bytes.toString("latin1");
      if (!text.includes("\r\n\r\n")) return;
      heard.push(text);
      says(socket, text);
      text = "";
    });
  };
  return { heard, ...(await listening(shows ? createSecure(shows, on).on("tlsClientError", () => {}) : createServer(on))) };
}

/** Takes a port of this machine that is free. */
export async function listening(server: Server, backlog?: number): Promise<{ port: number; close: () => void }> {
  const { promise, resolve } = Promise.withResolvers<void>();
  server.listen({ port: 0, host: "127.0.0.1", backlog }, resolve);
  await promise;
  return { port: (server.address() as AddressInfo).port, close: () => server.close() };
}
