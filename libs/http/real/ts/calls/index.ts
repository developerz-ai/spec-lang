// The `http` library's runtime for TypeScript (libs/http/real/ts): what a task asks of another machine by `http.call`.
// libs/http/README.md, "How a call leaves", says it for every language.

import { createHash, createHmac } from "node:crypto";
import type * as rt from "../../../runtime/index.ts";
import { toLog } from "../../cli/shell.ts";
import { quote } from "../../cli/store/codec.ts";
import { isPublicHost } from "./address.ts";
import { exchange, Lost, type Request } from "./client.ts";

interface Call {
  readonly url: string;
  readonly method: { readonly kind: string };
  readonly body: string;
  readonly headers: rt.OrdMap<string, string>;
  readonly bearer: rt.Option<string>;
  readonly keys: rt.OrdMap<string, string>;
  readonly signed: rt.Option<string>;
  readonly inside: boolean;
}

/** What a token may have in a header: printable ASCII, and no space at an end, which nobody would read. */
const TOKEN = /^[!-~](?:[ -~]*[!-~])?$/;
const NAME = /^[A-Za-z0-9!#$%&'*+.^_`|~-]+$/;
const VALUE = /^(?:[!-~](?:[\t -~]*[!-~])?)?$/;
/** What stands here, or says who asks, or would change where the request ends: no name that a program gives. */
const OWN: ReadonlySet<string> = new Set([
  "host",
  "connection",
  "content-length",
  "transfer-encoding",
  "accept-encoding",
  "expect",
  "te",
  "trailer",
  "upgrade",
  "proxy-authorization",
  "webhook-id",
  "webhook-timestamp",
  "webhook-signature",
]);
/** These carry a secret, so they come from `bearer` and `keys`. */
const SECRET: ReadonlySet<string> = new Set(["authorization", "cookie"]);

const calls: NonNullable<rt.Library["calls"]> = {
  // It is over at once and nothing leaves by it, so whoever is killed before `http.answer` has asked nobody.
  "http.send": async () => ({ value: undefined }),
  "http.refuse": async (key, [call, why]) => {
    tell(call as Call, key, (why as { readonly kind: string }).kind === "Inside" ? "inside" : "request", 0);
    return undefined;
  },
  "http.answer": async (key, [permitted]) => {
    const { call } = permitted as { readonly call: Call };
    const began = performance.now();
    try {
      const { status, body } = await exchange(requestOf(call, idOf(key), Math.floor(Date.now() / 1000)));
      return { value: { status: BigInt(status), body } };
    } catch (e) {
      if (!(e instanceof Lost)) throw e;
      tell(call, key, e.why, performance.now() - began);
      return undefined;
    }
  },
};

/** Only an app that calls somebody has it. */
export const httpCalls: rt.Library = { name: "http", calls };

/** The same each time this step of this run is asked again, and of no other step, run or store. */
function idOf({ run, store }: rt.Key): string {
  return createHash("sha256").update(`${store}/${run}`).digest("hex").slice(0, 32);
}

/**
 * What `permit` of libs/http/contract.slg asks of all but the host, once more where a request leaves: whoever comes here by
 * another way writes no header line of their own and sends no secret in the clear. scripts/strangers/requests.ts asks
 * both the same.
 */
function mayLeave({ url, method, body, headers, bearer, keys, inside }: Call): boolean {
  const { scheme, all } = addressOf(url);
  const isPlain = scheme === "http";
  const given = [...headers.keys(), ...keys.keys()];
  const names = given.map((name) => name.toLowerCase());
  const tokens = [...(bearer.kind === "none" ? [] : [bearer.value]), ...keys.values()];
  return (
    (isPlain || scheme === "https") &&
    !all.includes("@") &&
    (method.kind !== "Get" || body === "") &&
    given.every((name) => NAME.test(name)) &&
    !names.some((name) => OWN.has(name)) &&
    new Set(names).size === names.length &&
    [...headers.keys()].every((name) => !SECRET.has(name.toLowerCase())) &&
    [...headers.values()].every((value) => VALUE.test(value)) &&
    tokens.every((token) => TOKEN.test(token)) &&
    (!isPlain || inside || tokens.length === 0)
  );
}

/** What leaves, or `Lost` where it may not. `seconds`: the time that a signature is of. */
function requestOf(call: Call, id: string, seconds: number): Request {
  if (!mayLeave(call)) throw new Lost("request");
  const { scheme, host, port, target } = addressOf(call.url);
  // Before a name is looked up, and before a proxy is asked, who looks it up itself.
  if (!call.inside && !isPublicHost(host)) throw new Lost("inside");
  const own = [...call.headers.entries(), ...call.keys.entries()].map(({ key, value }): [string, string] => [
    key,
    value,
  ]);
  const given = (name: string) => own.find(([n]) => n.toLowerCase() === name)?.[1];
  const method = call.method.kind.toUpperCase();
  const body = Buffer.from(call.body);
  const headers: [string, string][] = [["Connection", "close"]];
  if (given("user-agent") === undefined) headers.push(["User-Agent", "spec-lang"]);
  if (method !== "GET") {
    if (body.length > 0 && given("content-type") === undefined)
      headers.push(["Content-Type", "text/plain; charset=utf-8"]);
    headers.push(["Content-Length", `${body.length}`]);
    if (given("idempotency-key") === undefined) headers.push(["Idempotency-Key", id]);
  }
  if (call.bearer.kind === "Some") headers.push(["Authorization", `Bearer ${call.bearer.value}`]);
  if (call.signed.kind === "Some") {
    const name = given("idempotency-key") ?? id;
    const signature = createHmac("sha256", Buffer.from(call.signed.value.slice("whsec_".length), "base64"))
      .update(`${name}.${seconds}.`)
      .update(body)
      .digest("base64");
    headers.push(["Webhook-Id", name], ["Webhook-Timestamp", `${seconds}`], ["Webhook-Signature", `v1,${signature}`]);
  }
  const isSecure = scheme === "https";
  return {
    method,
    isSecure,
    host,
    port: port ?? (isSecure ? 443 : 80),
    target,
    headers: [...headers, ...own],
    body,
    isInside: call.inside,
  };
}

/** The parts of an address, which a `Url` writes in one way. */
interface Address {
  readonly scheme: string;
  /** What stands between the scheme and the path, a name and a password too. */
  readonly all: string;
  /** The host and the port as they stand in it. */
  readonly at: string;
  readonly host: string;
  readonly port: number | undefined;
  /** The path and the query. */
  readonly target: string;
}

/** By hand: `URL` forgets a `?` with nothing behind it. */
function addressOf(url: string): Address {
  const [, scheme = "", all = "", target = ""] = /^([^:]*):\/\/([^/?#]*)([^#]*)/.exec(url) ?? [];
  // One with a name and a password in it does not leave, but the line that says so has its host.
  const at = all.slice(all.lastIndexOf("@") + 1);
  const [, host = "", port] = /^(.*?)(?::([0-9]+))?$/.exec(at) ?? [];
  return { scheme, all, at, host, port: port === undefined ? undefined : Number(port), target };
}

/** Why no reply came, for whoever runs the app. No path, no query, no header and no body: each may be a secret. */
function tell({ url }: Call, key: rt.Key, why: string, ms: number): void {
  const { scheme, at } = addressOf(url);
  const members = [
    ["at", new Date().toISOString()],
    ["calls", `${scheme}://${at}`],
    ["task", key.run.slice(0, key.run.indexOf("/"))],
    ["key", idOf(key)],
    ["why", why],
  ].map(([name = "", value = ""]) => `${quote(name)}:${quote(value)}`);
  toLog(`{${members.join(",")},"ms":${ms.toFixed(1)}}\n`);
}
