// The `http` library's runtime for TypeScript (libs/http/real/ts): the server. Bun reads HTTP; what a request may be and
// what its answer is, libs/http/README.md says for every language.

import * as rt from "../../runtime/index.ts";
import { DONE, EXIT, failure, type Output, storeFailure, toLog } from "../cli/shell.ts";
import { encode, quote } from "../cli/store/codec.ts";
import { isSystemError } from "../cli/store/system-error.ts";
import { LAST_MS, Late, waitOf } from "../cli/waits/main.ts";
import { Sender } from "../cli/waits/sender.ts";
import { type App, stopOf, Turns } from "../cli/waits/turn.ts";
import { type Answer, replied, type Told, toldOf, wrong } from "./answer.ts";
import { Desk, STOPPED, type Waiting } from "./desk.ts";
import { type Asked, note } from "./log.ts";
import {
  argumentsOf,
  bodyOf,
  givenByWords,
  isJson,
  isOfAnotherSite,
  keyOf,
  queryOf,
  Refused,
  targetOf,
} from "./request.ts";
import { type Found, find, type Param, type Route, type Routes, routesOf } from "./routes.ts";

export const SERVE =
  "serve [--host <address>] [--port <number>]  answers requests, at 127.0.0.1:8080 if it is not told where";

const HOST = "127.0.0.1";
const PORT = 8080;

