// The `http` library's runtime for TypeScript (libs/http/real/ts): one request to another machine and its reply, on a
// connection of its own. libs/http/README.md, "How a call leaves", says it for every language.

import { lookup } from "node:dns/promises";
import { existsSync, readFileSync } from "node:fs";
import { isIP, type Socket, connect as toPlain } from "node:net";
import { connect as toSecure } from "node:tls";
import { isPublic } from "./address.ts";

export interface Request {
  readonly method: string;
  readonly isSecure: boolean;
  /** As the address has it, an IPv6 one in its brackets. */
  readonly host: string;
  readonly port: number;
  /** The path and the query. */
  readonly target: string;
  /** All that leave but `Host`, in their order. */
  readonly headers: readonly (readonly [string, string])[];
  readonly body: Uint8Array;
  /** Whether a machine that not everybody reaches may be asked. */
  readonly isInside: boolean;
}

export interface Reply {
  readonly status: number;
  readonly body: string;
}

export type Why =
  | "request"
  | "inside"
  | "address"
  | "connect"
  | "certificate"
  | "time"
  | "size"
  | "broken"
  | "text"
  | "proxy";

/** No reply came, for this reason. */
export class Lost extends Error {
  constructor(readonly why: Why) {
    super(why);
  }
}

const CONNECT_MS = 10_000;
const WHOLE_MS = 60_000;
const MOST_HEAD = 16 * 1024;
/** The size of a chunk, eight digits, and the end of its line. */
const MOST_SIZE = 10;
/** So many are read before others have their turn: a stranger says how many there are. */
const CHUNKS_AT_ONCE = 1_000;
const MOST_HEADERS = 100;
const MOST_BODY = 1024 * 1024;

/** Where the systems keep the roots that they trust: Debian, Fedora, SUSE, Alpine and macOS. */
const ROOTS = [
  "/etc/ssl/certs/ca-certificates.crt",
  "/etc/pki/tls/certs/ca-bundle.crt",
  "/etc/ssl/ca-bundle.pem",
  "/etc/ssl/cert.pem",
];

/** The addresses of a name, none where it has none. */
export type Resolve = (host: string) => Promise<readonly string[]>;

const bySystem: Resolve = async (host) => {
  const found = await lookup(host, { all: true, verbatim: true }).catch(() => []);
  return [...new Set(found.map((one) => one.address))];
};

/** Throws `Lost` for every end without a reply. `env`: where the proxy and the roots are named. */
export async function exchange(
  request: Request,
  env: NodeJS.ProcessEnv = process.env,
  resolve: Resolve = bySystem,
): Promise<Reply> {
  const began = performance.now();
  const proxy = proxyOf(request, env);
  const socket = await connectionTo(request, proxy, env, resolve, began + CONNECT_MS);
  try {
    const wire = new Wire(socket, request.isSecure, began + WHOLE_MS);
    wire.write(written(request, proxy));
    return await wire.reply(true);
  } finally {
    socket.destroy();
  }
}

/** The bytes of a request. To a proxy that passes it on, its first line has the whole address. */
function written(request: Request, proxy: Proxy | undefined): Uint8Array {
  const at = authority(request);
  const isPassedOn = proxy !== undefined && !request.isSecure;
  const target = isPassedOn ? `http://${at}${request.target}` : request.target;
  const lines = [`${request.method} ${target} HTTP/1.1`, `Host: ${at}`];
  if (isPassedOn && proxy.authorization !== undefined) lines.push(`Proxy-Authorization: ${proxy.authorization}`);
  for (const [name, value] of request.headers) lines.push(`${name}: ${value}`);
  return Buffer.concat([Buffer.from(`${lines.join("\r\n")}\r\n\r\n`, "latin1"), request.body]);
}

function authority({ host, port, isSecure }: Request): string {
  return port === (isSecure ? 443 : 80) ? host : `${host}:${port}`;
}

// ---- a proxy ----

interface Proxy {
  readonly host: string;
  readonly port: number;
  /** What it is told of who asks: `Basic ..`, from the name and password in its address. */
  readonly authorization: string | undefined;
}

