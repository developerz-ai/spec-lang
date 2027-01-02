# `vocab`

What the template of a `kind` is written with, and what a library says of a call to the outside. A library or a module that declares either says `use vocab;`; a program that only uses them does not.

## In a template

Of a kind ([09](../../docs/idea/09-vocabularies.md#a-kind-is-a-template)):

| Word | Answers, when a use is opened |
|---|---|
| `given(note)` | whether the use has the note, one that `@allows` the kind |
| `path(this)` | the module and the name of the use, `"seats.Taken"` |
| `raised(this)` | where the program raises this error: a set of `"access"`, `"guard"` and `"fail"` |
| `@when(p)` | the use has this part only where `p`, made of what is known, holds |
| `@each(f in data)` | a copy of the child for each item of a list of the use: its fields, the uses of a note, what a note lists; on a parameter of a child, a parameter for each |
| `@requires(p, "..")` | on a kind, or on a note with children: a use where `p` does not hold is `E-KIND-FORM`, told in this text |
| `@repeats` | on a note: it may stand on one declaration more than once |

Each is bound to a meaning of the toolchain by its symbol (`foreign expand "given"`), so another library could give it another name. Only a template calls them.

## On a parameter of a call

| Word | Says |
|---|---|
| `@known_by key: Text` | whoever is asked twice under one value of this parameter does it once. A task that can be tried again and may make another value then is `E-OPEN`, also where the value is the default of one that is left out |
| `@known_by("Idempotency-Key") headers: Map[Text, Text]` | the same of the entry of a `Map` with this name, in capital or in small letters. A call that leaves it out gets a key from the app, its number among the steps: `E-OPEN` where that may be another in the next try |
| `@only_asks(Get) method: Method` | where this parameter is known to be this variant the call changes nothing, so it needs no key |

They stand on a `task` of a library, as `http.call` and `payments.charge`, on a `task` operation of a handler, and on those of a program:

```slg
use vocab;

@uses(bank.pay)
handler bank {
  @why("takes the money")
  @uses(bank.pay)
  @fails(Unreachable)
  task pay(order: Int, @known_by key: Text);

  test paid -> Set[Text];
}

handler Till(keys: mut Set[Text] = Set()) = {
  bank.pay(_, key) -> keys.insert(key);
  bank.paid -> keys;
}

@idempotent(order)
@retry(5, on: Unreachable)
@uses(bank.pay)
task charge(order: Int) = {
  bank.pay(order, key: "charge-{order}");
}

test one_key_however_many_answers_are_lost(lost: 0..=4) = {
  net.drop(lost);
  charge.start(7);
  tasks.drain();
  assert bank.paid == Set("charge-7");
}
```

What it means for a program: [decision 023](../../docs/decisions/023-a-call-is-known-by-its-number.md).

## Limits

- `@explain`, `@reads`, `@writes` and `@bridges` of the design are not here.
- That whoever is asked keeps a key is what the library says of them; no run shows it.
- `raised` sees a guard and a `fail` in a rule or a function of the program, each by the name of the error. An error that only reaches the caller through a value, `Err(e)`, is not seen.
