// The `http` library's runtime for TypeScript (libs/http/real/ts): what an answer is. libs/http/README.md has the tables.

import * as rt from "../../runtime/index.ts";
import { encode, quote } from "../cli/store/codec.ts";
import type { StoreError } from "../cli/store/store-error.ts";

export interface Answer {
  readonly status: number;
  /** JSON; none for a status that has no body. */
  readonly body?: string;
  readonly headers?: Readonly<Record<string, string>>;
  /** The name of what went wrong, for the log. */
  readonly error?: string;
}

/** `{"error":"Taken", ..}`: the members after the name are JSON. */
export function wrong(
  status: number,
  error: string,
  members: Readonly<Record<string, string>> = {},
  headers: Readonly<Record<string, string>> = {},
): Answer {
  const more = Object.entries(members).map(([name, json]) => `,${quote(name)}:${json}`);
  return { status, error, body: `{"error":${quote(error)}${more.join("")}}`, headers };
}

const AGAIN = { "Retry-After": "1" } as const;

/** What the table of refusals says of the errors of the language; any other is the program's. */
const OWN: Readonly<Record<string, readonly [number, string]>> = {
  Missing: [404, "NotFound"],
  NotFound: [404, "NotFound"],
  Forbidden: [403, "Forbidden"],
  Contended: [503, "Contended"],
};

/** What the program says of its errors, by name. */
type Errors = rt.Answers["errors"];

/** What whoever is refused can be told. */
export interface Told {
  readonly errors: Errors;
  readonly sentence: (error: rt.FailureValue) => string | undefined;
}

export const toldOf = <W>(app: rt.App<W>): Told => ({
  errors: answersOf(app).errors,
  sentence: (error) => rt.sentenceOf(app, error),
});

/** What the compiler says of an app for whoever asks from outside. */
export function answersOf<W>({ answers }: rt.App<W>): rt.Answers {
  return answers ?? rt.stop("E-RUNTIME", "the app was not printed for a library that answers");
}

export function replied(reply: rt.Reply, result: rt.Type, told: Told): Answer {
  if (reply.kind === "Err") return refused(reply.error, told);
  if (isUnit(result)) return { status: 204 };
  return { status: 200, body: encode(result, reply.value, "whole") };
}

function isUnit(t: rt.Type): boolean {
  return t instanceof rt.UnitType || (t instanceof rt.AliasType && isUnit(t.of));
}

/** What an error of the program is answered with: its status, and the name that is said. */
export function statusOf(name: string, errors: Errors): readonly [number, string] {
  const own = errors[name]?.status;
  return own === undefined ? (OWN[name] ?? [409, name]) : [own, name];
}

function refused(error: rt.FailureValue, { errors, sentence }: Told): Answer {
  const { name, data } = error;
  const [status, said] = statusOf(name, errors);
  const fields = said === name ? (errors[name]?.data ?? []) : [];
  const members = fields.map((f, i) => `${quote(f.name)}:${encode(f.type, data[i], "whole")}`);
  const why = sentence(error);
  const more = {
    ...(members.length === 0 ? {} : { data: `{${members.join(",")}}` }),
    ...(why === undefined ? {} : { why: quote(why) }),
  };
  return wrong(status, said, more, status === 503 ? AGAIN : {});
}

/** The store took nothing, so nothing was done. */
export function unstored(error: StoreError): Answer {
  return error === "full" ? wrong(507, "Full") : wrong(503, "Contended", {}, AGAIN);
}
