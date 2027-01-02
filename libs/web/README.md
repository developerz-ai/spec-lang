# `web`

What a program keeps for people who ask from outside. `use web;` gives three kinds: `entity`, rows of one shape, each with an id; `query`, a question about them; and `page`, what somebody sees and can press.

```slg
use web;

entity Note(text: Text, pinned: Bool = false);

@uses(Note[id].write)
rule pin(id: Id[Note]) = {
  Note[id].pinned = true;
}

query on_top() -> List[Note] = Note.values.filter(it.pinned);

test one_is_pinned = {
  let milk = Note.add("milk");
  let more = Note.add("bread");
  pin(milk);
  assert on_top().map(it.id) == [milk] and not Note[more].pinned;
}
```

| Word | Is |
|---|---|
| `entity Note(..)` | two things of one name: the type of a row, which has a field `id` before its own, and the rows, a `Map[Id[Note], Note]`: `Note[id].text`, `Note.values` |
| `Note.add("milk")` | a new row, its fields as they are declared, defaults included; gives back its `id`, which nothing has or had |
| `query on_top() -> T = ..` | a function that answers from what is kept and changes nothing |
| `@page(20)` on a query | `mine.pages(..)` too: the whole answer in pieces of 20, the last one shorter. A plain call has it whole |
| `@access(owner -> all)` on an entity | whoever is not the `owner` of a row finds none to write there: `Missing` |
| `@unique(book, no)` on an entity | a law: no two rows are alike in all of these fields, whichever rule wrote them. It refuses nothing: a rule that could break it needs a `@guard` |
| `@append` on an entity | a law: a row that is there stays as it is, whichever rule comes |
| `@tenant(owner)` on an entity | what is made of a row goes to its `owner` alone, or the program is refused: a query without `it.owner == by` is offered it ([018](../../docs/decisions/018-a-tenant-is-checked-never-filtered.md)) |
| `@index(a, b, c)` on an entity, `@live` on a query | said for a store and for a page, up to three fields; what a program does is the same without them |

Rows change by the rules of the module that declares the entity, and by nothing else; another module can read them. Every entity brings two laws: `add` makes one row more and changes none that is there, and each row has the id it stands under. A request from outside comes by a trigger of [`http`](../http/README.md), whose server keeps the rows in a file; who may do what is the `@access` of a rule or a query.

## A page

A page is a value ([015](../../docs/decisions/015-a-page-is-a-value.md)). What can be pressed on it is a type of the program, and one rule does it:

```slg
use web;

entity Lamp(owner: Id[User], room: Text, lit: Bool = false);

type Act = Light(id: Id[Lamp]);

@why("for whoever the session says it was")
@access(Lamp[id].owner == by)
@uses(Lamp[id].write)
rule light(by: Id[User], id: Id[Lamp]) = {
  Lamp[id].lit = true;
}

@access(true)
@uses(Lamp.write)
rule press(by: Id[User], act: Act) = {
  match act {
    Light(id) => { light(by, id: id); }
  }
}

query mine(by: Id[User]) -> List[Lamp] = Lamp.values.filter(it.owner == by);

@at("/")
page House(by: Id[User], lamps: List[Lamp] = mine(by)) -> View[Act] =
  Column(lamps.map(Check(it.room, on: it.lit, press: Light(it.id))));

const ana: Id[User] = Id(1);

const bob: Id[User] = Id(2);

test a_lamp_is_lit_by_its_owner = {
  let hall = Lamp.add(ana, room: "hall");
  assert House(ana) == Column([Check("hall", on: false, press: Light(hall))]);
  press(bob, act: Light(hall)) -> fail NotFound;
  press(ana, act: Light(hall));
  assert House(ana) == Column([Check("hall", on: true, press: Light(hall))]);
}

app Home(rules: [press], pages: [House]);
```

| Word | Is |
|---|---|
| `page House(..) -> View[Act] = ..` | a function that changes nothing. A parameter may default to the query that feeds it |
| `Heading(text)` `Words(text)` | what is read |
| `Button(label, press:)` `Check(label, on:, press:)` | what is pressed, and the act that it sends |
| `Form(label, press:)` | asks for each field of its act; the act says what stands there before anybody types |
| `Column(parts)` | one under the other |
| `web.acts(page)` | every act that the page offers, from top to bottom |
| `@at("/")` | the path that a browser asks for |
| `app Home(pages: [House])` | the pages of an app |

A page that hides a button protects nothing: a client can send any act of the type. So the rule asks for itself, by `@access`, and who pressed is given to it by the session and is no part of an act, or a client could say who it is.

[`mistakes/table.json`](mistakes/table.json) has a mistake for each law and property of [the suite](tests/), and the gate plants them one at a time: each has to turn red.

## Limits

- The two laws that every entity has run `add` alone. What a module's own rules do to the rows is for its own laws, for `@append` and for `@unique`.
- `add` takes the fields as its parameters, so a field cannot have the name of something else in its module (`E-NAME-SHADOW`).
- `@cascade` on an entity, and cursors for `@page`, of [29](../../docs/idea/29-first-vocabularies.md#web) are not here.
- No database stands behind it: the rows are a state of the program, all of them in memory and in [one file](../cli/real/README.md#the-store). No browser shows a page, nobody types into a form, and no session is there: a test says who pressed.
- A page may take `by` without an `@access`: what it shows is what its queries give. With one, `@access(by == ana)`, it is `NotFound` for everybody else.
