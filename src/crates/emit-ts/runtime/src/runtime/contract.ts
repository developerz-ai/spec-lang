// The spec-lang runtime of the TypeScript printer: `@pre` and `@post`. One that does not hold stops the call: no
// `else` handles it.

import { orElse, Stop, stop } from "./failure.ts";

/** The call of `of`, a rule or a `fn` by its whole name, breaks this condition of its `@pre`. */
export function unowed(of: string, condition: string): never {
  throw new Stop("E-CLAIM-PRE", `the \`@pre\` of ${of} does not hold: ${condition}`, of);
}

/** What the call of `of` gave, or left, breaks this condition of its `@post`. */
export function unkept(of: string, condition: string): never {
  stop("E-CLAIM-POST", `the \`@post\` of ${of} does not hold: ${condition}`);
}

/** `old(e)`, which is read before every call. */
export function before<T>(of: string, value: () => T): T {
  return orElse(value, () => stop("E-CLAIM-POST", `an \`old(..)\` in the \`@post\` of ${of} fails before the body`));
}

/** What a rule that may call itself does behind its `@pre`: a call in it that breaks that `@pre` is its own mistake. */
export function ownCalls<T>(of: string, body: () => T): T {
  try {
    return body();
  } catch (e) {
    if (e instanceof Stop && e.of === of) stop(e.code, `${of} calls itself and breaks its own \`@pre\``);
    throw e;
  }
}
