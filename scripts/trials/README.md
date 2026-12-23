# Author trials

What [19](../../docs/idea/19-density-and-experiments.md) asks, as something that runs: an author who has never seen spec-lang gets the card and a task, writes a program, and is told what `spec-lang test` says until its own checks are green. Then checks it never saw are run. The control arm asks the same in TypeScript.

**No model has been put on trial.** What is here is the harness; it was run with a scripted model alone (`trials.test.ts`), and there is no result to quote.

```bash
bin/trial --model './ask-my-model' --task loans --out tmp/loans.json     # both arms, one run each
bin/trial --model './ask-my-model' --arm spec-lang --turns 5 --runs 5    # every task, five times
```

## The author

`--model` is a shell command. For each turn it gets the conversation on standard input and answers on standard output; it keeps nothing between turns.

| In, out | Form |
|---|---|
| in | `{"messages": [{"role": "user", "content": ".."}, {"role": "assistant", "content": ".."}, ..]}`, the last one from the user |
| out | a text; or `{"text": "..", "usage": {"input": 5120, "output": 830}}` |

Tokens are those the command counts. When a turn has none, the record says `null` for the trial: nothing here estimates them.

A file of an answer is a fence with its path, ```` ```slg loans.slg ````. Files that are not sent again stay.

**The author's code is run here**, in the TypeScript arm with all that this user may do. Put a model that you do not trust into a container.

## A record

| Member | Is |
|---|---|
| `task`, `arm`, `model`, `run` | what was asked of whom |
| `contextCharacters` | how long the card is; its tokens are in the first turn's `input` |
| `turns` | of each: the `files` it sent, its `usage`, whether the author's own checks were `green`, the `report` that went back |
| `tokens` | the sum over all turns, or `null` |
| `hidden` | the names of the hidden checks that `passed` and `failed` |
| `result` | `correct`; `wrong`: its own checks were green and a hidden one is not; `never green`: the turns ran out |
| `program` | the files as they were at the end |

`wrong` is the number that matters: the author was sure and mistaken.

## The tasks

A task is one JSON file in [`tasks/`](tasks): what somebody wants, in sentences; the calls that answer for it; the hidden checks as steps, `{"call": "lend", "with": [1, "ana"], "fails": "TooMany"}` and `{"after": "14d"}`. `arms.ts` writes them as spec-lang tests and as a TypeScript program, so both arms are asked the same. [`known/`](known) has an answer to each in both languages, and the gate runs both through the harness: a task that nobody can solve is a mistake of the task.

| Task | Asks for |
|---|---|
| `loans` | limits, a due time, which refusal comes first |
| `garage` | rounding up, a price with a cap |
| `poll` | one vote each, ties, who may close |
| `orders` | states and a deadline that nobody calls |
| `sums` | a parser: precedence, brackets, what is no sum |

## Limits

- **A pilot.** The tasks are small, written by the authors of the language, and public: a model may have read the answers. The sealed set of [19](../../docs/idea/19-density-and-experiments.md) is something else, and no claim can rest on these.
- Of the arms of 19 there is C, and a control plainer than A: TypeScript alone, without a framework. Missing are B, with property tests and tuned documents, and D, the same semantics as a library, which is the control that decides.
- Turns end when the author's own checks are green, so an author who writes few checks is done early and fails the hidden ones. That is meant, and it makes `turns` mean little without `result`.
- Undecided behaviours, review time, cost per accepted change and chains of changes are not measured.
- The TypeScript arm sees no lint and no property tests, and the reports of `tsc` and `bun test` go back as they are.
