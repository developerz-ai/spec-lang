---
description: Two sides answer differently, or one answers wrongly: smallest program, who is right, the fix at its root, a check that keeps it.
argument-hint: <program or output that is wrong>
---

# /wrong-answer

The worst defect here is a wrong answer that nobody is told about. Treat a report of one as true until it is explained.

1. **See it.** `src/bin/corpus <program>` shows engine, LIR and printers check by check. By hand: `spec-lang test <dir> --json --digests`, and `spec-lang run`.
2. **Make it small.** Take away declarations, then branches, then values, as long as it stays wrong. Ten lines are usual.
3. **Who is right?** The card decides, then `25-grammar`, `30-type-rules`, `28-standard-library`; never the majority of the sides, and never the engine because it is the engine. The docs allow both: that is a question, answered in "Open choices" of `src/README.md`.
4. **Pin it** in `src/corpus/` or, when it should have been refused, in `src/golden/`, and see it red.
5. **Fix the cause.** Ask what else goes through the same line: a form beside this one, another printer that copied the mistake.
6. **Would a mutant of the fix be caught?** Undo one half of it and run the program again.

What is wrong: $ARGUMENTS
