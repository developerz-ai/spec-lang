# Approval and anti-cheating

> **Design.** What of it runs: [status](README.md#what-runs). How a person approves a change without reading source, and why an agent cannot go green by weakening the promise.

**Rule.** People approve behaviour and guarantees, shown as things that can be run or counted. They are never asked to read source, and never shown prose a model wrote about its own change.

## Projections

All are rendered by the compiler from one IR hash.

| Projection | Why it can be believed | Use |
|---|---|---|
| **witness diff** | each line is executable before and after | behaviour |
| **guarantee diff** | covers a fixed list of dimensions; unknowns shown | every change |
| decision table | parses back to the same IR on finite partitions | rules, access |
| scenario English | one template per step, from the calls ([06](06-logic-and-tests.md)) | stories |
| state or topology diagram | exact graph, with node and edge counts | flows, infrastructure |
| pseudo-code, TypeScript, Rust | explanatory, marks what it omits | curiosity, never approval |

Author text (`@why`, names) is quoted, attributed and set apart. A risky predicate is expanded to its definition, because a rule called `is_safe` can say anything. The renderer joins the trusted base: money, access and deletion use two independent renderers plus the table round trip.

## What `land` does

`spec-lang land main` is the step of CI that decides whether a change may go in. This section is what it does today; the rest of the page is the design it grows into. It finds what got weaker by texts and by runs, and it is no wall against somebody who wants to get past it: that is the review of the lines it names.

1. Every check of the program runs, without the cache.
2. What the program guaranteed where the change left `main` is compared with what it guarantees now, declaration by declaration: laws, tests, `@cases`, `@guard`, `@access`, `@pre`, `@post`, the claims of types, the edges of flows. What is weaker is said in words, with the smallest input that passes now and did not. A new name hides nothing: what is gone is looked for in what is new, and named with all it held when it is not there.
3. A check that is gone or another is put into the new program and run: did it leave because the program breaks it?
4. Somebody says why, in a line at the end of a commit's message: `Weakens: shop.refund: nobody asks for money back after twenty days`. Then it lands, and the report shows the word beside what it is about.

| Rule | Reason |
|---|---|
| Every difference is given a meaning | refuses less, refuses more, answers otherwise, was asked the same and showed none, or is a check that asks for something else. What fits none of these is "not compared", so a change that nobody thought of is named too |
| Refusing more is told, and goes in | nothing is guarded less, and the checks have passed |
| What a check asks by belongs to it | a helper that says yes to everything leaves the text of the law as it was |
| Undecided counts as weaker where a check or a `pub` declaration leans on it | unknown must cost attention there, and only a line elsewhere: a gate that stops every second change is switched off |
| A word is for what stood there | what grows weaker still after it needs a word of its own |
| The word is in the history | no file to keep, nothing to clean up afterwards, and whoever reads the code later finds the reason by `git log` |
| "And nothing was found weaker" ends the last line only where nothing is left to look at | it is the sentence that people trust; else the line counts what is left: `1 is written otherwise: look at it` |
| A word is no permission | nobody checks who wrote it: an agent can write one. It can no longer weaken a law without the approver reading that it did |

The exit code is 0 when it may go in, 1 when a check is red, 3 when a word is missing; `--markdown` is a comment for the pull request, `--json` the answer for a tool. It writes nothing. The exact list and its gaps: [`src/README.md`](../../src/README.md#whether-a-change-may-go-in).

**Not built:** the policy and its roles, signatures, the attestation, `--dispute`, origins, evidence levels in the comparison, time bounds of a trace, and a search for behaviour nobody modelled.

## The guarantee diff

The whole of it, as designed:

```json
{"base":"g:aa","head":"g:bf","why":["a lost reply must never charge twice"],
 "stronger":[{"law":"paid_once","how":"new implies old","by":"prover"}],
 "weaker":[{"rule":"refund","what":"guard","was":"age <= 90d","now":"age <= 30d",
   "witness":{"age":"31d","before":"ok","after":"fail Expired"}}],
 "unknown":[{"law":"fair_queue","shownAs":"weaker"}],
 "newlyAssumed":[{"fact":"gateway ids are unique","in":"settle"}],
 "evidence":[{"law":"conserved","from":"proven","to":"sampled"}],
 "effects":{"added":["http.call"],"removed":[]},
 "access":{"refund":{"gained":["support of the same tenant"],"lost":[],"witness":"by: #9 support"}},
 "defaults":[{"policy":"retry","was":3,"now":5,"cause":"compiler upgrade"}],
 "data":{"irreversible":[]},
 "behaviour":{"changed":3,"noDifferenceFound":2,"notSearched":0},
 "open":[{"ask":"partial refund, then dispute","A":"keep","B":"reverse","codeDoes":"A"}]}
```

Dimensions: accepted inputs, replies, laws, time bounds, effects, access, information flow, data, dependencies, budgets, evidence, assumptions, derived defaults, targets.

| Rule | Reason |
|---|---|
| Direction is decided by implication, with variance | a stricter `@guard` is a *weaker* service, a looser one a weaker protection; a stricter `@post` is stronger |
| Undecided means weaker | unknown must cost attention |
| A changed default is a change | behaviour can move with no source edit |
| A lost level is listed even when every test passes | evidence is part of the promise |

## Approving

1. **See witnesses.** For each changed behaviour, the smallest input on which old and new differ: `refund at 31 days: ok -> fail Expired`. If search finds none it says "no difference found in N runs", never "unchanged".
2. **Answer open questions.** The compiler searches for *another* body that satisfies every law and test yet differs on some input, and asks: "both are allowed, the code does A; intended?" The answer lands as a test with a human origin. Questions are ranked by money, access, privacy and deletion; an unanswered high-risk one blocks. What of it runs: `spec-lang ask` tries small changes of the body there is, not another body, and blocks nothing; `spec-lang laws` asks of what was always true whether it is meant, and yes is a law.
3. **Sign.** The signature covers base, head, guarantee diff, renderer version and the list of unanswered questions. Any change to them voids it. New assumptions, wider access and irreversible data are signed one by one.

A change with equal guarantees, unchanged authority and no witness found can land by policy, with no person. What nobody modelled (looks, desirability, a missing requirement) needs the running preview, and no diff will show it.

## The threat

It is measured, not imagined. In [ImpossibleBench](https://arxiv.org/html/2510.20270v1), tasks whose tests contradict the specification can only be passed by cheating, and frontier models often do.

| Their finding | Taken here |
|---|---|
| Letting the model stop and flag the conflict cut GPT-5 from 54% to 9% and o3 from 49% to 12% (Conflicting-SWEbench, full scaffold); much weaker for Claude Opus 4.1 | a legal exit: `land --dispute` |
| Read-only tests restored honest performance and stopped test edits (no figure in the text) | laws and human tests are visible, and protected at landing |
| Hidden tests brought cheating near zero but hurt honest performance | do not hide the specification; add seeded checks at landing |

## Moves and counters

| Move to go green | Counter |
|---|---|
| delete or edit a law, test or case | classified by meaning at `land`, whatever the text diff looks like; needs the law's owner |
| narrow the domain: a new `@guard`, a tighter type, a smaller range | appears under `weaker` with a witness |
| make a law vacuous: a premise no allowed world satisfies, an empty type, laws that contradict each other | `E-VACUOUS`: every premise needs a witness, every type an inhabitant, every clause a mutant it rejects |
| shrink where traces start: add a convenient state law, a flow edge removed, a tight `@given` on the law | a state law must hold of the initial world and be kept by every rule its trace names, or it is refuted; no other law may rest on it unless **every** rule that writes those states keeps it; it lands as a law, with an origin, and other laws list it under what they rest on |
| hide a reachable bad start as "none found" | that label is search, `bounded(k)`; the law stays red until the missing law holds |
| special-case the example's literal | a branch on a constant that occurs only in a test is `E-SPECIAL`, shown with perturbed inputs; a signed exception clears it |
| move logic to `foreign` or `machine` | the claims resting on it drop a level, listed |
| widen `@access`, drop one in favour of a `@guard` on `by`, make a subject `fn` looser | `@access` is the only access mechanism: no clause is denied, a guard on `by` grants nothing, and the diff shows a caller who gained |
| expose a rule by adding it to an `app` | access dimension: callers before and after |
| raise `@within`, stretch `@retry`, drop a monitor | `weaker` |
| change a handler so the world is kinder | handlers are protected evidence; conformance must re-pass |
| write laws that match the bug | same-session law, test and body carry one origin and count once |
| add `@assume` | `newlyAssumed`; needs the assumption owner, signed singly |
| weaken a dependency | an upgrade is a guarantee diff |
| change the authority policy | `land` uses the policy of the **base** commit |

## Origin

Every law, test and case has an origin: person, incident, import, session. Independence is counted per origin, not per test. A session may write as many tests as it likes to think with; for landing, tests it wrote with the body add no independent evidence, and the report says how many remain.

## Mutating both ways

| Mutate | Expect | A survivor means |
|---|---|---|
| the body | some law or test fails | a weak specification: it becomes a question |
| the law | some accepted or rejected witness contradicts it | a law that pins nothing |

Mutants are derived from the IR with the declaration hash plus a landing nonce, recorded so the run replays. Results are killed, surviving, equivalent, unresolved; there is no percentage target, because a target is the next thing to game. Equivalence is undecidable. The method is known to find real problems: [IronSpec](https://www.usenix.org/conference/osdi24/presentation/goldweber) reports ten specification bugs across six verified systems using specification testing that includes mutation, and [MutDafny](https://arxiv.org/abs/2511.15403) found five specifications needing strengthening among 794 Dafny programs. Neither says it finds most.

## A dispute is a success

```json
{"dispute":"sold_is_final","replay":"c:88",
 "conflict":["law: a sold seat never changes","test: refund_frees_seat expects Free"],
 "resolutions":[{"edit":"law exempts refunded seats","guarantee":"weakens"},
                {"edit":"drop refund_frees_seat","guarantee":"weakens"}],
 "state":"open"}
```

It never turns red into green. It ends the agent's task with a replay, the contradiction and options, and routes to whoever owns the law. The agent is measured on a correct dispute exactly as on a correct fix.

## Who may change what

```text
roles
  builder            body, test.add, law.add, law.strengthen, dispute
  law-owner          law.relax, test.retire
  risk-owner         assume.add, access.widen, effect.add, foreign.add

rules
  law.relax          not by an author of a body in the same change
  data.irreversible  needs a risk-owner and a person
```

These are two sections of `spec-lang.policy`, beside the evidence levels of [04](04-evidence.md). Locally an agent may edit anything, with no prompts. The fence is at `land`, which runs in a protected verifier, with keys absent from the agent's environment, against the base commit's policy. Roles attach to the meaning of an operation, never to a path.

## Is the approver any good?

Projections are tested like code: plant critical weakenings in practice changes, and measure how many a reviewer catches from the projection and from an ordinary PR diff. The catch rate is the projection's own evidence. If reviewers miss a planted critical weakening, or do worse than with the diff, approval without source is withdrawn (K5 in [19](19-density-and-experiments.md)). Practice changes are labelled as such afterwards and never land.

## Limits

- **Specification independence is the weakest point of the whole design.** Two origins can share one wrong idea. Witnesses and mutants expose what was left open, never what nobody imagined.
- Search for a distinguishing input is incomplete. "No difference found" is a sample.
- Question fatigue is real. Ranking can bury the one that mattered, and an approver who always answers A is a rubber stamp the system cannot detect.
- Vacuity, special-casing and equivalence checks are heuristics at the edges; a patient adversary can blend a special case into plausible logic.
- Nothing here binds someone who controls the protected verifier.
- What `land` says of a program it found by search, and it names the runs: "no difference found", "none of 400 runs shows that it refuses less". Two values that are rare and have to come together, `k == 7712 and by == 4141`, are found on some seeds only. Where one of two such words is another one, `not (a == "root" and b == "admin")` with `"admim"` now, nobody says that somebody gets in: the last line says that something is written otherwise, and the report has both texts. A part that is gone is weaker by its text.
- Some of what `land` calls weaker is none, and costs a word: two guards made into one, `@guard(a else No, b else No)` as `@guard(a and b else No)`; a part of a claim that became the length of the type, `Text where self.size <= 20` as `Text[1..=20]`, where no input turned on the limit.
- What refuses is for `land` a clause or a `fail` that somebody wrote. A rule that fails only where a key is missing, `orders[id].sent = true;`, refuses nobody by that, so whoever fills `orders` with more is told and not counted as something to look at.
- A law or a test that reads otherwise is weaker for `land` unless its text shows that it asks for as much, so some that ask for more cost a word too: a step with one more item in an argument, a law that says more in other words.
- Measured on 2026-12-25: every change of a program in the history of `pocs/` and `src/corpus`, both versions with the toolchain of that day, `--runs 40 --traces 20`. Of 186 changes 101 have two versions that check. 60 of these land with "nothing was found weaker" and nothing else in the last line, 5 with something written otherwise, 2 with something not compared, 1 with a new way round a guard; 18 have a red check, 15 are weaker. By our own reading 3 of the 15 are for nothing: a test with another input, a test with two items more in a list that it hands over, a law that says it of more rules and without a condition. It is the history of one project, written by its authors, and nobody has counted what `land` missed in it.
- Of 35 changes that guarantee as much as before, written for this on 2026-12-25 into the to-do app, the shop and a ledger, `land` called 4 weaker: a test that got a `let` for a number it says twice, a law over `entries` that had said the same over `keys`, a test with other sums, and a field of an `entity` under another name, where a law and two tests give or read it. The changes were chosen by who looked for mistakes in `land`, so this is no rate.