/** libs/http/README.md, Limits of a request. */
const MOST_BODY = 1024 * 1024;
const MOST_HEADERS = 100;
const PATIENCE_S = 10;
/** What Bun hands on and is no request: another method, and a `Host` that is none. */
const METHODS: ReadonlySet<string> = new Set([
  "GET",
  "HEAD",
  "POST",
  "PUT",
  "PATCH",
  "DELETE",
  "OPTIONS",
  "TRACE",
  "CONNECT",
]);
const HOSTS = /^[A-Za-z0-9\-._~%!$&'()*+,;=:[\]]*$/;
const MOST_AT_ONCE = 1024;
/** While the last answers go out it looks so often whether they have. */
const CLOSING_MS = 10;

export async function serve<W extends rt.Machine, V>(app: App<W, V>, args: readonly string[]): Promise<Output> {
  const at = whereOf(args);
  if (typeof at === "string") return failure(at, EXIT.usage);
  const turns: Turns<W, V> = new Turns(app, () => desk.ring(), 0);
  const { calls } = turns;
  const sender = new Sender(app.path, turns);
  const desk = new Desk(turns, sender);
  const door = new Door(routesOf(app.manifest), toldOf(app.manifest), desk);
  const stop = Promise.withResolvers<void>();
  /** Told to end, it waits so long for the calls to the outside that are out. */
  let end = 0;
  for (const signal of ["SIGINT", "SIGTERM"] as const) {
    process.on(signal, () => {
      if (!door.isClosing) end = performance.now() + LAST_MS;
      door.isClosing = true;
      calls.close();
      stop.resolve();
    });
  }
  const alone = await sender.stay(() => door.isClosing);
  if (!alone.ok) return storeFailure(alone.error, app.path ?? "");

  // What is due comes first, and a store that nobody can read is told before anybody asks.
  const first = await desk.first(() => door.isClosing);
  if (!first.ok) return storeFailure(first.error, app.path ?? "");
  if (first.left === undefined) return DONE;

  let server: ReturnType<typeof listen<W, V>>;
  try {
    server = listen(door, at);
  } catch (e) {
    if (isSystemError(e)) return failure(`cannot listen on ${at.host}:${at.port}: ${e.code}`, EXIT.refused);
    throw e;
  }
  toLog(`listening on ${server.url.origin}\n`);

  const late = new Late();
  let left = first.left;
  while (true) {
    late.say(left);
    const sent = sender.send(left.lines);
    if (!sent.ok) return storeFailure(sent.error, app.path ?? "");
    left = { ...left, lines: sent.value };
    // The connections have their turn between two of the world's, and an answer goes before what its call asks outside.
    await Bun.sleep(0);
    calls.goOut();
    if (door.isClosing) {
      if (door.isIdle && (!calls.isOut() || performance.now() >= end)) break;
      server.stop(false);
    }
    if (door.isClosing) await Bun.sleep(CLOSING_MS);
    else if (!left.more && desk.isEmpty && !turns.changed() && !calls.isReady())
      await desk.pause(waitOf(app.clock(), left.next), stop.promise);
    const turn = await desk.turn();
    if (!turn.ok) return storeFailure(turn.error, app.path ?? "");
    left = turn.left;
  }
  // Whoever comes now is refused, and does not stand in a line that nobody serves.
  const stopped = server.stop(false);
  sender.finish();
  await stopped;
  return DONE;
}

interface Where {
  readonly host: string;
  readonly port: number;
}

/** What the arguments say of where it listens, or what is wrong with them. */
function whereOf(args: readonly string[]): Where | string {
  const said = new Map<string, string>();
  for (let i = 0; i < args.length; i += 2) {
    const [flag = "", value] = [args[i], args[i + 1]];
    if (flag !== "--host" && flag !== "--port") return `unexpected argument "${flag}"`;
    if (value === undefined) return `${flag} needs a value`;
    if (said.has(flag)) return `${flag} given twice`;
    said.set(flag, value);
  }
  const port = said.get("--port") ?? String(PORT);
  if (!/^[0-9]{1,5}$/.test(port) || Number(port) > 65_535) return "--port: not a port";
  return { host: said.get("--host") ?? HOST, port: Number(port) };
}

function listen<W extends rt.Machine, V>(door: Door<W, V>, { host, port }: Where) {
  return Bun.serve({
    hostname: host,
    port,
    development: false,
    idleTimeout: PATIENCE_S,
    maxRequestBodySize: MOST_BODY,
    fetch: async (request, server) => {
      server.timeout(request, PATIENCE_S);
      const answer = await door.answer(request, () => server.timeout(request, 0));
      // The time that a call takes is not its reader's. What comes behind it is again.
      server.timeout(request, PATIENCE_S);
      return responseOf(answer, door.isClosing);
    },
  });
}

/** What Bun takes for a request and nobody else would: a status and no more, and what comes behind it is not read. */
const noRequest = (status: number): Answer => ({ status, headers: { Connection: "close" } });

/** Whoever asked has left, or took too long, before all of the request was there. */
class Gone extends Error {}

/** `isLast`: the connection ends with it. */
function responseOf({ status, body, headers = {} }: Answer, isLast: boolean): Response {
  const always = {
    "Cache-Control": "no-store",
    "X-Content-Type-Options": "nosniff",
    ...(isLast ? { Connection: "close" } : {}),
  };
  if (body === undefined) return new Response(null, { status, headers: { ...always, ...headers } });
  return new Response(body, { status, headers: { "Content-Type": "application/json", ...always, ...headers } });
}

/** Turns each request into a call, and what the call came to into an answer. */
export class Door<W extends rt.Machine, V> {
  /** The server ends when all that was asked is answered. */
  isClosing = false;
  private open = 0;

  constructor(
    private readonly routes: Routes<W>,
    private readonly told: Told,
    private readonly desk: Desk<W, V>,
  ) {}

  get isIdle(): boolean {
    return this.open === 0;
  }

  /** `read` is told when all of the request is there. */
  async answer(request: Request, read: () => void): Promise<Answer> {
    const began = performance.now();
    const at = new Date();
    const asked: Asked<W> = { method: request.method };
    this.open += 1;
    let answer: Answer;
    try {
      answer =
        this.open > MOST_AT_ONCE
          ? wrong(503, "Busy", {}, { "Retry-After": "1" })
          : await this.answered(request, asked, read);
    } catch (e) {
      // Nobody hears an answer, and what was not asked is no line of the log.
      if (e instanceof Gone) return noRequest(400);
      if (e instanceof Refused) answer = e.answer;
      else {
        asked.stop = stopOf(e);
        answer = STOPPED;
      }
    } finally {
      this.open -= 1;
    }
    note(asked, answer, at, performance.now() - began);
    return answer;
  }

  private async answered(request: Request, asked: Asked<W>, read: () => void): Promise<Answer> {
    const { headers } = request;
    // Bun takes a length that is given twice, when both say the same.
    if (/,/.test(headers.get("content-length") ?? "")) return noRequest(400);
    if ([...headers].length > MOST_HEADERS) return noRequest(431);
    if (!METHODS.has(request.method)) return noRequest(501);
    if (!HOSTS.test(headers.get("host") ?? "") || [...headers.values()].some((v) => v.includes("\x7f")))
      return noRequest(400);
    const { path, query } = targetOf(request.url);
    const found = find(this.routes, path);
    if (found === undefined) return wrong(400, "BadRequest", { why: quote("the path is not UTF-8, percent-encoded") });
    if (found.length === 0) return wrong(404, "NotFound");
    const allowed = { Allow: allow(found) };
    if (request.method === "OPTIONS") return { status: 204, headers: allowed };
    const method = request.method === "HEAD" ? "GET" : request.method;
    const [one] = found.filter((f) => f.route.method === method);
    if (one === undefined) return wrong(405, "MethodNotAllowed", {}, allowed);
    asked.route = one.route;
    if (method !== "GET" && isOfAnotherSite(headers)) return wrong(403, "CrossSite");
    // Bun gives none of it.
    if (method === "GET" && (Number(headers.get("content-length") ?? 0) > 0 || headers.has("transfer-encoding")))
      return wrong(400, "BadRequest", { why: quote("a GET has no body") });
    const bytes = await request.arrayBuffer().then(
      (body) => new Uint8Array(body),
      () => {
        throw new Gone();
      },
    );
    read();
    if (bytes.length > 0 && !isJson(headers.get("content-type")))
      return wrong(415, "UnsupportedMediaType", { why: quote("a body is Content-Type: application/json") });
    return this.desk.ask(new Asking(this.routes, one, this.told, asked, headers, bytes, query));
  }
}

function allow<W>(found: readonly Found<W>[]): string {
  const methods = found.map((f) => f.route.method as string);
  const all = ["OPTIONS", ...methods, ...(methods.includes("GET") ? ["HEAD"] : [])];
  return [...new Set(all)].sort().join(", ");
}

/** A request on its way to be a call: who asks is looked up in the world that the call meets. */
class Asking<W extends rt.Machine> implements Waiting<W> {
  answer: Answer | undefined;
  readonly reads: boolean;
  private readonly route: Route<W>;

  constructor(
    private readonly routes: Routes<W>,
    private readonly found: Found<W>,
    private readonly told: Told,
    private readonly asked: Asked<W>,
    private readonly headers: Headers,
    private readonly body: Uint8Array,
    private readonly query: string,
  ) {
    this.route = found.route;
    this.reads = this.route.asks.kind === "fn" || this.route.asks.rule.reads;
  }

  make(w: W, live: rt.Live<W> | undefined): void {
    try {
      this.answer = this.made(w, live);
    } catch (e) {
      if (!(e instanceof Refused)) throw e;
      this.answer = e.answer;
    }
  }

  stopped(code: string): void {
    this.asked.stop = code;
    this.answer = STOPPED;
  }

  private made(w: W, live: rt.Live<W> | undefined): Answer {
    const { asks, by } = this.route;
    // Who asks comes first: nobody else is told what is wrong with their request.
    const caller = by === undefined ? [] : [this.caller(w, by)];
    const values = [...caller, ...this.values().slice(caller.length)];
    if (asks.kind === "rule") {
      const { rule } = asks;
      const reply = live === undefined ? rt.reply(rule, w, values) : rt.replied(rule, live.call(rule, values));
      return replied(reply, rule.result, this.told);
    }
    const { fn } = asks;
    return replied(
      rt.tryCall(() => fn.call(w, values)),
      fn.result,
      this.told,
    );
  }

  /** The arguments, with nothing in the place of `by`. */
  private values(): readonly unknown[] {
    const query = queryOf(this.query);
    const body = bodyOf(this.body);
    const words = givenByWords(this.found.words, query);
    const given = (p: Param) => (p.from === "body" ? body.get(p.info.name) : words(p));
    return argumentsOf(this.route, given, { query: [...query.keys()], body: [...body.keys()] });
  }

  private caller(w: W, by: rt.ParamInfo): unknown {
    const said = keyOf(this.routes.callers, this.headers);
    const maybe = by.type instanceof rt.OptionType;
    if (said === undefined) {
      if (maybe) return rt.none;
      throw new Refused(this.unknown());
    }
    const { fn } = said.caller;
    const whose = rt.tryCall(() => fn.call(w, [said.key]) as rt.Option<unknown>);
    const found = whose.kind === "Ok" ? whose.value : rt.none;
    if (found.kind !== "Some") throw new Refused(this.unknown());
    const type = by.type instanceof rt.OptionType ? by.type.of : by.type;
    // An id says nothing of whoever has it, where no label says otherwise; any other value may be one that nobody writes down.
    if (type instanceof rt.IdType && !this.route.hidesCaller) this.asked.by = encode(type, found.value, "whole");
    return maybe ? found : found.value;
  }

  private unknown(): Answer {
    const names = this.routes.callers.map(({ keyIn }) =>
      keyIn.kind === "bearer" ? "Bearer" : `Key in="${keyIn.kind}"`,
    );
    return wrong(401, "Unauthorized", {}, { "WWW-Authenticate": names.join(", ") });
  }
}
