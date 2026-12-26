# chess: the full rules, one source, four programs

> **What it proves.** Rules full of exceptions, said once as values and rules, are the same program in Rust, TypeScript, Ruby and C++, and numbers known outside for decades say that it is chess: how many ways there are to make n moves from a position.

A position is a value, a move is a value, and a game is one state with a rule `play`:

```slg
state current: Lawful = opening;
state past: List[Ply];
state claimed: Option[Claim] = none;

@why("one move by the side to move; the other side is next")
@uses(claimed.read, current.write, past.write)
@guard(verdict() == Open else GameOver, moves.allowed(current, m: move) else Illegal)
pub rule play(move: Move) = {
  past.push(Ply(current, move: move));
  current = moves.after(current, m: move);
}
```

Whether the game is over and what may be played is asked of the position, never stored, so it cannot be stale. Pins, double checks and a king that walks along the line of its check need no code of their own; they are one sentence:

```slg
@why("the rule itself: no move leaves the mover's own king attacked. Pins, checks and uncovered lines are all this")
fn safe(p: Position, m: Move) -> Bool = not in_check(moved(p, m: m), side: p.turn);
```

| In `src/chess/` | Holds |
|---|---|
| `board` `position` | squares, men, what a man looks at; the six facts of a position, castling as data, what makes a position lawful |
| `moves` | what may be played and where it leads; castling, taking in passing, promotion |
| `ending` | checkmate, stalemate, dead position, threefold and fivefold repetition, fifty and seventy-five moves |
| `game` `opponent` | the state and its five rules; the machine's move, played by the same rule |
| `search` | the opponent: a few moves deep, captures to the end, a plain weighing. A pure function |
| `fen` `notation` `render` | a position as text and back; a move as `e2e4` and as `Nbd7`; the board for a terminal |
| `table` | the game as commands of a shell |
| `laws` `tests/` | what holds of every game; the exceptions one by one; whole games of the books |

![The page: a game after four moves, a bishop picked up, the squares it may go to marked](page.png)

## Play it

```bash
bin/check apps            # builds the four programs and the page
bin/chess page            # in the browser, against the printed TypeScript
bin/chess ruby            # in the terminal, against any of the four
bin/chess cpp count 4     # 197281: one command of one program; --help lists them
```

The page in [`scripts/`](scripts/) draws and passes on clicks. What may be played, what a move does, how it is written and when the game is over are answers of the printed program; the opponent thinks on a thread of its own, so the page stays awake. The terminal is one short loop in `bin/chess`.

## Judged from outside

| What | By |
|---|---|
| the ways there are to make n moves from six positions | [`vectors/perft.tsv`](vectors/perft.tsv): counts published for chess programs to test themselves with |
| every legal move of sixty positions, written both ways, and why a game is over | [`vectors/positions.tsv`](vectors/positions.tsv): python-chess 1.11.2 |
| whole games | [`vectors/games.tsv`](vectors/games.tsv): the Opera game, the Immortal game, Sam Loyd's stalemate in ten moves. Every move is understood as the books write it, the end is theirs, and the score comes out word for word |
| each other | the same best move and the same value for it on five positions; one game of twelve moves in which the four take turns on one store, and the same game by each alone |

`bun scripts/parity.ts` asks all of it; `--deep` goes further, `--only cpp` asks one.

How deep each goes is a matter of its speed. These are the largest counts it is asked for:

| Program | in the gate | with `--deep` |
|---|---|---|
| Rust, C++ | 674,624: 22 of the 28 counts | 15,833,292: all 28 |
| TypeScript | 8,902: 14 of 28 | 97,862 |
| Ruby | 8,902: 14 of 28 | 9,467 |

## Laws

