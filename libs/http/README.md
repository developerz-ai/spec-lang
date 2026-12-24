# `http`

What somebody outside may ask for over the web, a server that answers, and what a task asks of another machine. `use http;` gives a trigger for each method:

```slg
use http;

type Seat = 1..=40;

state seats: Map[Seat, Id[User]];
state keys: Map[Text, Id[User]];

@why("whoever holds a key is its user")
@on(http.bearer())
fn who(key: Text) -> Option[Id[User]] = keys.get(key);

@why("one seat, once")
@on(http.post("/seats/{no}"))
@access(true)
@uses(seats[no].write)
@guard(not (no in seats) else Taken)
pub rule take(by: Id[User], no: Seat) = {
  seats[no] = by;
}

@why("the seats of whoever asks")
@on(http.get("/seats"))
@access(true)
pub fn mine(by: Id[User]) -> List[Seat] = seats.keys.filter(seats.get(it) == Some(by));

test a_seat_is_taken_once = {
  take(Id(1), no: 3);
  take(Id(2), no: 3) -> fail Taken;
  assert mine(Id(1)) == [3] and mine(Id(2)) == [];
}

@target(bun)
@bin("seats")
@store(file("seats.json"))
app Seats(rules: [take], queries: [mine], callers: [who]);
```

`spec-lang build . --app Seats --out out` prints a project whose `bin/build` makes `dist/seats`. `dist/seats serve` listens:

```text
$ curl -i -X POST -H 'Authorization: Bearer k1' http://127.0.0.1:8080/seats/3
HTTP/1.1 204 No Content
$ curl -H 'Authorization: Bearer k1' http://127.0.0.1:8080/seats
[3]
```