/** The proxy that the environment names for this request, if it names one. */
function proxyOf({ isSecure, host }: Request, env: NodeJS.ProcessEnv): Proxy | undefined {
  // A server that is started for each request has a header `Proxy` as HTTP_PROXY: only the small one counts.
  const said = isSecure ? env.https_proxy || env.HTTPS_PROXY : env.http_proxy;
  if (!said) return undefined;
  const name = host.toLowerCase();
  const isLeftOut = (env.no_proxy || env.NO_PROXY || "").split(",").some((part) => {
    const kept = part.trim().toLowerCase().replace(/^\./, "");
    return kept === "*" || (kept !== "" && (name === kept || name.endsWith(`.${kept}`)));
  });
  if (isLeftOut) return undefined;
  const url = URL.parse(said.includes("://") ? said : `http://${said}`);
  if (url === null || url.protocol !== "http:") throw new Lost("proxy");
  const user = [url.username, url.password].map(unescaped).join(":");
  return {
    host: url.hostname,
    port: Number(url.port || 80),
    authorization: user === ":" ? undefined : `Basic ${Buffer.from(user).toString("base64")}`,
  };
}

function unescaped(part: string): string {
  try {
    return decodeURIComponent(part);
  } catch {
    throw new Lost("proxy");
  }
}

// ---- a connection ----

/** Bytes sent and read on a connection, by a time. */
class Wire {
  private read = Buffer.alloc(0);
  private isOver = false;
  private wake = (): void => {};
  private readonly onData = (bytes: Buffer): void => {
    this.read = Buffer.concat([this.read, bytes]);
    this.wake();
  };
  private readonly onOver = (): void => {
    this.isOver = true;
    this.wake();
  };

  constructor(
    private readonly socket: Socket,
    private readonly isSecure: boolean,
    private readonly until: number,
  ) {
    socket.on("data", this.onData).on("end", this.onOver).on("close", this.onOver).on("error", this.onOver);
  }

  /** Leaves the connection to whoever goes on with it. An error of it is heard still, or it would end the app. */
  letGo(): void {
    this.socket.off("data", this.onData).off("end", this.onOver).off("close", this.onOver);
  }

  write(bytes: Uint8Array): void {
    this.socket.write(bytes);
  }

  /** The reply: nothing of it is there before all of it is. */
  async reply(hasBody: boolean): Promise<Reply> {
    let left = MOST_HEAD;
    for (;;) {
      const { head, size } = await this.head(left);
      left -= size;
      // `100 Continue` and `103 Early Hints` say that the reply is still to come; nobody asked for 101.
      if (head.status === 101) throw new Lost("broken");
      if (head.status < 200) continue;
      const isEmpty = !hasBody || head.status === 204 || head.status === 304;
      const body = isEmpty ? Buffer.alloc(0) : await this.body(lengthOf(head));
      if (body.length > 0 && !isPlain(head)) throw new Lost("text");
      return { status: head.status, body: textOf(body) };
    }
  }

  private async head(most: number): Promise<{ head: Head; size: number }> {
    for (;;) {
      const end = this.read.indexOf("\r\n\r\n");
      if ((end < 0 ? this.read.length : end + 4) > most) throw new Lost("size");
      if (end >= 0) return { head: headOf(this.take(end + 4).toString("latin1", 0, end)), size: end + 4 };
      if (!(await this.more())) throw new Lost("broken");
    }
  }

  private async body(length: number | "chunked" | "until the end"): Promise<Buffer> {
    if (length === "chunked") return this.chunks();
    if (length === "until the end") {
      // Whoever stands between the two can end the connection, and what TLS would say of that is told to nobody here.
      if (this.isSecure) throw new Lost("broken");
      while (await this.more()) if (this.read.length > MOST_BODY) throw new Lost("size");
      if (this.read.length > MOST_BODY) throw new Lost("size");
      return this.take(this.read.length);
    }
    if (length > MOST_BODY) throw new Lost("size");
    return this.exactly(length);
  }

