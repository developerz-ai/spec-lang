// The `cli` library's runtime for TypeScript (libs/cli/real/ts): the store of an app's world between runs.

/**
 * Why a store could not take part in a rule. `contended` is the language's `Contended`; the rest exit 3. What follows
 * `unreadable: ` names the state that this app and the store do not both have; `run ` begins the one of a run that
 * another version of the program has to finish, and `format ` a later format than this program knows.
 */
export type StoreError =
  | "unreadable"
  | `unreadable: ${string}`
  | `run ${string}`
  | `format ${string}`
  | "unwritable"
  | "full"
  | "contended";
