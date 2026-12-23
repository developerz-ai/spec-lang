# `http`

What somebody outside may ask for over the web. `use http;` gives the trigger `http.post`:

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

## Limits

- No server listens. A test calls the rule, as it calls any other; what the trigger adds is that the rule counts as reachable from outside.
- Two rules on one path are not refused.
- `http.call`, `http.get` and the simulated other side of [28](../../docs/idea/28-standard-library.md) are not here.
