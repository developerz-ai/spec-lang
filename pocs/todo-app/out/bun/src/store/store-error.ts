// Projected by hand from the store errors of the cli vocabulary (docs/cli-vocabulary.md, docs/contract.md section 2). Stand-in for spec-lang build output; change the spec, not this file.

/** Not a store of this app; with the state that only one of the two has, when the store is another app's or version's. */
export type Unreadable = "unreadable" | `unreadable: ${string}` | LaterFormat;

/** A store that a later spec-lang wrote, and what to do. */
export type LaterFormat = `format ${bigint}, ${string}`;

/** Why a store could not take part in a rule. `contended` is the language's `Contended`; the rest exit 3. */
export type StoreError = Unreadable | "unwritable" | "full" | "contended";
