# `payments`

Money from a card, through a provider that may not hear us, or whose answer we may not hear. `use payments;` gives one task and a bank to try it against:

```slg
use payments;

const ana: Id[User] = Id(1);

@retry(3, on: Unreachable)
@idempotent(order)
@uses(payments.charge)
task charge(order: Int) -> Bool = {
  let receipt = payments.charge(ana, amount: 20USD, key: "{order}");
  return receipt.accepted;
}

test a_lost_answer_costs_nothing = {
  net.drop(1);
  charge.start(7);
  tasks.drain();
  assert payments.taken == Map("7" -> 20USD);
}
```

| Word | Is |
|---|---|
| `payments.charge(who, amount:, key:)` | asks for the money and waits for the answer, a `Receipt(accepted)`. Fails `Unreachable`, and then nobody knows whether money moved |
| `key` | what the payment is for. The same key never takes money twice, so a task may ask again |
| `payments.ask`, `payments.answer` | the two calls it is made of |

## The bank of a test

| In a test | Does |
|---|---|
| `payments.taken` | the money that was taken, by key |
| `@given(Bank(refuses: true))` | refuses every card |
| `net.drop(1)`, `net.duplicate(1)` | loses or repeats a call, as of any handler |

The [suite](tests/once.slg) loses and repeats calls in both directions: a key costs its sum once.

[`mistakes/table.json`](mistakes/table.json) has a mistake for each law and property of [the suite](tests/), and the gate plants them one at a time: each has to turn red.

## Limits

- That the same key never takes money twice is a promise of the provider. The bank of a test keeps it; no run here shows that a real one does.
- A sum is in USD. There is no refund, no part of a sum, and no message from the provider hours later.
- One bank refuses every card or none.
- There is no runtime that reaches a provider.
- A program can call `payments.answer` without `payments.ask`: the bank of a test then says that it took the money, and nothing was taken. This is going to be closed before a runtime comes, as [`http`](../http/README.md#how-a-call-leaves) has it: call `payments.charge` and neither of the two.
