# Findings

## Result

The program, its five laws and its examples pass. The rest is under way.

## Spec errors

| What | Status |
|---|---|
| The card says that a trace "starts from `@given`, or from any world its types, flows and laws allow". `@given` on a law is refused (`E-NOTE-PLACE`) | open. The program says it another way: `cluster.seen` holds the last world as text, and a law says that they agree, so no drawn world is ever a start |

## Surprises

- **A private rule is a start step.** A trace from a "reached" world begins with random calls of every rule of the module, private helpers too. A helper `rule take(no, turn: Turn)` was called with a turn nobody can take, and every law failed. Hence one rule, `happens`, and pure functions under it.
- **A type is the generator.** What is drawn follows from how a move is written, so a move is written to be drawn: `Pick` is any number and means one of the messages under way.
- **The property found two mistakes in the codec before a server ever spoke**: an empty cluster that was written and not read, and a term of 16 digits.

## Numbers

None yet.

## Verdict

Open.

## Limits

- One program, written by one session.