| Word | Is |
|---|---|
| `@on(http.get("/seats"))` | on a `fn` or a `query`: a question, which changes nothing because a `fn` cannot |
| `@on(http.post("/seats/{no}"))`, `put`, `patch`, `delete` | on a `rule`: what a request to that path does |
| `{no}` in a path | the parameter `no`, whose value stands there |
| `@on(http.bearer())`, `http.cookie("session")`, `http.header("x-key")` | on a `fn`: [who is asking](#who-asks) |
| `queries:`, `callers:` of an app | the `fn`s it answers questions with, and those that say who asks |
| `http.Path` | a path begins with a slash and has letters, digits, `.`, `_`, `~`, `-` and names in braces between its slashes, or the program is refused |
| `@bin`, `@store` | those of [`cli`](../cli/README.md): the executable, and the file of the states |

Only what the app names is served. A declaration with a parameter `by` says who may call it, by `@access`: without it the program is refused (`E-ACCESS-MISSING`).

## How a request becomes a call

| Parameter | Comes from |
|---|---|
| `by`, the first | [who asks](#who-asks). No request can say it: one with a `by` in it is refused like any with a name too many |
| one that the path has in braces | that part of the path, percent-decoded. A `/` in it is `%2F`. Before anything looks at a path its `.` and `..` are resolved, as a browser does |
| any other of `get` and `delete` | the query string, `?room=hall&day=2026-12-23` |
| any other of `post`, `put` and `patch` | the body, a JSON object with one member for each |

Each value is checked by the type of its parameter, claims included, before anything runs.

- **In a body** a value is what [the store](../cli/real/README.md#the-store) writes for its type: one table for the file, the log and the net.
- **In a path or a query string** it is that same text without the quotes: `7`, `true`, `lamp`, `2026-12-23`, `19.99USD`, `Open`. A `List` or a `Set` stands once for each item, `?tag=a&tag=b`, and is empty where it is missing. A type that JSON writes as an object or a nested list has no such form: `spec-lang build` refuses the rule, `E-UNSUPPORTED` at its line.
- **Left out** may be a parameter with a default, which it then has, and an `Option`, which is then `none`. Anything else that is missing, and any name that is no parameter, is an error.

What is wrong is told by its name, the first thing first:

```text
$ curl --json '{"no": 41, "note": "hi"}' http://127.0.0.1:8080/hold
{"error":"BadRequest","parameter":"note","why":"no parameter of this request"}
$ curl --json '{"no": 41}' http://127.0.0.1:8080/hold
{"error":"BadRequest","parameter":"no","why":"expected 1..=40"}
```

It names the place, `lines[2].sku`, and the type. It never repeats the value that was sent.

## What an answer is

| The call gave | Status | Body |
|---|---|---|
| a value | 200 | its JSON, by the table of the store. An `Int` beyond 2^53, which no store takes, has all its digits here |
| `()` | 204 | none |
| a refusal | by [the next table](#which-refusal-is-which-status) | `{"error":"Taken"}`, and the data of the error by its names: `{"error":"Taken","data":{"seat":3}}` |

Every body is `application/json` with `Cache-Control: no-store` and `X-Content-Type-Options: nosniff`. A value goes into a body only, never into a header or a status line.

### Which refusal is which status

**A refusal of the program is 409, but for what is not there, 404.** One table for every rule:

| Refused by | Status |
|---|---|
| an `error` of [`errors`](../errors/README.md) with `@status(n)` | `n` |
| `Missing`, `NotFound`, an `@access` without an `else` | 404, always as `NotFound`: whether something exists is not told |
| `Forbidden` | 403 |
| any other error of the program, of a `@guard` or a `fail` | 409 |
| `Contended`: another process has the store, or it cannot be written | 503 with `Retry-After: 1`; nothing was done |
| a value or a world that [the store cannot hold](../cli/README.md#what-an-app-keeps) | 507, `Full`; nothing was done |
| a stop: a broken claim, an `Int` without room, a `?hole` | 500, `Stopped`; nothing was done, and the server goes on. The code is in the log |

### What never reaches the program

| The request | Status | `error` |
|---|---|---|
| is no HTTP/1.1, says its length in two ways, or has a method that HTTP does not have | 400, 501 or 505, and the connection ends | no body |
| asks for a path that nothing answers | 404 | `NotFound` |
| asks with another method: `Allow` has those there are | 405 | `MethodNotAllowed` |
| has a body that is not `Content-Type: application/json` | 415 | `UnsupportedMediaType` |
| does not say who asks where a `by` is needed, or by a key of nobody | 401, with `WWW-Authenticate` | `Unauthorized` |
| would change something and comes from a page of another site | 403 | `CrossSite` |
| has a parameter that is wrong, missing or too many; a body that is no JSON in UTF-8, has a key twice or more than 64 levels | 400 | `BadRequest` |

`HEAD` is `GET` without the body. `OPTIONS` answers 204 with `Allow`; no other site is let in (`Access-Control-*`), so a page has to be of the same origin.

### Limits of a request

| | At most | Else |
|---|---|---|
| the line of the request and its headers | 16 KiB, 100 headers | 431 |
| the body | 1 MiB | 413 |
| the time until a request is there, and between two on one connection | 10 s, looked at every few seconds | the connection ends |
| requests at once | 1,024 | 503, `Busy` with `Retry-After: 1` |

## Who asks

The server never guesses who a caller is and there is no way to say it that needs no key. The program says it, with a `fn` that is given what the request carries and answers with an id or `none`:

| Trigger of the `fn` | Is given |
|---|---|
| `http.bearer()` | the key in `Authorization: Bearer <key>` |
| `http.cookie("session")` | the value of that cookie |
| `http.header("x-key")` | that header. Whoever can send it can be anybody that the `fn` believes: use it behind a proxy that sets it and lets no other through |

It has one parameter, a `Text` or a `Token`, and gives an `Option` of the type of `by`. An app may have several in `callers:`; the first whose header is there decides, and `none` is 401. An app that names a rule or a query with a `by` and no caller is refused when it is built. Where `by` is an `Option`, whoever sends no key is `none`, and a wrong key is 401 still.

A browser speaks for its user whoever wrote the page: it sends a cookie along, and it reaches what listens on `127.0.0.1` alone. So a request that would change something and has an `Origin` other than its own `Host` is refused, whatever its key. A proxy before the server has to hand the `Host` on.

## The server

`<bin> serve [--host <address>] [--port <number>]` stays until SIGINT or SIGTERM. It listens on `127.0.0.1:8080` when it is not told otherwise: whoever wants it to be reached from another machine says so, `--host 0.0.0.0`, and puts something with TLS before it. Port 0 is one that is free. The first line on standard error says where it listens. The other commands of the app, by `cli`, work beside it on the same store.

- **An answer is kept.** A call is in the file before its answer leaves. A kill loses no answered request; one without an answer was done whole or not at all.
- **One writer.** Calls run one after the other, on the world as the last one left it, whichever process that was. Those that wait together are written together, and each has its own answer: a refusal undoes itself alone.
- **A question waits for no write.** It sees the world after some call, never half of one.
- **What waits goes on**: timers, deadlines, events, and tasks with their calls to the outside, as in [`serve` of `cli`](../cli/real/README.md#what-waits). It has the same place as that one: a second server on the store waits for it before it listens.
- **A signal** ends it after the answers under way, with exit code 0. For calls to the outside that are out it waits 5 s at most.

### What it writes down

A line of JSON for each request on standard error:

```json
{"at":"2026-12-23T21:58:45.012Z","method":"POST","path":"/seats/{no}","call":"seats.take","by":7,"status":409,"error":"Taken","ms":0.8}
```

The path is the one that the program wrote, not the one that was sent, and no value of a request is in it but `by`. So nothing under `@pii` or `@secret` can be; a `by` with such a label is left out too.

## What a client reads

`<bin> openapi` prints the document of the app in OpenAPI 3.1: each path with its parameters, body, answer, errors and `@why`. It is made of the declarations and nothing else, so it is the same in every language, byte for byte.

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
| `http.is_public(host)` | whether everybody reaches this host, as far as its spelling says: not this machine, not what stands inside a network. For an address that somebody else gave. Public is only what is written in one of three ways, in any case: a name of letters, digits and `-` whose last label is none that IANA or a network keeps (`localhost`, `internal`, `lan`); four numbers without a zero before them; an IPv6 address in its `[ ]`. An address must also lie outside of what [IANA](https://www.iana.org/assignments/iana-ipv4-special-registry) lists as special, and one of IPv6 inside of what it has [given out](https://www.iana.org/assignments/ipv6-unicast-address-assignments). All else is refused, for others read more: `0x7f.1`, `127.1` and `[::ffff:7f00:1]` are 127.0.0.1 to a resolver |
| `http.reply(503, body: "..")` | in a test: what is answered from here on. Until then it is 200 |
| `http.calls` | in a test: every request that came there, in order, whether or not its answer was heard |
| `net.drop(1)`, `net.drop(1, leg: request)` | in a test: the next answer is lost, or the next request |

## Limits

- Strangers attack what listens, and three things are left to a proxy in front of it. It speaks no TLS: a key goes over the wire as it is. It counts nobody's requests, so whoever wants can ask, and guess keys, as fast as it answers. It does not know who is behind a proxy: `X-Forwarded-For` is a header like any other, and no line of the log has an address.
- HTTP/1.1 without compression, files, streams and websockets. An answer is whole and in memory.
- `@page(20)` of a `query` changes nothing here: the answer has all of it.
- No rule sets a header, so none sets a cookie: whoever signs somebody in does it before this server.
- It answers whatever `Host` a request names, so a page can give its own name the address `127.0.0.1` and read what a `get` without a `by` tells everybody.
- A key is looked for as any key of a `Map`, in a time that depends on it. Keys of `random.token()` have 128 bits; a word that somebody chose is no key.
- The trigger is the runtime's: `spec-lang test` calls the rule, as it calls any other, and sends no request.
- Nothing sends a request: `http.call` runs in tests, and an app that reaches it is refused.
- The other machine of a test gets a `POST` with a text, and every machine says the same.
- A call is two steps, the request and its answer, so a law whose tasks call out is asked of the loss of either.
- `is_public` looks at the host as it is written and asks no DNS. Whoever owns a public name can have it lead to 127.0.0.1, and a second later somewhere else: whoever connects has to ask `is_public` again of the address that they connect to. A name that only a network of one's own knows, `db.prod`, and machines of one's own that have public addresses, count as public.
- It refuses what some could reach: `a.example.` with its dot, a name with `_` or with letters outside of ASCII (their `xn--` form is taken), an IPv6 address without its brackets or with an IPv4 one at its end, and what IANA gives out of IPv6 after 2026-12-24, until it stands in [`contract.slg`](contract.slg).
- What signs in a real request is not said here: in a test `verifies` compares the secret itself.
