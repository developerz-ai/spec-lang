// A mark that nobody else writes for each place in which a secret can stand, and where an app may have written one down.
// An exception of a library can bring any of them along: an address that it does not like, a header, a body.
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

const signature = btoa("SECRET-6-".padEnd(24, "x"));

/** By its place. */
export const MARKS = {
  bearer: "SECRET-1-",
  key: "SECRET-2-",
  path: "SECRET-3-",
  query: "SECRET-4-",
  body: "SECRET-5-",
  sign: `whsec_${signature}`,
  "reply's head": "SECRET-7-",
  "reply's body": "SECRET-8-",
  "proxy's password": "SECRET-9-",
  cookie: "SECRET-10-",
  header: "SECRET-11-",
} as const;
type Place = keyof typeof MARKS;

/** Each as it stands in what leaves, or in what somebody made of it. */
const SPELLINGS: Readonly<Record<string, string>> = {
  ...MARKS,
  "sign, read": "SECRET-6-",
  "proxy's password, in its header": btoa(`me:${MARKS["proxy's password"]}`).replace(/=+$/, ""),
};

/** What a file may have by libs/http/README.md, for the program keeps it: all of a call while it is out, and then what it
    writes into its states. */
type Kept = { readonly file: RegExp; readonly has: readonly Place[] };

const CALL: readonly Place[] = ["bearer", "key", "path", "query", "body", "sign", "reply's body"];
export const CALLER: readonly Kept[] = [
  { file: /^\.hooks\.json$/, has: CALL },
  // The next store of an app that was killed while it wrote it. Its owner alone can read it, as the store.
  { file: /^\.hooks\.json\.[0-9]+\.tmp$/, has: CALL },
];

/** Which marks are in the text, but for those that may be. */
function marksIn(text: string, may: readonly Place[] = []): string[] {
  return Object.entries(SPELLINGS).flatMap(([place, mark]) =>
    text.includes(mark) && !may.some((one) => place.startsWith(one)) ? [place] : [],
  );
}

/** What a process wrote on one of its streams, and what it was doing. */
export type Wrote = { readonly doing: string; readonly on: "stdout" | "stderr"; readonly text: string };

/** Begins an app as somebody who has no umask, which would hide that it makes a file for everybody. Its number is the shell's. */
export const UNMASKED = ["sh", "-c", 'umask 000; exec "$0" "$@"'];

/** Every place where one is written down that may not be: `the path, on stderr of get http://..`. */
export function leaks(dir: string, wrote: readonly Wrote[], kept: readonly Kept[]): string[] {
  const said = wrote.flatMap(({ doing, on, text }) => marksIn(text).map((place) => `the ${place}, on ${on} of ${doing}`));
  const files = readdirSync(dir).flatMap((name) => {
    const may = kept.filter(({ file }) => file.test(name)).flatMap(({ has }) => has);
    const inIt = marksIn(readFileSync(join(dir, name), "latin1"), may).map((place) => `the ${place}, in the file ${name}`);
    return [...marksIn(name).map((place) => `the ${place}, in the name of the file ${name}`), ...inIt];
  });
  return [...said, ...files];
}