Each says something of any position, or of any game. They look from thirteen positions where an exception is near, one of them each time and now and then one move on. All of `spec-lang test src` takes about three seconds of processor time ([method](findings.md#numbers)), so they are asked after every change.

For each the mistake it is there for was planted. `bin/check planted`, a part of the gate, does it again: it puts one mistake of [`mistakes/table.json`](mistakes/table.json) at a time into a copy of the program, and every check named there has to be red. With `--seeds 5` it counts on how many of five seeds; "example" is a check that says the same with every seed. On seeds 0 to 9 the law beside a mistake saw it each time, but for two: `only_knights_jump` missed the pawn that goes over somebody once, and `an_ended_game_takes_no_move` misses a `play` in an ended game now and then. Examples are asked for these. A position is given as its text here; the toolchain prints the arguments that lead to it.

| Law or test | Planted mistake | Seeds | What the toolchain answered |
|---|---|---|---|
| `no_legal_move_is_left_out` | a man between king and rook is let go | 5 of 5 | `8/2p5/3p4/KP5r/1R3p1k/4P3/6P1/8 b - - 0 1`: f4 may not leave its rank |
| | a king that moves is not looked at again | 5 of 5 | the same position: the king steps back on the line of the check |
| | a pawn taken in passing is not looked at again | 5 of 5 | `8/8/8/8/k2Pp2Q/8/8/3K4 b - d3 0 1`: both pawns leave the rank and the queen sees the king |
| `only_knights_jump` | the square the king passes may be attacked | 5 of 5 | `r3k2r/8/8/8/8/8/5r2/4K2R w Kq - 0 1` |
| | castling out of check, short; long | 5 of 5 each | `4k3/8/8/8/8/4r3/8/R3K2R w KQ - 0 1` |
| | the rook may jump over the knight's square | 5 of 5 | `r3kr2/8/8/8/8/8/8/RN2K2R w KQq - 0 1` |
| | a pawn's first two squares go over somebody | 5 of 5 | `4k3/8/8/7N/4n3/n7/P3P3/4K2N w - - 0 1`: a2 |
| `a_man_takes_what_it_attacks` | a pawn's first two squares end on somebody | 5 of 5 | the same position: e2 |
| | a line ends before the man it meets | 5 of 5 | nothing can take from afar |
| `what_a_move_leaves_behind` | the pawn taken in passing stays on the board | 5 of 5 | `8/8/8/8/k2Pp2Q/8/8/3K4 b - d3 0 1` |
| | the square a pawn passed stays for the moves after | 5 of 5 | `8/2p5/3p4/KP5r/1R2Pp1k/8/6P1/8 b - e3 0 1` |
| | a rook that is taken leaves its right to castle | 5 of 5 | `r3kr2/8/8/8/8/7R/8/RN2K3 b Qq - 1 1` |
| | king and rook may move and still castle | 5 of 5 | `r3k2r/8/8/8/8/8/5r2/3K3R b q - 1 1` |
| | the rights are read off the board: king and rook at home | 5 of 5 | `r3k2r/8/8/8/8/8/5r2/4K2R w Kq - 0 1`: h8 is at home and has lost its right |
| | a capture counts as a quiet move | 5 of 5 | `8/2p5/3p4/KP5r/1R3p1k/4P3/6P1/8 b - - 0 1` |
| `an_ended_game_takes_no_move` | `play` does not ask whether the game is over | 4 of 5 | `walk.step(0);` from a game of 150 quiet moves. `the_same_position_again` and `nothing_to_take_back` see it always |
| | `play` does not ask whether the move is legal | 5 of 5 | `E-CLAIM`: `current` takes only a `Lawful` position |
| `a_move_and_its_taking_back_is_nothing` | a move is kept with the position it led to | 5 of 5 | any move of the first position |
| | a move taken back is still kept | 5 of 5 | the same |
| `a_walk_ends_with_its_move` | a walk goes on after its move | 5 of 5 | `walk.step(0);` |
| | a walk begins again after its move | 5 of 5 | `walk.step(0); walk.begin(0);` |
| `texts_say_one_thing` | two men are told apart by the file only | 5 of 5 | `4k3/8/8/7N/4n3/n7/P3P3/4K2N w - - 0 1`: `Nhg3`, twice |
| `colours_do_not_matter` | black's pawns go two squares from the sixth rank | 5 of 5 | `8/2p5/3p4/KP5r/1R3p1k/4P3/6P1/8 b - - 0 1` |
| | black's pawns stay pawns on the last rank | 5 of 5 | `1n2k3/P7/8/8/8/2N5/p7/4K3 b - - 1 1` |
| | black's pawns are weighed by white's ranks | 5 of 5 | `8/2p5/3p4/KP5r/1R3p1k/4P3/6P1/8 b - - 0 1` |
| `an_attacked_square_is_one_a_man_takes_on` | one of a knight's eight steps is missing | 5 of 5 | a lone knight on e5 |
| `leaving_moves_out_changes_nothing` | the window of the search is handed on unturned | example | expected -482, found -200000 |
| `the_first_capture_is_not_the_last_word` | the search looks at every second capture | example | expected 274, found -46 |
| `the_same_position_again` | a claimed draw outlives the move taken back | example | the next move is refused |
| `a_right_that_was_there_once_makes_another_position` | repetition forgets the rights to castle | example | expected `fail NothingToClaim`, found `Threefold` |
| `a_pawn_just_passed_makes_another_position_only_if_it_can_be_taken` | repetition counts a passed square nobody can use | example | expected `Threefold`, found `fail NothingToClaim` |
| `a_passed_square_the_king_forbids_is_no_difference` | repetition counts a passed square where taking would uncover the king | example | `8/8/8/8/k2Pp2Q/8/8/3K4 b - d3 0 1` counts as another position than the same without d3 |
| `over` | seventy-five moves are asked before mate | example | expected `Mate(White)`, found `Draw(SeventyFiveMoves)` |
| | bishops on both colours count as dead | example | expected `Open`, found `Draw(DeadPosition)` |
| `ways_to_move` | a pawn becomes a queen and nothing else | example | expected 264, found 228 |
| | nobody castles long | example | expected 48, found 47 |
| | a pawn never goes two squares | example | expected 20, found 12 |

The square a pawn passed needs none: one of the thirteen positions has it, and with a `fen` that does not read it the program is refused. The type `Lawful` of `current` is a law too: a move that leaves its own side in check is refused by it, whatever rule makes the move.

What no law here says is that something *may* happen: they speak of the moves there are. The last three rows are such mistakes. Only the counts and the examples see them.

### Mutation

`spec-lang test src chess.<module> --mutate` makes small changes of its own and names those that no check notices. It found what no planted mistake had: after the long games had gone to `vectors/`, nothing in `src/` noticed when the rook stayed where it was in castling, when `O-O` was not written, or when nobody could claim the fifty moves. `leads_to`, `said`, `fifty_moves`, `makes_sense`, `same_position`, `nothing_to_take_back`, `the_machine_plays` and `a_passed_square_the_king_forbids_is_no_difference` were written for its answers.

| Module | Tried | Refused before a check ran | Undecided | Noticed | Not noticed |
|---|---|---|---|---|---|
| `moves` | 184 | 3 | 3 | 172 | 6: two shortcuts, which only save time; the side of a castling, which its rook already decides: it attacks the squares that have to be safe; a board without a king, which is refused before; `allowed` in place of `safe`, twice, where it asks again what is known |
| `board` | 82 | 41 | 0 | 39 | 2: `> 0` against `>= 0` where nothing is 0, and lines of no squares |
| `position` | 82 | 47 | 0 | 33 | 2: a board without a king, which is refused before, and a square that is never read |
| `ending` | 73 | 0 | 0 | 71 | 2: a shortcut, and `+` against `-` where only odd or even is asked |
| `game` | 35 | 3 | 0 | 32 | 0 |
| `notation` | 76 | 3 | 0 | 71 | 2: `>` against `>=` between two squares that differ, and a shortcut |
| `fen` | 121 | 106 | 0 | 9 | 6: `read` asks `write` in the end, so what is let through before is refused there; squares no pawn passes; a shortcut |
| `render` | 32 | 1 | 0 | 31 | 0 |
| `table` | 47 | 0 | 0 | 42 | 5: a text that nobody reads, and moves that are refused or said alike whether the list holds the legal ones or all |
| `search` | 107 | 3 | 7 | 48 | 49 |

Of `search`, most of the 49 are what a man is worth and where he stands well. That is taste: I hold no check against it, and the four programs are held to the same taste by the parity run. The others change what is left out or in which order, which costs time and no answer. Three were holes and have their tests now: every second capture skipped, and what a stalemate and a mate further off are worth. Before `render` and `table` were tried, a command could keep the board to itself, or set up a position that no game can stand in, and no check noticed.

## Choices

| Question | Taken |
|---|---|
| Which rules | the Laws of Chess of FIDE in force from 2023, articles 3, 5 and 9; articles are named where they are followed |
| A third repetition, fifty moves | end nothing until the player to move claims, for the board as it is or as a move would make it; the fifth repetition and seventy-five moves end the game by themselves |
| When two positions are the same | 9.2.2: a pawn that has just gone two squares makes a difference only if it can in fact be taken in passing |
| Which text is a position | the one `write` gives for it, so there is one text for a position; a FEN of fewer fields or another order is refused |
| A dead position | the men alone decide: lone kings, one minor piece, bishops all on one colour |

## Limits

- **Dead position is narrower than the article.** Two walls of pawns that nobody can ever pass are dead too, and here that game goes on until a draw is claimed.
- A clock, a resignation and a draw by agreement are between two people and are not here.
- The laws are sampled, and look at most one move on from thirteen positions: an exception that none of these comes near is not seen by them. The counts from outside are what makes an unnoticed gap unlikely.
- The opponent is small: it looks at most three moves ahead on the page, does not see a repetition coming, and plays the same game every time.
- Agreement was checked on the positions of `vectors/` and `scripts/parity.ts`. A position in none of them could still tell two programs apart.
