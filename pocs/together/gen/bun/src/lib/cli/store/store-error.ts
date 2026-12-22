// The `cli` library's runtime for TypeScript (libs/cli/real/ts): the store of an app's world between runs.

/**
 * Why a store could not take part in a rule. `contended` is the language's `Contended`; the rest exit 3, and what
 * follows `unreadable: ` names the state that this app and the store do not both have.
 */
export type StoreError = "unreadable" | `unreadable: ${string}` | "unwritable" | "full" | "contended";
