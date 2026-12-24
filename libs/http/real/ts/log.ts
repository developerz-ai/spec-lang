// The `http` library's runtime for TypeScript (libs/http/real/ts): a line for each request on standard error. It has no value
// that somebody sent but who they are, so none with a label.

import { writeAll } from "../cli/shell.ts";
import { quote } from "../cli/store/codec.ts";
import type { Answer } from "./answer.ts";
import type { Route } from "./routes.ts";
import { calledOf } from "./routes.ts";

/** What is known of a request when it is answered. */
export interface Asked<W> {
  readonly method: string;
  route?: Route<W> | undefined;
  /** The caller, as JSON. */
  by?: string | undefined;
  /** The code of a stop: `E-CLAIM`. */
  stop?: string | undefined;
}

export function note<W>(asked: Asked<W>, answer: Answer, at: Date, ms: number): void {
  const { method, route, by, stop } = asked;
  const members = [
    `"at":${quote(at.toISOString())}`,
    `"method":${quote(method)}`,
    ...(route === undefined ? [] : [`"path":${quote(route.path)}`, `"call":${quote(calledOf(route.asks).id)}`]),
    ...(by === undefined ? [] : [`"by":${by}`]),
    `"status":${answer.status}`,
    ...(answer.error === undefined ? [] : [`"error":${quote(answer.error)}`]),
    ...(stop === undefined ? [] : [`"stop":${quote(stop)}`]),
    `"ms":${ms.toFixed(1)}`,
  ];
  writeAll(2, `{${members.join(",")}}\n`);
}
