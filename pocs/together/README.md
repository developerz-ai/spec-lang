# together: one text, many people, no server

> **What it proves.** The mistakes of such a text show only in an order of messages that no one thought of. Here every order is one trace, and the laws are asked of all that are drawn. One program in [`src/`](src/) becomes Rust, TypeScript, Ruby and C++; a program of each edits the same text through nothing but lines of text, and all end with the same bytes. The same questions, asked of five published algorithms, find a history that breaks four of them.

![Two editors with the wire between them cut: each side shows its own text, who typed what, and the changes that wait](web/page.png)

```bash
bin/check                                        # the gate: `spec`, `apps` or both
bun scripts/page.ts                              # web/dist/index.html: two editors and a wire to cut
bun scripts/company.ts --print                   # four people, four languages, one text
bin/together ruby play "1 edits 0 0 milk
2 hears 1
2 edits 4 0 , eggs
2 reads"                                         # one program plays a whole history
bun scripts/rivals.ts                            # asks five published algorithms the same questions
bun scripts/planted.ts                           # plants each mistake of planted/mistakes.json
```

At a shell, each person has a folder and a number, and passes on what the program prints by any way that carries text:

```bash
together open 1                       # in Ana's folder
together edit 0 0 "milk" >> ana.log   # prints 1.1 edit - - - milk
together open 2                       # in Ben's
together hear "$(cat ../ana/ana.log)"
together show
```

## The algorithm, and why this one