  private async chunks(): Promise<Buffer> {
    let body = Buffer.alloc(0);
    let all = 0;
    // What stands behind a size and behind the last chunk is told to nobody, and has as much room as a head, all together.
    let left = MOST_HEAD;
    for (let number = 1; ; number++) {
      if (number % CHUNKS_AT_ONCE === 0) await this.pause();
      const line = await this.line(left + MOST_SIZE);
      const [, digits] = /^([0-9A-Fa-f]{1,8})(?:[ \t]*;[^\0\r\n]*)?$/.exec(line) ?? [];
      if (digits === undefined) throw new Lost("broken");
      left -= line.length - digits.length;
      const size = Number.parseInt(digits, 16);
      if (left < 0 || all + size > MOST_BODY) throw new Lost("size");
      if (size === 0) break;
      const chunk = await this.exactly(size);
      if (all + size > body.length) {
        const more = Buffer.alloc(Math.max(2 * body.length, all + size));
        body.copy(more, 0, 0, all);
        body = more;
      }
      // A copy: a part of what came would keep all of that.
      chunk.copy(body, all);
      all += size;
      if ((await this.exactly(2)).toString("latin1") !== "\r\n") throw new Lost("broken");
    }
    for (let line = "-"; line !== ""; left -= line.length + 2) line = await this.line(left);
    return body.subarray(0, all);
  }

  /**
   * Others have their turn, and take what they like of the time. Nothing more comes meanwhile, or a reply without an end
   * would come faster than it is read.
   */
  private async pause(): Promise<void> {
    this.socket.pause();
    await Bun.sleep(0);
    if (performance.now() >= this.until) throw new Lost("time");
    this.socket.resume();
  }

  private async line(most: number): Promise<string> {
    for (;;) {
      const end = this.read.indexOf("\r\n");
      if ((end < 0 ? this.read.length - 1 : end + 2) > most) throw new Lost("size");
      if (end >= 0) return this.take(end + 2).toString("latin1", 0, end);
      if (!(await this.more())) throw new Lost("broken");
    }
  }

  private async exactly(size: number): Promise<Buffer> {
    while (this.read.length < size) if (!(await this.more())) throw new Lost("broken");
    return this.take(size);
  }

  private take(size: number): Buffer {
    const taken = this.read.subarray(0, size);
    this.read = this.read.subarray(size);
    return taken;
  }

  /** Waits until more bytes are there than were; false when none will come. */
  private async more(): Promise<boolean> {
    const had = this.read.length;
    while (this.read.length === had) {
      if (this.isOver) return false;
      const { promise, resolve } = Promise.withResolvers<void>();
      this.wake = resolve;
      await inTime(promise, this.until, "time");
    }
    return true;
  }

  /** Whether nothing came that nobody has read. */
  isRead(): boolean {
    return this.read.length === 0;
  }
}

/** What a promise gives, or `Lost` when it takes until then. */
async function inTime<T>(promise: Promise<T>, until: number, why: Why): Promise<T> {
  const late = Promise.withResolvers<never>();
  const timer = setTimeout(() => late.reject(new Lost(why)), Math.max(0, until - performance.now()));
  try {
    return await Promise.race([promise, late.promise]);
  } finally {
    clearTimeout(timer);
  }
}

const bare = (host: string): string => host.replace(/^\[|\]$/g, "");

/** Connects, through the proxy if there is one, and has TLS where the address asks for it. */
async function connectionTo(
  request: Request,
  proxy: Proxy | undefined,
  env: NodeJS.ProcessEnv,
  resolve: Resolve,
  until: number,
): Promise<Socket> {
  const { host, port } = proxy ?? request;
  const none: Why = proxy ? "proxy" : "address";
  // Looked up once: what is connected to is an address that was asked about, wherever the name leads a moment later.
  const addresses = isIP(bare(host)) === 0 ? await inTime(resolve(host), until, none) : [bare(host)];
  if (addresses.length === 0) throw new Lost(none);
  if (proxy === undefined && !request.isInside && !addresses.every(isPublic)) throw new Lost("inside");
  const plain = await firstOf(addresses, port, until, proxy ? "proxy" : "connect");
  if (!request.isSecure) return plain;
  try {
    if (proxy !== undefined) await tunnel(plain, request, proxy, until);
    return await secured(plain, bare(request.host), env, until);
  } catch (e) {
    plain.destroy();
    throw e;
  }
}

/** A connection to the first of the addresses that takes one. */
async function firstOf(addresses: readonly string[], port: number, until: number, none: Why): Promise<Socket> {
  for (const [i, address] of addresses.entries()) {
    // One that says nothing leaves time for the others.
    const share = (until - performance.now()) / (addresses.length - i);
    const socket = toPlain({ host: address, port });
    const { promise, resolve } = Promise.withResolvers<boolean>();
    socket.once("connect", () => resolve(true)).on("error", () => resolve(false));
    if (await inTime(promise, performance.now() + share, none).catch(() => false)) return socket.setNoDelay(true);
    socket.destroy();
  }
  throw new Lost(none);
}

