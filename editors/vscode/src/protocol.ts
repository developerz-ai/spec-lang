// What the server says to this client beside the Language Server Protocol, and the commands it takes.
import type { Range } from "vscode-languageclient/node";
import type { View } from "./draw/model.ts";

/** What the client says it hears, in the `experimental` part of its capabilities. */
export const HEARS = { specLang: { checks: true, story: true } };

export const CHECKS = "spec-lang/checks";
export const COVERAGE = "spec-lang/coverage";

export type Status = "pass" | "fail" | "blocked";

/** How one check ended; `row` is its place in a `@cases`. */
export type Ended = {
  row?: number;
  status: Status;
  evidence: string;
  message?: string;
  expected?: string;
  found?: string;
  at?: { uri: string; range: Range };
};

/** The checks that stand on one declaration. */
export type Checked = {
  decl: string;
  name: string;
  module: string;
  kind: string;
  uri: string;
  range: Range;
  rows: { label: string; range: Range }[];
  ended: Ended[];
};

/** Everything that is checked in a project, as its texts are now. */
export type Checks = { project: string; sound: boolean; running: boolean; checks: Checked[] };

/** A choice, and which ways the checks went at it. */
export type Point = { what: string; range: Range; went: string[]; missing: string[] };

export type Coverage = { project: string; files: { uri: string; points: Point[] }[] };

/** The commands of the server, each with the document it is about first. */
export type Commands = {
  "spec-lang.run": { takes: string[]; gives: null };
  "spec-lang.cover": { takes: []; gives: null };
  "spec-lang.story": { takes: [decl: string]; gives: { title: string; markdown: string } | null };
  "spec-lang.diagram": { takes: [kind: string, subject?: string]; gives: View };
};
