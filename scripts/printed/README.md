# Does the gate of a printed project see a mistake

`spec-lang build` prints an app with a `bin/check`, which whoever takes the code over has as their gate ([what it asks](../../src/crates/emit/README.md#what-a-printed-gate-asks)). `run.ts` prints the app of `src/corpus/app-store` and the program `src/corpus/f02-sums`, sees their gates green, and then plants the mistakes of [`faults.ts`](faults.ts), one at a time. A gate has seen one when it is red **and** says the sentence that names the place.

```bash
bun scripts/printed/run.ts ts ruby                  # the leg `printed`
bun scripts/printed/run.ts rust cpp                 # the leg `printed-built`: these compile the project anew for each mistake
bun scripts/printed/run.ts cpp --only "test"        # the mistakes with that in their names
```

[`apps.ts`](apps.ts) prints apps of several shapes in the same legs and sees their gates green: the runtimes' tests ask the app that they are printed into, whose first command may have a label or a default, which may have one command or none, and a state that no store takes. It asks too what each is called, one without `@bin`, one with a `.` in its name and one with a digit first: each is started as `spec-lang build` says, and given its store and its log by the variables, from `sh`. The file, the name in the help and the variables have to be of one name.

Planted are a wrong operator in a rule, a test and a law taken out, all checks taken out, a file of tests or a lock of the runtimes gone wrong, an app that ends at once, an unused name, another layout and a wrong type: each where the language has something that asks for it. A mistake whose text does not stand exactly once in what is printed ends the run: a printer that prints otherwise has to be followed here.

## Limits
- One small app that keeps a store: no server, no window, nothing that waits.
- What the gates are known not to see is [said there](../../src/crates/emit/README.md#what-a-printed-gate-asks), and not planted.
