# sheet: a spreadsheet, one source in four languages

> **A small language, a graph worked out in the right order, and an editor's history.** spec-lang in [`src/`](src/) reads, writes and evaluates formulas, recalculates only what an edit changes, moves references when lines come and go, and undoes. `spec-lang build` prints it as Rust, TypeScript, Ruby and C++. The four give the same answers, and those are the answers of the well-known spreadsheets where these agree with each other.

![The page: a grid with a formula bar; the selected cell sums a column, which is framed, with an arrow from it to the cell](page.png)

## Use it

```bash
bin/regen                                  # print gen/ from src/; each gen/<lang>/bin/build builds one program
bin/sheet rust < in.csv                    # the values of a table
bin/sheet bun '=SUM(A1:A9)' < in.csv       # what a formula is worth in it
bin/sheet ruby 'put A1 5' 'insert B' 'delete 3' undo redo typed < in.csv   # edits, then what is typed in each cell
bin/page                                   # the page, on this machine
bin/check                                  # the gate
```

## What it does

| Part | Holds |
|---|---|
| A cell | a number, a text, `TRUE` or `FALSE`, or a formula; an apostrophe in front makes anything a text |
| A formula | `A1`, `$A$1`, `A1:B9`; `+ - * / ^ % &`; `= <> < <= > >=`; `SUM MIN MAX COUNT AVERAGE ROUND IF`; texts, truth values, error names |
| Numbers | fractions, exact: `0.1+0.2=0.3` is `TRUE` and `1/3*3` is `1`. Ten decimals are shown |
| Errors | `#DIV/0!` `#VALUE!` `#REF!` `#NAME?` `#NUM!` `#N/A`, values like any other; `#ERROR!` for a formula that cannot be read; `#CIRC! A1 > B1 > A1` for a circle, with the way round |
| Edits | type into a cell, insert and delete a row or a column, open a table, undo, redo |
| Files | CSV by [RFC 4180](https://www.rfc-editor.org/rfc/rfc4180), as values or as typed |
| The page | the grid, a formula bar, arrows from what a formula reads, undo; keys as in any spreadsheet |

## The source

```text
src/sheet/
  number.slg              exact fractions, and how a person writes and reads them
  cell.slg                cells, their names, blocks and lines
  formula.slg             a formula as a tree
  reader.slg writer.slg   its text to the tree, and back with the fewest parentheses
  value.slg calc.slg      what a formula is worth, given what it reads
  shift.slg               a line comes or goes, and references move
  content.slg             what somebody typed, as what it means
  book.slg                the state: cells, values, who reads whom, history; and the rules that change it
  plain.slg               what a sheet is worth, said as plainly as possible; the laws hold book.slg against it
  circle.slg              which way round a circle goes
  csv.slg command.slg     tables as text; the program in a pipe
  laws.slg tests/         what holds after any edits
```

| Beside it | Holds |
|---|---|
| `src/apps/` | one program per language: the same rule, `command.run`, behind a pipe |
| [`libs/pipe`](libs/pipe/README.md) | a library of this project: the trigger for a program that stands in a pipe, with a runtime per language |
| `mistakes/` | the classic mistakes of such a program, for the laws to catch |
| `vectors/` | known answers, asked of all four programs |
| `page/` | `sheet.ts` calls the printed TypeScript, `main.ts` draws. Neither knows what a formula is |

## How a change is worked out

`book.settle` takes the cells that changed. It gathers all that read them, however far, and counts for each how many of those it waits for. Then it works out whatever waits for nothing and tells its readers, until nothing is left or only cells that wait for each other. Of those, the ones that need themselves are in a circle; the rest only read one, and are worked out after it. A formula is found through the blocks it reads, empty cells included, so filling a cell inside a summed block finds the sum.

`plain.slg` says the same with no care for time: it names the circles, and then, round after round, works out each cell of which everything it reads is known. It has no index, no order and no history to get wrong.

## Laws, and the mistakes they are there for

The mistakes stand in [`mistakes/table.json`](mistakes/table.json), each a change of a line or two. `bun mistakes/plant.ts [name]` makes one in a copy of `src/` and asks the checks named, at their usual size. It takes minutes, so it is not in the gate.

| Mistake planted | Seen by | The shortest way to it, as `spec-lang test` printed it |
|---|---|---|
| only the cells that read the changed one are worked out again, not the ones that read those | `worth_what_it_should_be` | `corner.play(corner.Spot(2, col: 1), what: corner.Fold(Max, from: corner.Spot(1, col: 1), to: corner.Spot(2, col: 1)));`<br>`corner.play(corner.Spot(1, col: 1), what: corner.Pair(Compare(Less), a: corner.Spot(1, col: 1), b: corner.Spot(1, col: 1)));` |
| every cell that needs working out is worked out at once, whether or not what it reads is ready | `worth_what_it_should_be`, `filled_in_any_order` | `corner.play(corner.Spot(2, col: 2), what: corner.Choice(corner.Spot(1, col: 1), yes: corner.Spot(1, col: 1), no: corner.Spot(2, col: 2)));` |
| a formula is found only by the cells of a block that were filled when it was typed | `worth_what_it_should_be`, `readers_and_history_fit_the_cells`, `filled_in_any_order` | `filled_in_any_order(what: Map(Spot(3, col: 1) -> Fold(Average, from: Spot(1, col: 1), to: Spot(1, col: 1))))` |
| a formula that is typed over still counts as a reader of what it read | `worth_what_it_should_be`, `readers_and_history_fit_the_cells` | `corner.play(corner.Spot(1, col: 1), what: corner.Choice(corner.Spot(1, col: 1), yes: corner.Spot(1, col: 1), no: corner.Spot(1, col: 1)));`<br>`book.insert(Row(1));` |
| a cell that is emptied keeps its value | `worth_what_it_should_be` | `book.put(Cell(1, col: 1), typed: "l");`<br>`book.delete(Col(1));` |
| a cell that only reads a circle, or stands between two, is said to be in one | `tests.circles.in_a_circle_when_it_needs_itself`, `worth_what_it_should_be` | `in_a_circle_when_it_needs_itself(typed: [Typing(Spot(4, col: 3), what: One(Spot(4, col: 2))), Typing(Spot(4, col: 2), what: Fold(Count, from: Spot(4, col: 1), to: Spot(2, col: 2)))])` |
| the way round a circle is told backwards | `tests.circles.a_named_circle_is_one` | `a_named_circle_is_one(who: Map(Spot(3, col: 1) -> Set(Spot(4, col: 1)), Spot(4, col: 1) -> Set(Spot(3, col: 1))))` |
| undo is an edit like any other, so undoing twice brings back what was undone | `the_history_is_what_was` | `corner.play(corner.Spot(1, col: 1), what: corner.Fold(Min, from: corner.Spot(1, col: 1), to: corner.Spot(1, col: 1)));`<br>`corner.play(corner.Spot(1, col: 1), what: corner.Choice(corner.Spot(1, col: 1), yes: corner.Spot(1, col: 1), no: corner.Spot(1, col: 1)));`<br>`book.undo();`<br>`book.undo();` |
| an edit after an undo keeps the steps that were taken back | `readers_and_history_fit_the_cells` | `book.put(Cell(1, col: 1), typed: "J");`<br>`corner.insert(corner.Across(1));`<br>`book.undo();`<br>`corner.insert(corner.Down(1));` |
| undo brings the cells back and leaves the values | `worth_what_it_should_be` | `book.put(Cell(1, col: 1), typed: "l");`<br>`book.go(book.Back);` |
| a block whose last line goes keeps its size, and reads the line after it | `a_line_moves_what_is_there` | `corner.play(corner.Spot(1, col: 3), what: corner.Fold(Average, from: corner.Spot(1, col: 2), to: corner.Spot(1, col: 1)));`<br>`corner.delete(corner.Across(2));` |
| a line that comes in at a reference does not move it | `a_line_moves_what_is_there` | `corner.play(corner.Spot(2, col: 1), what: corner.Fold(Count, from: corner.Spot(2, col: 1), to: corner.Spot(2, col: 1)));`<br>`corner.insert(corner.Down(1));`<br>`corner.insert(corner.Down(3));` |
| the lines after one that goes keep their numbers | `tests.lines.a_line_in_and_out_changes_nothing` | `a_line_in_and_out_changes_nothing(what: Map(Spot(4, col: 2) -> One(Spot(1, col: 1))), near: Across(1))` |
| no parentheses around the right side of an operator of the same strength: `1-(2-3)` is written `1-2-3` | `tests.formulas.written_and_read_again` | `written_and_read_again(e: Unknown("Z", args: [Two(Join, left: Amount(Literal(550302945922, places: 9)), right: Two(Join, left: Amount(Literal(362868845379094895, places: 1)), right: Fault(NoRef)))]))` |
| a text that looks like a number or a formula is shown without its apostrophe | `tests.contents.a_formula_shown_and_typed_again`, `tests.contents.shown_and_typed_again`, `saved_and_opened_again` | `shown_and_typed_again(typed: "")` |
| a quote mark inside a field is written once | `tests.tables.written_and_read_again` | `written_and_read_again(rows: [["\"e5s8\"\"qhd90", ""]])` |

| `SUM` takes each number away instead of adding it | `tests.functions.a_sum_is_its_plus_signs` | `a_sum_is_its_plus_signs(ns: [Literal(2, places: 9)])` |
| signs of the same strength are grouped from the right: `10-3-2` is read as `10-(3-2)` | `tests.functions.two_signs_are_read_back` | an example |
| an edit that is taken back is not kept, so it can never be done again | `command.every_edit_has_its_words` | an example: `redo` was refused with `NothingToRedo` |
| the last line of a file is dropped when no line break ends it | `command.a_file_comes_out_as_it_was_typed` | an example |

What a formula is worth stands as a table of examples in [`tests/functions.slg`](src/sheet/tests/functions.slg): two ways to one answer say nothing of a sign that both work out wrongly. `tests/limits.slg` asks the last row, the last column and the longest formula, on both sides of where they end.

## Where spreadsheets differ

The sources stand in [`vectors/formulas.txt`](vectors/formulas.txt), a line above each case. Where they disagree this sheet follows Excel: one had to be chosen, and only one, so that the rules fit each other.

| Question | Here | Elsewhere |
|---|---|---|
| `-2^2` | 4: a minus in front binds tighter | -4 in mathematics and most programming languages |
| `2^3^4` | 4096: from the left | from the right in mathematics |
| `=A2=""` when A2 is `=A1` and A1 is empty | `FALSE`: what a formula gives is a value, here 0 | `TRUE` in LibreOffice |
| `0^0` | `#NUM!` | 1 or an error, says OpenFormula |
| `"abc"="ABC"` | `TRUE` | a setting in OpenFormula |
| A circle through a branch of `IF` that is not taken | a circle: references decide, not values | depends on the program and its settings |
| `=0.1+0.2-0.3` | 0, because the numbers are fractions | binary fractions, rounded to say the same |
| A formula that cannot be read | kept as typed, worth `#ERROR!` | Excel does not let you leave the cell |

## Limits

- 10,000 rows and 702 columns; one sheet; no dates, no formats, no names for blocks, no functions beside the seven.
- Every line of a CSV file has as many fields as the widest, so one cell in ZZ10000 makes a file of seven million bytes.
- A number has eighteen digits above and below the line at most. One that needs more is `#NUM!`, never rounded, so a long chain of divisions ends there, where a program with binary fractions goes on with an error of its own. Powers are whole.
- A formula keeps its meaning and not its typing: spaces and parentheses that change nothing are gone when it is shown again. OpenFormula says a program should keep them.
- `1e3`, `$5`, `1,000` and dates are texts here. A formula longer than 1,000 characters is not read.
- Texts are compared by code point once capitals are gone, not by the rules of a language.
- No answer was taken from a running spreadsheet: the vectors are what the documents say, and where a document gives a rule and no example, the example is ours.
- The page was driven by a script in one browser, Chrome 159 without a screen. Its gate covers the types, the lint, the build and the calls into the program, not the drawing.
- The laws look at a corner of four rows and three columns, where cells meet. That an edit behaves alike far from it is what the code says, and no law.
