# shop-api

> **One source, four servers.** A shop in 293 lines of spec-lang, without the empty ones and the comments, half of them laws and tests, is printed as a program that listens in Rust, TypeScript, Ruby and C++. They answer 400 steps in a row as the engine does, take turns on one file, and keep every order that they said was placed when they are killed.

The program is [`src/shop.slg`](src/shop.slg): goods on a shelf, orders that wait fifteen minutes for their money, cards that may have too little. `spec-lang build` prints it into [`gen/`](gen/). Nobody wrote a router, a parser of JSON, a status, a lock or a retry: [`http`](../../libs/http/README.md) says for every program how a request becomes a call, and [`cli`](../../libs/cli/README.md) what a store is.

<!-- quote pocs/shop-api/src/shop.slg "@why("the whole sum" "}" -->
```slg
@why("the whole sum leaves the card, or nothing does")
@on(http.post("/orders/{id}/pay"))
@access(Order[id].owner == by)
@uses(Order[id].write, cards[by].write, payments.write, clock.read)
@guard(Order[id].status == Open and now() < Order[id].until else Closed)
@fails(Declined)
pub rule pay(by: Id[User], id: Id[Order]) -> Order = {
  let total = Order[id].total;
  let left = cards[by] - total;
  if left < 0EUR { fail Declined(-left); }
  cards[by] = left;
  payments.push(Payment(id, amount: total));
  Order[id].status = Paid;
  return Order[id];
}
```

## Try it

`bin/regen` prints `gen/`, and `bin/build` in each folder of it makes the program. The store is `.shop.json` in the folder where the command runs, or the file that `SHOP_STORE` names.

```text
$ bin/shop bun supply tea "Green tea" 3.50EUR 20
$ key=$(bin/shop bun invite --money 10EUR)
$ bin/shop bun serve &
$ curl http://127.0.0.1:8080/goods
[{"sku":"tea","name":"Green tea","price":"3.50EUR","stock":20}]
$ curl -H "Authorization: Bearer $key" --json '{"lines":[{"sku":"tea","count":2}]}' http://127.0.0.1:8080/orders
{"id":4960036145,"owner":5973940371,"lines":[{"sku":"tea","count":2}],"total":"7.00EUR","until":"1798070939000000000","status":"Open","note":null}
$ curl -H "Authorization: Bearer $key" --json '{"lines":[{"sku":"tea","count":99}]}' http://127.0.0.1:8080/orders
{"error":"Short","data":{"sku":"tea","left":18}}
$ curl -H "Authorization: Bearer $key" --json '{"lines":[{"sku":"tea","count":100}]}' http://127.0.0.1:8080/orders
{"error":"BadRequest","parameter":"lines[0].count","why":"expected 1..=99"}
$ curl http://127.0.0.1:8080/orders
{"error":"Unauthorized"}
$ curl -H "Authorization: Bearer $key" http://127.0.0.1:8080/card
"10.00EUR"
$ kill %1
```

`bun scripts/readme.ts` types these lines and compares what comes back.

## What is judged

`bin/check apps` builds the programs and asks each of the judges below; `bun scripts/<judge>` asks one, of every program or of those named behind it.

| Judge | Asks | Of |
|---|---|---|
| [`same.ts`](scripts/same.ts) | 400 steps drawn from a seed: orders, payments, refusals, requests that are none, time that goes by. Each answer is the engine's own, in the words of `spec-lang run`; each server's bytes are the others'; each is an answer that [`openapi.json`](openapi.json) has, which all print | the engine, each server, and all in turns, 20 steps each, on one store |
| [`wire.ts`](scripts/wire.ts) | 57 things that an attacker sends, as bytes: lengths in two ways, headers and bodies that never end, thousands of connections that are closed at once, paths that lead up, values that want to be a header, 10,000 levels | each server |
| [`crowd.ts`](scripts/crowd.ts) | 600 requests of 50 customers at once for more than there is; then `kill -9` in the middle, eight times. The file is held against the laws, and against every answer that came. Then requests behind up to 20,000 things that are due: each has its answer. Then a store that takes no write for a while: the server lives on | each server |
| [`readme.ts`](scripts/readme.ts) | the lines above | each server |

## Laws

[`mistakes/table.json`](mistakes/table.json) has a mistake for each, but for two that `libs/web` has of every table ([why](mistakes/unplanted.json)). `bin/check planted`, a part of the gate, makes one at a time in a copy of the program and prints what the checks answer; every one named here has to be red.

| Planted mistake | Seen by |
|---|---|
| `cancel` puts nothing back | `goods_are_on_the_shelf_or_in_an_order`, `a_card_that_has_too_little` |
| `place` takes one of each good, whatever the count | `goods_are_on_the_shelf_or_in_an_order` |
| `expire` forgets the shelf | `goods_are_on_the_shelf_or_in_an_order` |
| `place` does not look at the stock | `goods_are_on_the_shelf_or_in_an_order` |
| a payment leaves the card as it is | `money_is_paid_or_on_a_card` |
| a payment is written down twice | `an_order_is_paid_once` |
| `place` takes a good on two lines | `an_order_names_a_good_once` |
| anybody may give up an order | `only_its_owner_changes_an_order`, `an_order_is_its_owners` |
| anybody may write on an order | `only_its_owner_changes_an_order`, `an_order_is_its_owners` |
| anybody may ask for an order | `an_order_is_its_owners` |
| anybody may pay an order | `an_order_is_its_owners` |
| `mine` gives the orders of all | `an_order_is_its_owners` |
| `expire` ends every order that is open | `an_order_waits_its_time` |
| `pay` does not ask whether the order has run out | `the_last_second` |
| `mine` gives the orders by their ids | `the_newest_is_last` |
| `pay` does not ask whether the order is open | `the_last_one` |

Three answers are worth reading. A `place` that does not look at the stock is stopped by a claim before any law: `stock` is `Int where self >= 0`. A customer who takes a good on two lines is shown by one call, `place(Id(1), lines: [Line("tea", count: 1), Line("tea", count: 1)])`. And no law sees a `pay` that does not ask whether the order is open: the `flow` refuses the payment too, so nobody pays twice, but the customer is told that the card has too little.

## Limits

- One process writes at a time, and a store is one file that is written whole: see [`http`](../../libs/http/README.md#limits).
- The card is a state of the shop. Money that another machine takes is a call to the outside, which no rule can wait for: it belongs in a `task`.
- The engine does not say what has a label, so `note` is compared between the servers only.
