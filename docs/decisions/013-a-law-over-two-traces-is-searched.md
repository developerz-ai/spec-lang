# 013 A law over two traces is searched

**Status:** accepted, 2026-12-23. The engine draws, judges and shrinks pairs, and the evaluator of the LIR and what the four printers print draw and judge the same ones where nothing happens but calls. Where more happens, the lowering refuses the law with `E-UNSUPPORTED`.

**Decision.** A law may compare two runs of the same rules, and `spec-lang test` looks for a pair that breaks it:

```slg
type Org = 1..=4;
state totals: Map[Org, Int];

rule bill(by: Org, total: 1..=99) = { totals[by] = (totals.get(by) else 0) + total; }
rule open(by: Org) -> Int = totals.get(by) else 0;

fn same_calls(a: Trace[bill | open], b: Trace[bill | open], o: Org) -> Bool =
  a.steps.filter(it.event.by == o).map(it.event) == b.steps.filter(it.event.by == o).map(it.event);
fn same_replies(a: Trace[bill | open], b: Trace[bill | open], o: Org) -> Bool =
  a.steps.filter(it.event.by == o).map(it.reply) == b.steps.filter(it.event.by == o).map(it.reply);

law isolated(a: Trace[bill | open], b: Trace[bill | open], o: Org) =
  same_calls(a, b: b, o: o) implies same_replies(a, b: b, o: o);
```

| Question | Answer |
|---|---|
| what `a` is | any trace, drawn as that of any law is |
| what `b` is | `a` from the same start, with one to four of its choices left out, changed in one argument, or others added between them |
| why not two traces of their own | the left side of `implies` would nearly never hold: two histories drawn apart look alike to nobody |
| where the law is asked | of the two as far as they had come after each choice, the start included, so of the empty pair too |
| chance | a call draws the same numbers and makes the same fresh ids in both, whatever was called before it |
| what the report says | `sampled(200 pairs of traces of up to 44 steps, the premise held of 195, 100 from lawful worlds)`. The premise is counted only once the two have parted: a run is always like itself. Held of none, it is `E-VACUOUS` |
| what is shown | the two side by side, shrunk together until what is left of the difference is what it takes, and a test for each |
| other rules in `b` than in `a` | refused with `E-TYPE-MISMATCH`, which names the rule; so is a third trace |
| the verdict | `sampled`, never `proven` and never `bounded`. What proves `@tenant(org)` is the check of the labels ([05](../idea/05-effects-and-trust.md)) |

**Why.** A run by itself cannot show that somebody learned something: `3` is a fine answer until another history, alike to who asks, gives `2`. Labels will prove that no such pair exists, and they are conservative, need the notes, and end where a body is foreign. Until they are there nothing asked the question at all, and beside them a search says something they cannot: these two runs, and this reply.

**Evidence.** Leaks planted in two small programs of bills, one numbered by each organisation and one for all, and once more with 1000 organisations and numbers instead of 4 and 9 or 20; seeds 1 to 6, 200 pairs, on 2026-12-23. The number is the pair that showed the leak.

| What a reply tells of the others | Found at pair |
|---|---|
| how many bills there are | 2 to 6; of 1000: 1 to 17 |
| the highest of all | 3 to 16; 1 to 24 |
| how many stand before one's own | 2 to 9; 1 to 10 |
| that somebody has this number | 6 to 67; 39 to 91 |
| `Taken` or `Forbidden` where nobody else's bill should show | 3 to 36; 1 to 28 |
| the same, but only for a bill of exactly 50 | not in any of the 12 runs |

The last row is what `sampled` means. At seed 0 every leak but that one was shown with three calls: what one organisation did, and the same question asked in both runs.

**Rejected.** *Leave it to the labels alone*, as [05](../idea/05-effects-and-trust.md) had it: then nobody can state isolation in a program without `@tenant`, or that two orders of the same calls end alike, and a mistake in the label check is noticed by nothing. *Draw `b` until the premise holds*: the premise is any expression, and a draw that waits for it looks at one kind of pair without saying so. *Find the premise in the law and steer by it*: a second meaning of the law, which can be wrong. *Two runs with chance of their own*: a reply with a random number would be a leak. *Call it `proven` when every pair of a small size holds*: that is a claim of a model checker, which this is not.

**Cost accepted.** What the two begin with is the same, so a secret that only the start holds is not found; it has to come in by a call. Pairs that differ in more than a few choices are not drawn.

**Revisit when** a leak that a real program had is not found within the default number of pairs, or when the label check is there and never disagrees with the search.

**Not claimed.** That a law which holds of all pairs is true. How often a leak of a real program is found: these were planted by a script, in programs of two and four rules, and it hangs on how many calls lie between what differs and who asks. A `fn` cannot give back the steps of a trace, for no type is called `Step` yet, so the law says its filter four times.