The text is a line of every character ever typed. Erased ones stay and are not shown, so a change can always name what it was typed between. The whole question is where a character goes that was typed at the same place as another. The answer here is **FugueMax**, from Weidner and Kleppmann, [The Art of the Fugue: Minimizing Interleaving in Collaborative Text Editing](https://arxiv.org/abs/2305.00583), found by one walk over the line as in Gentle's [YjsMod](https://github.com/josephg/reference-crdts).

- The paper proves it *maximally non-interleaving* (theorem 9): what one person typed in one go is torn only where every algorithm must tear something. Fugue, its simpler sister, is proven to do nearly as well.
- That comes with a definition that can be written as laws: definition 4 is three of ours. By theorem 10, one order of a text meets all three, so these laws leave no room for a second answer.
- The paper conjectures, and does not prove, that YjsMod gives the same order. `src/together/place.slg` is that walk, so each trace here is also a test of the conjecture. None broke it.

The paper asks the network for causal order: nobody hears a change before everything its author had seen. This program asks for less. A change waits only for what it speaks of and for the change before it by the same person.

## The source

| Module | Holds |
|---|---|
| [`model.slg`](src/together/model.slg) | a character, a change: data and claims |
| [`place.slg`](src/together/place.slg) | where a character goes: one walk |
| [`shared.slg`](src/together/shared.slg) | what is the same for all who heard the same: taking in, waiting, what shows |
| [`desk.slg`](src/together/desk.slg) | one person: edit, undo, redo, hear |
| [`room.slg`](src/together/room.slg) | three people and a network that delays, repeats and reorders: for the laws alone |
| [`laws.slg`](src/together/laws.slg) | what holds in every history |
| [`wire.slg`](src/together/wire.slg) | a change as one line of text |
| [`terminal.slg`](src/together/terminal.slg) | one person at a shell |
| [`story.slg`](src/together/story.slg) | a history told as text, and the figures of the paper as tests |
| [`page.slg`](src/together/page.slg) | two people and a wire, for the page |
| [`apps/`](src/apps) | the only files that name a language |

## Laws

[`laws.slg`](src/together/laws.slg) asks each of 200 histories of up to 40 calls: three people edit, undo and redo, and a network brings any change to anybody at any time, again, or all at once with the last one first. For every law a mistake is planted ([`planted/mistakes.json`](planted/mistakes.json)); the last column is the history the toolchain gave back after shrinking it, as it printed it. Half of the histories start with nothing said and half from a world that was drawn; ◆ marks the second, whose first calls may stand on text that was there already.

| Law | Planted mistake | Seen after |
|---|---|---|
| `same_changes_same_text`: who has heard the same reads the same | of two at one place, the one that came first stands first | `edit(1, at: 0, cut: 0, add: "\n") edit(2, at: 0, cut: 0, add: "v") bring_all(2) bring_all(1)` |
| `one_order_for_all`: two characters stand alike for all who have both | the same | `edit(1, at: 0, cut: 0, add: "1") edit(2, at: 0, cut: 0, add: "1") bring_all(1) bring_all(2)` |
| `twice_is_once`: a change that comes twice changes nothing | nobody looks whether it is in | `edit(3, at: 0, cut: 0, add: "1") bring_again(3, nth: 0)` |
| `what_comes_is_kept`: what the network brings is taken, none refused, none forgotten | what comes too early is thrown away | `edit(2, at: 0, cut: 0, add: "j") edit(2, at: 0, cut: 0, add: "j") bring_all(1)` |
| the same | a change goes in before what it speaks of | `edit(3, at: 0, cut: 0, add: "j") bring_all(2) edit(2, at: 0, cut: 0, add: "j") bring_all(1) -> fail NotThere` |
| `nothing_waits_for_ever`: who was told everything has it all in | one look at what waits, not as many as it takes | `edit(2, at: 0, cut: 0, add: "-") bring_all(1) edit(1, at: 0, cut: 0, add: " ") bring_all(3)` |
| `an_edit_does_what_it_says`: what a person does, they see | a place is counted in the line, erased characters too | ◆ `edit(1, at: 0, cut: 0, add: "fw") edit(1, at: 0, cut: 1, add: "") edit(1, at: 1, cut: 0, add: "F")` |
| `nothing_typed_is_lost`: what is read is what was typed, less what was erased | undo of typing leaves the letters | `edit(2, at: 0, cut: 0, add: "3") undo(2)` |
| `undo_leaves_the_others_alone`: what others typed stays, what others erased stays erased | undo brings back what anybody erased | ◆ `edit(3, at: 0, cut: 0, add: "8") bring(2, nth: 0) edit(2, at: 0, cut: 1, add: "") edit(3, at: 0, cut: 1, add: "") bring(2, nth: 0) undo(2)` |
| `typed_onward_stays_together`: definition 4 (1) of the paper | the walk does not stop where its branch ends | `edit(2, at: 0, cut: 0, add: "\{") edit(2, at: 1, cut: 0, add: "\{") edit(3, at: 0, cut: 0, add: "\{") bring_all(1)` |
| `typed_backward_stays_together`: definition 4 (2) | the walk never takes back a step | `edit(1, at: 0, cut: 0, add: "\n") edit(3, at: 0, cut: 0, add: "ß") edit(3, at: 0, cut: 0, add: "\n") bring_all(2)` |
| `a_tie_goes_to_the_lower_number`: definition 4 (3) | first come, first served | `edit(1, at: 0, cut: 0, add: "j") edit(2, at: 0, cut: 0, add: "j") bring_all(1)` |
| `a_change_follows_what_it_speaks_of`: a change is numbered after its author's last | it is numbered after everything heard | `edit(1, at: 0, cut: 0, add: "x") bring_all(3) edit(3, at: 0, cut: 0, add: "A")` |
| `a_desk_is_what_its_person_did`: a step back is an edit that holds | undo leaves its edit on the stack | `edit(2, at: 0, cut: 0, add: "w") undo(2)` |
| `a_text_holds_what_its_changes_say`: every character once, with everybody who erased it | only the last one who erased it is remembered | ◆ `edit(1, at: 0, cut: 0, add: "c") bring_all(2) edit(1, at: 0, cut: 1, add: "") edit(2, at: 0, cut: 1, add: "") bring_all(1)` |
| `everybody_has_their_own`: what a person did is in their own text at once | a change is sent and not taken in | `edit(1, at: 0, cut: 0, add: "-")` |
| `a_history_ends`: nobody is stopped before the seventh change, and everybody after it | `undo` goes on after the seventh | `edit(2, at: 0, cut: 0, add: "ǅ") undo(2) edit(3, at: 0, cut: 0, add: "ǅ") redo(2) undo(3) redo(3) edit(1, at: 0, cut: 0, add: ",") undo(1)` |
| `nothing_comes_from_nothing`: the network has nothing to bring exactly when nothing is on its way | it does not ask | `edit(2, at: 0, cut: 0, add: "u") bring(2, nth: 0) -> fail DivByZero` |

Two things were learned from them. **A law was missing**: the program that throws away what comes too early, and the one that takes it in at once and fails, kept every law there was, because a text that never got a change agrees with everybody. `what_comes_is_kept` came of it. **And one is not found by these laws**: a walk that goes by the lower number wherever the right ends, which is Yjs, needs three people and seven calls in the right order, and 200 traces do not come by it. The published history does, as a test in [`story.slg`](src/together/story.slg).

`everybody_has_their_own` came of trying other seeds: with one in ten, `same_changes_same_text` was false from a world that no history leads to, where a change was on its way to the person who had made it. Nothing said that this cannot be.

## Five published algorithms

[`rivals/rivals.slg`](rivals/rivals.slg) holds five under the same hands. `spec-lang test --find` looks for a history after which a question is answered with yes; the questions are whether all agree, and definition 4 (1) and (2) of the paper. The third is stricter than the column of the paper's table 1, which leaves out what no algorithm can keep together; so Fugue is free of backward interleaving there and is not maximal here, and both are right.

| Algorithm | Two texts of the same letters | Typed onward and torn | Typed backward and torn |
|---|---|---|---|
| RGA: Roh, Jeon, Kim, Lee, JPDC 71(3), 2011 | none | none | **found**, 6 calls |
| Kleppmann, Gomes, Mulligan, Beresford, PaPoC 2019 | **found**, 7 calls | none | **found**, 6 calls |
| Yjs: [github.com/yjs/yjs](https://github.com/yjs/yjs) | none | none | **found**, 7 calls |
| Fugue: the paper above | none | none | **found**, 7 calls |
| FugueMax: the paper above | none | none | none |

"None" is none in 1,000 traces of 25 steps, which is a search and no proof. The paper describes the failures of RGA, Yjs and Fugue, and that the algorithm of 2019 does not converge; that this one tears what is typed backward is not in its table. Two of them:

- The algorithm of 2019 was published to end interleaving, and **ends in two texts for the same letters**. Two people type two letters each at the front of an empty text and hear of each other in between; each of the four letters then comes before another, round in a ring. Chandrassery found it, and it is figure 10 of the Fugue paper. Here it fell out of a search over random calls.
- Fugue tears one letter from the one it was typed in front of, where two letters have the same left neighbour and different right ones, as in figure 7. Its authors say so, expect it to be rare and recommend Fugue all the same for being simpler.

```text
rivals.type_at(1, at: 0)
rivals.type_at(2, at: 0)
rivals.bring_all(2)
rivals.type_at(1, at: 0)
rivals.type_at(2, at: 0)
rivals.bring_all(1)
rivals.bring_all(2)        // 1 and 2 have the same four letters in two orders
```

The histories that were printed (appendices A.1.8 and A.1.9, figures 7 and 10) are tests in the same file, so nobody has to believe the search. An algorithm is here as one walk over a line; that is how its order is described, not how its authors store it.

## Answers from outside

[diamond-types](https://github.com/josephg/diamond-types), a library in Rust, ships 1,000 random histories with the text each must end in. [`scripts/vectors.ts`](scripts/vectors.ts) tells one as a story: one desk for each transaction, about 50 of them, who hear, edit and are heard. The first 6 are [`vectors/diamond-types.txt`](vectors/diamond-types.txt), and every backend must end as the file says. All 1,000 were run once with the printed C++ and the first 16 with each of the four, and all were right. Which of two at one place comes first is a free choice, and it is the same here as there: the lower number.

## Mixed company

[`scripts/company.ts`](scripts/company.ts) seats four people, each with a program in another language and a store of their own, and plays [`company/party.story`](company/party.story): eleven edits, undo and redo, an emoji, two spells without a network. Between them goes nothing but what one program printed and the next is given to read, shuffled, and every third line twice. Then everybody moves one seat on, until each language has played each part. Whatever anybody reads on the way, and what all four read at the end, must be what each program says when it plays the whole story alone.

## The page

`web/` is 100 lines of TypeScript round the printed program: it hands over what a box holds and where its caret is, and draws what comes back. What was typed, where the caret of the other goes, what waits at the cut and what undo takes back is decided in [`page.slg`](src/together/page.slg). A caret stands behind a character and not at a number, so it stays there while the other types in front of it.

## Limits

- Sampling, not proof: 200 histories of up to seven changes by three people. What needs more people or a longer way round can be missed, and one known mistake is.
- The text never forgets. Erased characters stay for ever, and nobody notices when everybody has heard of them. The paper has the same limit and names ways round it.
- Undo takes back one edit, and in the page every key is one. A person expects a word.
- Every site needs a number of its own, given by hand. Two with one number would name two characters alike, and nothing here notices.
- Nobody is assumed to lie. A program that sends a change its rules could not have made can split the text in two.
- An edit walks the whole line, and every step checks its claims. For a page of notes that is nothing; for a book it is too slow, and the libraries named above are what to use.
- The page was tried in one browser without a screen (Chrome 159), and by nobody for feel.
