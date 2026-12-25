# Findings

## Result

- **Green:** `bin/check spec`: 20 checks, six laws of the shop among them, each from a world with goods, cards and two orders; `gen/` is what the source prints.
- **Green:** `bin/check apps`: the four servers give the engine's answers to 400 steps, alone and in turns on one store; 57 attacks; fifty customers at once; eight kills.

## Spec errors

What the docs or the toolchain had wrong, found by this program.

| # | Where | What | Status |
|---|---|---|---|
| 1 | `libs/errors`, the default status | a `fail` in a body was 500, so half of the refusals of a shop would have told its customers that the server is broken | fixed: any refusal is 409, 404 where it hides that something is there |
| 2 | [29](../../docs/idea/29-first-vocabularies.md), the status of a wrong parameter | said 422, while a body that is no JSON is 400: two codes for one mistake of a client | fixed: 400 for both |
| 3 | stores | held no `Id`, no `Token`, no decimal, no money and no text of a size: none of the states of a shop | fixed in the four languages, one table |
| 4 | printed Rust, an app with one timer | `vec![..]` built and pushed to, or lent, where an array does; three questions one in another | fixed: clippy finds nothing with warnings denied |
| 5 | printed Rust, a law that a `kind` brings | `Order_a_new_row_is_one_more` is no name for a function in Rust | fixed: `order_a_new_row_is_one_more` |
| 6 | an app that two libraries could run | the first one won, so an app with a server and a shell was given the shell | fixed: the one that builds on the other |

## Surprises

- **A guard that nobody missed.** With `status == Open` taken out of `pay`, every law held: the `flow` has no edge from `Paid`, so a second payment was refused all the same, by another name. The laws were right and the answer was wrong: a customer who had paid was told that their card had too little. It took a test that says `Closed`.
- **An id is not an order.** `mine` said "the newest last" and gave the orders by their ids, which are drawn, and no check asked. It sorts by the time now, and `the_newest_is_last` has ids that run against it. The comparison still sorts what it gets: the clock of the engine stands still between two orders, that of a server does not.
- **What has a label is compared less.** The engine shows a note as `?pii`, rightly. So the judge holds the servers against each other for it and not against the engine.
- **What I would have written.** `lines.total(it.count * price)`, with the price looked up once: `place` goes through the lines in a loop, because a line that fails has to say how many are left.

## Numbers

None are claimed. `crowd.ts` prints how long 600 requests took, on whatever machine it ran.

## Verdict

**The form fits.** 174 lines say what the shop does, and no line of them says how it listens. The servers were written once, for every program.

**What it did not ask.** One process holds the store at a time and all of it is in memory. A shop with more orders than that needs a database behind the same states, and this proof says nothing about one.

## Limits

- One program, one author.
- The attacks are the ones that its author knew. The parsers of the Rust, the C++ and the Ruby server are fuzzed by their own tests, with 200,000 changed requests, and 20,000 in Ruby; that of the other server is Bun's.
