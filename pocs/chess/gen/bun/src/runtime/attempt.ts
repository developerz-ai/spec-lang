// The spec-lang runtime of the TypeScript printer: how a call ended, as a value: what `try_call` gives.

import { outcome } from "./failure.ts";
import { once, Type } from "./types.ts";
import { type FailureValue, failure, failureOf, failureValue } from "./world.ts";

export type Attempt<T> =
  | { readonly kind: "Ok"; readonly value: T }
  | { readonly kind: "Err"; readonly error: FailureValue };

/** The call's value, or the failure it ended with. A stop is not caught. */
export function tryCall<T>(call: () => T): Attempt<T> {
  const ended = outcome(call);
  return ended.ok ? { kind: "Ok", value: ended.value } : { kind: "Err", error: failureValue(ended.failure) };
}

/** What it gave, or its failure once more. */
export function unwrap<T>(gave: Attempt<T>): T {
  if (gave.kind === "Ok") return gave.value;
  throw failureOf(gave.error);
}

export class AttemptType<T> extends Type<Attempt<T>> {
  readonly key: string;
  constructor(readonly of: Type<T>) {
    super();
    this.key = `Result[${of.key}]`;
  }
  compare(a: Attempt<T>, b: Attempt<T>): number {
    if (a.kind === "Ok") return b.kind === "Ok" ? this.of.compare(a.value, b.value) : -1;
    return b.kind === "Ok" ? 1 : failure.compare(a.error, b.error);
  }
  show(v: Attempt<T>): string {
    return v.kind === "Ok" ? `Ok(${this.of.show(v.value)})` : `Err(${failure.show(v.error)})`;
  }
}

export function attempt<T>(of: Type<T>): AttemptType<T> {
  return once(`Result[${of.key}]`, () => new AttemptType(of));
}
