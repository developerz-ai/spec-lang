# chess: the full rules, one source, four programs

> **What it proves.** Rules full of exceptions, said once as values and rules, are the same program in Rust, TypeScript, Ruby and C++, and numbers known outside for decades say that it is chess: how many ways there are to make n moves from a position.

A position is a value, a move is a value, and a game is one state with a rule `play`:

```slg
state current: Lawful = opening;
state past: List[Ply];
state claimed: Option[Claim] = none;

@why("one move by the side to move; the other side is next")
@uses(claimed.read, current.write, past.write)
@guard(verdict() == Open else GameOver, move in moves.legal(current) else Illegal)
pub rule play(move: Move) = {
  past.push(Ply(current, move: move));
  current = moves.after(current, m: move);
}
```

Whether the game is over and what may be played is asked of the position, never stored, so it cannot be stale. Pins, double checks and a king that walks along the line of its check need no code of their own; they are one sentence:

```slg
@why("the rule itself: no move leaves the mover's own king attacked. Pins, checks and uncovered lines are all this")
pub fn safe(p: Position, m: Move) -> Bool = not in_check(moved(p, m: m), side: p.turn);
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

## Laws

Each says something of every game, from every position in it. They are held against walks through the legal moves, from positions where the exceptions are near.

| Law or test | Is there for |
|---|---|
| `no_move_leaves_its_own_side_in_check` | pins, a king that steps back on the line of its check, double checks |
| `no_move_takes_a_king` | a game that goes on after mate |
| `no_legal_move_is_left_out` | the quick way to the legal moves, held against the rule itself: a pawn taken in passing that uncovers a rook |
| `a_king_castles_only_where_it_could_walk` | castling out of check and through it |
| `only_knights_jump` | a pawn's first move of two squares over somebody |
| `a_man_takes_what_it_attacks` | the two places that know how men move: where they go, and what they attack |
| `an_ended_game_takes_no_move` | mate, stalemate and the draws |
| `a_move_takes_a_man_when_it_is_said_to` | a pawn taken in passing that stays on the board |
| `quiet_moves_are_counted` | the fifty moves, which a capture or a pawn move starts again |
| `a_right_to_castle_never_comes_back` | a king or a rook that comes home |
| `a_move_and_its_taking_back_is_nothing` | taking back, claims included |
| `a_position_reads_back_from_its_text` | FEN |
| `no_two_moves_are_said_alike` | `Nbd7` where `Nd7` could be two moves |
| `colours_do_not_matter` | a rule that is right for white and wrong for black |
| `an_attacked_square_is_one_a_man_takes_on` | the tables, held against arithmetic on boards with any men at all |
| `leaving_moves_out_changes_nothing` | the search, held against the same search that skips nothing |

The mistakes behind these rows were planted one by one; that table comes with the printed programs.

From outside: the counts of [`vectors/perft.tsv`](vectors/perft.tsv), and four games of the books, whose scores the program must understand and end as they ended.

## Choices

| Question | Taken |
|---|---|
| Which rules | the Laws of Chess of FIDE in force from 2023, articles 3, 5 and 9; articles are named where they are followed |
| A third repetition, fifty moves | end nothing until the player to move claims, for the board as it is or as a move would make it; the fifth repetition and seventy-five moves end the game by themselves |
| When two positions are the same | 9.2.2: a pawn that has just gone two squares makes a difference only if it can in fact be taken in passing |
| Which text is a position | the one `write` gives for it, so there is one text for a position; a FEN of fewer fields or another order is refused |
| A dead position | the men alone decide: lone kings, one minor piece, bishops all on one colour |

## Run it

```bash
bin/check spec                                              # parse, check, lint, test
"$(../../bin/toolchain)" test src chess.laws --traces 12 --steps 20
```

## Limits

- **Dead position is narrower than the article.** Two walls of pawns that nobody can ever pass are dead too, and here that game goes on until a draw is claimed.
- A clock, a resignation and a draw by agreement are between two people and are not here.
- The laws are sampled: a walk that never meets an exception says nothing about it. The counts from outside are what makes an unnoticed gap unlikely.
- No printed program yet: Rust, TypeScript, Ruby and C++, their parity and a page to play on come next.
