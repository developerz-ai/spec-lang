# `mobile`

A program on a phone writes what it keeps whether anybody can be reached or not, and meets its other copies later. `use mobile;` gives `entity` of [`web`](../web/README.md) too, and:

```slg
use mobile;

@access(owner -> all)
@sync(newer)
entity Note(owner: Id[User], text: Text, edits: Int = 0);

fn newer(mine: Note, theirs: Note) -> Note = [mine, theirs].max((it.edits, it.text));

@on(location.update(every: 1min))
@permission("say where the note was written")
@uses(Note[id].write)
rule edit(id: Id[Note], text: Text) = {
  Note[id].text = text;
  Note[id].edits = Note[id].edits + 1;
}

@why("which of two copies was there first makes no difference")
law either_first(a: Note, b: Note) =
  newer(a, theirs: b).text == newer(b, theirs: a).text;
```

| Word | Is |
|---|---|
| `@sync(merge)` on an entity | `merge(mine, theirs)` is a `fn` of the program that makes one row of two copies |
| `Note.receive(by, copy: row)` | what comes with `@sync`: a copy that another device of `by` sent. It is kept, or merged into the row that is there. With `@access(owner -> all)` on the entity a copy of somebody else's row is `Missing` |
| `location.update(every: 5s)` | in `@on` of a rule: the phone says where it is |
| `@permission("draw your route")` on a rule | the phone asks its owner for what the trigger needs, once and in these words |

Copies come late, twice and in any order. So a `merge` that is right gives the same for either order, for one copy twice, and for three in any grouping, and a law over values asks for that: [the suite](tests/notes.slg).

[`mistakes/table.json`](mistakes/table.json) has a mistake for each law and property of [the suite](tests/), and the gate plants them one at a time: each has to turn red.

## Limits

- Nothing sends a copy: which device sends which row to whom, and when, is its runtime's, and there is none.
- A row that is removed on one device comes back with the next copy of another. Whoever removes keeps the row and marks it.
- `every` is a wish. No test says that a phone was asleep, or that its owner said no to `@permission`.
- `build` refuses a rule with `@permission`: no printed program asks its owner anything yet, and one that did not ask would be wrong in silence.
- One example of the docs and this suite use it.
