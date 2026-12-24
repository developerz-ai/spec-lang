# 021 A request is a call

**Status:** accepted, 2026-12-24. [`libs/http`](../../libs/http/README.md) does it in all four languages, judged by [`pocs/shop-api`](../../pocs/shop-api/README.md).

**Decision.** A program never meets a request. A trigger says where a declaration is asked for, and the request becomes a call of it or is answered before the program hears of it:

```slg
use http;

type Seat = 1..=40;

state seats: Map[Seat, Id[User]];
state keys: Map[Text, Id[User]];

@on(http.bearer())
fn who(key: Text) -> Option[Id[User]] = keys.get(key);

@on(http.put("/seats/{no}"))
@access(true)
@uses(seats[no].write)
@guard(not (no in seats) else Taken)
pub rule take(by: Id[User], no: Seat) = {
  seats[no] = by;
}
```

| Rule | Because |
|---|---|
| `{no}` in the text of a trigger is a parameter by its name, and nothing is computed there | the path says once what comes from it. The name of nothing is a mistake at that place (`E-NOTE-ARG`) |
| Whoever changes something is a `rule`, whoever answers a question a `fn` or a `query` | a `GET` that changes nothing is no promise of its author: a `fn` cannot |
| Every value is checked by the type of its parameter, claims included, before anything runs | the guard of a rule asks about the state it finds, never about the form of what was sent |
| JSON is that of the store. An `Option` that is left out is `none` | one table to know, for the file, the log and the net |
| A refusal is 409; `NotFound` and `Missing` are 404; `@status(n)` says another | a refusal is about the state that was found, and whoever names the error need not think of a number. A row of somebody else and one that is not there are told alike |
| `by` comes from a `fn` of the program that is given a key, and an app without one is refused | no default could say who somebody is without letting anybody be anybody |

**Why.** What a law was checked for holds of the server, because the server does nothing but call. A test of the rule is a test of the answer. And a client's document, `<bin> openapi`, is made of the declarations alone.

**Rejected.** A `Request` that a rule reads and a `Response` that it builds: every program would check its input itself, and no law would know what a request can be. A status in each `fail`: two rules would give one error two. A parameter that is wrong as 422: two codes for one mistake of a client. A session as part of the library: who somebody is belongs to the program, and a store of sessions is a state like any other.

**Cost accepted.** No rule sets a header or a cookie, sends a file or a stream, or answers with another form than JSON. Whoever needs that stands something before the server.

**Revisit when** a program needs an answer that is not JSON, or a proof of concept shows the same `fn who` in every app.

**Not claimed.** That one file and one writer are enough for a large shop: [the limits](../../libs/http/README.md#limits) say what is measured and what is not.
