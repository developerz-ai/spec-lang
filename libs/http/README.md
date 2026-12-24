# `http`

What somebody outside may ask for over the web, and what a task asks of another machine. `use http;` gives the trigger `http.post` and the task `http.call`:

```slg
use http;

state seats: Set[1..=40];

@why("one seat, once")
@on(http.post("/seats"))
@uses(seats[no].write)
@guard(not (no in seats) else Taken)
pub rule take(no: 1..=40) = {
  seats.insert(no);
}

test a_seat_is_taken_once = {
  take(3);
  take(3) -> fail Taken;
}
```

| Word | Is |
|---|---|
| `@on(http.post("/seats"))` | the rule is what a request to that path does; its parameters are what was sent |
| `http.Path` | a path begins with a slash, or the program is refused |

A parameter `by` is whoever asks, and a rule that takes one owes an `@access`: without it the program is refused (`E-ACCESS-MISSING`).

## A call to another machine

```slg
use http;

const SHOP: Url = url"https://shop.example/orders";

state open: Set[Id[Order]];

@retry(3, backoff: 1min, on: Unreachable)
@idempotent(order)
task tell(order: Id[Order]) = {
  let reply = http.call(SHOP, body: "{order}", headers: Map("key" -> "{order}"));
  if not reply.ok() { fail Unreachable; }
  told(order);
}

rule told(order: Id[Order]) = {
  open.remove(order);
}

@given(open -> Set(Id(1)), http.reply(503))
test it_is_told_once_the_shop_is_there_again = {
  tell.start(Id(1));
  clock.advance(1min);
  assert open == Set(Id(1)) and http.calls.size == 2;
  http.reply(200);
  tasks.drain();
  assert open == Set() and http.calls.all(it.headers["key"] == "Id(1)");
}
```

| Word | Is |
|---|---|
| `http.call(url, body:, headers:, sign:)` | asks and waits: a `Reply` with its `status` and `body`. A 503 is a reply, and no reply is `Unreachable`. Only a task may, and it states `http.call` in `@uses` |
| `reply.ok()` | the status is one of 200 to 299 |
| `sign: Some(secret)` | the receiver can tell who sent it, `call.verifies(secret)`. The parameter is `@secret` |
| `http.is_public(host)` | whether everybody reaches this host: not this machine, not what stands inside a network. For an address that somebody else gave |
| `http.reply(503, body: "..")` | in a test: what is answered from here on. Until then it is 200 |
| `http.calls` | in a test: every request that came there, in order, whether or not its answer was heard |
| `net.drop(1)`, `net.drop(1, leg: request)` | in a test: the next answer is lost, or the next request |

## Limits

- No server listens. A test calls the rule, as it calls any other; what the trigger adds is that the rule counts as reachable from outside.
- Two rules on one path are not refused.
- Nothing sends a request either: `http.call` runs in tests, and an app that reaches it is refused.
- A request is always a `POST` with a text. In a test every machine says the same.
- A call is two steps, the request and its answer, so a law whose tasks call out is asked of the loss of either.
- `is_public` looks at the host as it is written. A name can lead inside all the same, so whoever sends has to look at the address it leads to again.
- What signs in a real request is not said here: in a test `verifies` compares the secret itself.
