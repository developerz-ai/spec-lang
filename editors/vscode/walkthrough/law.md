In `cards.slg`, take the line `@guard(from != to else SameCard)` out of the rule `join`, and save.

The test still passes. The law `no_stamp_is_lost` turns red, and nobody wrote the run that breaks it: the interpreter
looked for one and made it as small as it could.

- **Hover** over the law to read that run as a story.
- **Ctrl+.** on it: *Keep this run as a test* writes it below the law, and *Show the run that breaks this* opens it beside
  the program.