/** Asks a proxy for a way to that machine, on which it sees nothing but bytes. */
async function tunnel(plain: Socket, request: Request, proxy: Proxy, until: number): Promise<void> {
  const to = `${request.host}:${request.port}`;
  const own = proxy.authorization === undefined ? "" : `Proxy-Authorization: ${proxy.authorization}\r\n`;
  const wire = new Wire(plain, false, until);
  wire.write(Buffer.from(`CONNECT ${to} HTTP/1.1\r\nHost: ${to}\r\n${own}\r\n`, "latin1"));
  const { status } = await wire.reply(false).catch((): Reply => ({ status: 0, body: "" }));
  wire.letGo();
  if (status < 200 || status >= 300 || !wire.isRead()) throw new Lost("proxy");
}

/** TLS on a connection, with whoever proves to be this host. */
async function secured(plain: Socket, host: string, env: NodeJS.ProcessEnv, until: number): Promise<Socket> {
  const ca = rootsOf(env);
  const { promise, resolve, reject } = Promise.withResolvers<void>();
  const socket = toSecure(
    { socket: plain, host, servername: isIP(host) === 0 ? host : "", ca, minVersion: "TLSv1.2" },
    resolve,
  );
  socket.on("error", (e: Error & { code?: string }) => {
    reject(new Lost(/CERT|SIGNATURE|ISSUER|CRL|SUBJECT/.test(e.code ?? "") ? "certificate" : "connect"));
  });
  socket.on("close", () => reject(new Lost("connect")));
  await inTime(promise, until, "connect");
  // It is asked for above; nobody goes on without it, whatever a runtime makes of the options.
  if (!socket.authorized) throw new Lost("certificate");
  return socket;
}

/** The certificates that are trusted: those of the file that `SSL_CERT_FILE` names, else the system's. */
function rootsOf(env: NodeJS.ProcessEnv): string {
  const file = env.SSL_CERT_FILE || ROOTS.find((path) => existsSync(path));
  try {
    return readFileSync(file ?? "", "utf8");
  } catch {
    throw new Lost("certificate");
  }
}

// ---- what comes back ----

/** The names in lower case, in the order in which they came. */
interface Head {
  readonly status: number;
  readonly headers: readonly (readonly [string, string])[];
}

function headOf(text: string): Head {
  const [first = "", ...lines] = text.split("\r\n");
  const [, status] = /^HTTP\/1\.[01] ([1-5][0-9]{2})(?: [^\0\r\n]*)?$/.exec(first) ?? [];
  if (status === undefined) throw new Lost("broken");
  if (lines.length > MOST_HEADERS) throw new Lost("size");
  const headers = lines.map((line): [string, string] => {
    const [, name, value] = /^([A-Za-z0-9!#$%&'*+\-.^_`|~]+):([^\0\r\n]*)$/.exec(line) ?? [];
    if (name === undefined || value === undefined) throw new Lost("broken");
    return [name.toLowerCase(), value.replace(/^[ \t]+|[ \t]+$/g, "")];
  });
  return { status: Number(status), headers };
}

/** Where the body ends. What says so in two ways could be read in two ways, and is broken. */
function lengthOf({ headers }: Head): number | "chunked" | "until the end" {
  const all = (name: string) => headers.flatMap(([n, value]) => (n === name ? [value] : []));
  const [sizes, codings] = [all("content-length"), all("transfer-encoding")];
  if (sizes.length === 0 && codings.length === 0) return "until the end";
  if (sizes.length === 0 && codings.length === 1 && codings[0]?.toLowerCase() === "chunked") return "chunked";
  if (codings.length > 0 || sizes.length !== 1 || !/^[0-9]{1,15}$/.test(sizes[0] ?? "")) throw new Lost("broken");
  return Number(sizes[0]);
}

function isPlain({ headers }: Head): boolean {
  return headers.every(([name, value]) => name !== "content-encoding" || value.toLowerCase() === "identity");
}

function textOf(body: Buffer): string {
  try {
    return new TextDecoder("utf-8", { fatal: true, ignoreBOM: true }).decode(body);
  } catch {
    throw new Lost("text");
  }
}
