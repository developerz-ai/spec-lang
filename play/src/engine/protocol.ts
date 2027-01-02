// The JSON of src/crates/play, typed. The crate writes it; `test/engine.test.ts` checks every example against these shapes.

/** One file of a program. Its path names the module: `todo/board.slg` is `todo.board`. */
export type Source = { path: string; text: string };

/** A part of one file, in UTF-16 code units, as a JavaScript string counts. */
export type Place = { file: string; from: number; to: number };

export type Edit = { place: Place; text: string };

/** One way to answer a diagnostic. No edits: the author writes it. */
export type Fix = { does: string; edits: Edit[] };

export type Diagnostic = {
  severity: "error" | "warning" | "failure" | "blocked";
  code: string;
  message: string;
  /** Which limit ended the run. */
  limit?: "steps" | "depth" | "turns" | "size" | "kept";
  place: Place | null;
  decl?: string;
  at?: string;
  expected?: string;
  found?: string;
  /** What made an `assert` false, a line each: `found 2 < 2`. */
  saw?: string[];
  /** Of a law: among more, how many calls its trace had when it was found, and how many are left. */
  counterexample?: { shrunk: [number, number] };
  fixes: Fix[];
  notes: string[];
};

export type UnitKind = "case" | "test" | "property" | "law";

/** A declaration that has checks: a table, a test, a property or a law. */
export type Unit = { decl: string; name: string; kind: UnitKind; place: Place; why?: string };

/** `stage` is the last one reached: a program with errors stops at `parse` or `check`. */
export type Opened = { stage: "parse" | "check" | "ready"; diagnostics: Diagnostic[]; units: Unit[] };

export type Check = {
  kind: UnitKind;
  decl: string;
  label: string;
  status: "pass" | "fail" | "blocked";
  evidence: string;
  diagnostic?: Diagnostic;
};

/** Every check of one unit, and the first broken one to step through. */
export type Ran = { checks: Check[]; replay?: Replay };

/** A value, and its fields when it is a record or a variant that has some. */
export type Shown = { text: string; head?: string; fields?: { name: string; text: string }[] };

export type Row = { key?: string; value: Shown };

/** One place of the world: a state, or what a library's pretend holds. */
export type Cell = { owner: string; name: string; holds: "map" | "set" | "list" | "one"; rows: Row[] };

export type World = Cell[];

export type Reply = { ok: boolean; text: string };

/** One statement of a rule's body, what it bound or how it failed, and the world after it. */
export type Line = { text: string; place: Place; bound?: string; failed?: string; world: World };

/** One call of a trace, or one statement of a test. */
export type Step = {
  call: string;
  place: Place;
  reply?: Reply;
  inside: Line[];
  world: World;
  /** It only leads to where the trace starts. */
  lead: boolean;
  /** The claim is false after it. */
  broke: boolean;
};

/** What an `all` failed at: the call a step is of, the call a world is after (0: the start), or a value. */
export type Element = { name: string } & ({ step: number } | { world: number } | { value: string });

/** Why a law is false: the innermost claim, where, and what its sides came to. */
export type Why = {
  at: Element[];
  given: string[];
  claim: string;
  place: Place;
  sides: { text: string; value?: string }[];
};

export type Replay = {
  /** The first world: the initial one, a random one the types and laws allow, or a test's `@given`. */
  from: "initial" | "allowed" | "given";
  start: World;
  steps: Step[];
  with: { name: string; text: string }[];
  why?: Why;
};

/** A small wrong edit to the program. */
export type Break = { decl: string; does: string; edits: Edit[] };

/** What comes of one: the program does not load with it, a green check fails, or none does. */
export type Tried = "refused" | "caught" | "unseen";
