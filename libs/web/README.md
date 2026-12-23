# `web`

What a program keeps for people who ask from outside. `use web;` gives the kind `entity`: rows of one shape, each under an id.

```slg
use web;

entity Note(text: Text, pinned: Bool = false);

@uses(Note[id].write)
rule pin(id: Id[Note]) = {
  Note[id].pinned = true;
}

test two_notes_alike = {
  let milk = Note.add(Note("milk"));
  let more = Note.add(Note("milk"));
  pin(milk);
  assert Note[milk].pinned and not Note[more].pinned;
}
```

| Word | Is |
|---|---|
| `entity Note(..)` | two things of one name: the type of a row, `Note("milk")`, and the rows, `Note[id]`, a `Map[Id[Note], Note]` |
| `Note.add(row)` | a new row under an id that nothing has or had, and that id |

Rows change by the rules of the module that declares the entity, and by nothing else; another module can read them. Every entity brings the law that `add` makes one row more and changes none that is there. A request from outside comes by a trigger of [`http`](../http/README.md), and who may do what is the `@access` of a rule.

## Limits

- The law of an entity runs `add` alone, because a trace names its rules. What a module's own rules do to the rows is for its own laws.
- `@access`, `@tenant`, `@unique`, `@index` on an entity, `query`, `page` and `@live` of [29](../../docs/idea/29-first-vocabularies.md#web) are not here.
- No database stands behind it: the rows are a state of the program.
