# 015 A page is a value

**Status:** accepted, 2026-12-23. `page`, `View[A]` and `acts` are in [`libs/web`](../../libs/web/README.md) and run in the engine. No browser shows a page and no server answers for one.

**Decision.** A page is a function from its parameters to a value of `View[A]`. `A` is a type of the program that lists what can be pressed. One rule takes who pressed and what, and does it:

```slg
use web;

entity Task(owner: Id[User], title: Text, done: Bool = false);

type Act = Complete(id: Id[Task]);

@access(Task[id].owner == by)
@uses(Task[id].write)
pub rule complete(by: Id[User], id: Id[Task]) = {
  Task[id].done = true;
}

@access(true)
@uses(Task.write)
pub rule press(by: Id[User], act: Act) = {
  match act {
    Complete(id) => { complete(by, id: id); }
  }
}

query mine(by: Id[User]) -> List[Task] = Task.values.filter(it.owner == by);

page Board(by: Id[User], tasks: List[Task] = mine(by)) -> View[Act] =
  Column(tasks.map(Check(it.title, on: it.done, press: Complete(it.id))));
```

| Rule | Because |
|---|---|
| Who pressed is never part of an act: `press(by, act)` takes it from the session | an act is what a client sends, and a client would say who it is |
| A page that hides a button protects nothing. The rule asks for itself, by `@access` | a client can send any act of the type, shown or not |
| A press on a row that is gone fails by name and changes nothing | a page is old as soon as it is shown |
| An act holds only what every target can write as data | it crosses the wire. An act that holds a function is refused today (`E-UNSUPPORTED`) |

**Why.** A `fn` calls no rule, so `toggle: complete(by, it.id)` in a page is refused (`E-EFFECT-KIND`), and what it means is a call that is not made yet. As a value of the program's own type it needs nothing new: a `match` over `Act` is checked to be complete, a test compares pages with `==`, `web.acts(page)` lists what a page offers, and a law draws presses like any other argument. In the to-do program of [24](../idea/24-examples.md#todo-a-web-feature) a law finds an empty title that way, by pressing.

**Rejected.** A form for a call that is not made yet: grammar for one domain, and it would carry `by` with it. A function in the view, `press: () => ..`: a value that holds a function has no `==`, so no test could compare a page. The name of a rule as a text: nothing checks it.

**Cost accepted.** Each act is named once more than the rule it leads to, in the type and in the `match`.

**Revisit when** a proof of concept has a page and every arm of its `match` only hands its fields on to a rule of the same name.

**Not claimed.** That a view says enough for a real page: it has six parts, no style and no layout but a column. That a form is typed in by anybody: a test writes the act that would be sent.
