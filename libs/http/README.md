# `http`

What somebody outside may ask for over the web, a server that answers, and what a task asks of another machine. `use http;` gives a trigger for each method:

```slg
use http;

type Seat = 1..=40;

state seats: Map[Seat, Id[User]];
state keys: Map[Text, Id[User]] = Map("k1" -> Id(1), "k2" -> Id(2));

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
| `rules:`, `queries:`, `callers:` of an app | the rules somebody may ask for, the `fn`s it answers questions with, and those that say who asks. What it leaves out has no path, also where one that it names calls it |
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
- **In a path or a query string** it is that same text without the quotes: `7`, `true`, `lamp`, `2026-12-23`, `19.99USD`, `Open`, a variant as the program writes it, where [a shell](../cli/README.md#what-a-user-writes) takes `open` too. A `List` or a `Set` stands once for each item, `?tag=a&tag=b`, and is empty where it is missing. A type that JSON writes as an object or a nested list has no such form: `spec-lang build` refuses the rule, `E-UNSUPPORTED` at its line.
- **Left out** may be a parameter with a default, which it then has, and an `Option`, which is then `none`. Anything else that is missing, and any name that is no parameter, is an error.

What is wrong is told by its name, the first thing first:

```text
$ curl --json '{"no": 41, "note": "hi"}' http://127.0.0.1:8080/hold
{"error":"BadRequest","parameter":"note","why":"no parameter of this request"}
$ curl --json '{"no": 41}' http://127.0.0.1:8080/hold
{"error":"BadRequest","parameter":"no","why":"expected 1..=40"}
```

It names the place, `lines[2].sku`, and the type. It never repeats the value that was sent.

## What hangs on the time

A `fn` reads no clock, and a parameter for the time would be said by whoever asks: `GET /late?at=0`. So a rule on a timer keeps what the time has changed, and the `fn` reads that:

```slg
use http;

type Loan(book: Text, due: Time);

state loans: Map[Int, Loan];
state late: Set[Int];

@why("a book, for an hour")
@on(http.post("/loans/{no}"))
@access(true)
@uses(loans[no].write, clock.read)
pub rule lend(no: Int, book: Text) = {
  loans[no] = Loan(book, due: now() + 1h);
}

@why("which loans are over, looked up every minute")
@on(every(1min))
@uses(late.write, loans.read, clock.read)
rule look() = {
  late = Set();
  for loan in loans.entries.filter(it.value.due < now()) { late.insert(loan.key); }
}

@why("the books that somebody waits for")
@on(http.get("/late"))
@access(true)
pub fn overdue() -> List[Text] = loans.entries.filter(it.key in late).map(it.value.book);

test a_loan_is_late_a_minute_after_it_was_due = {
  lend(7, book: "Emma");
  clock.advance(1h);
  assert overdue() == [];
  clock.advance(1min);
  assert overdue() == ["Emma"];
}
```

What is told is as old as the timer lets it be, here a minute. Where that is too much, a rule with a path looks at the clock itself: what it does by `now()` is never later than the call.

## What an answer is

| The call gave | Status | Body |
|---|---|---|
| a value | 200 | its JSON, by the table of the store. An `Int` beyond 2^53, which no store takes, has all its digits here |
| `()` | 204 | none |
| a refusal | by [the next table](#which-refusal-is-which-status) | `{"error":"Taken"}`, the data of the error by its names, and the sentence of an `error` of [`errors`](../errors/README.md): `{"error":"Taken","data":{"seat":3},"why":"seat 3 is taken"}` |

**What an error says goes to whoever is refused.** Its data goes out whole, a `@pii` field too: the label there is the program's word that the caller may see it. A `@secret` in it, and any label in the sentence, are refused (`E-LABEL-FLOW`). A sentence that stops, or is empty, is left out, and the answer is the same without it: so the document does not promise a `why`.

**A value goes out whole too**, with every `@secret` and `@pii` in it, for it goes to whoever asked, and a rule that makes a key has to hand it out once. Whoever does not want that returns a type without them:

```slg
type User(name: Text, @pii mail: Text, @secret key: Text);

type Shown(name: Text);

state users: Map[Id[User], User];

@access(by in users)
pub fn me(by: Id[User]) -> Shown = Shown(users[by].name);

@given(users -> Map(Id(1) -> User("Ann", mail: "ann@x.example", key: "k1")))
test only_the_name_goes_out = {
  me(Id(1)) -> Shown("Ann");
  me(Id(2)) -> fail NotFound;
}
```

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
| a fault of the runtime itself, whatever it is | the same, with the code `E-RUNTIME`: it costs the request that it came of and no other. A line before that of the request says what it was, and none of its values |

### What never reaches the program

| The request | Status | `error` |
|---|---|---|
| is no HTTP/1.1, says its length in two ways, or has a method that HTTP does not have | 400, 501 or 505, and the connection ends | no body |
| asks for a path that nothing answers | 404 | `NotFound` |
| asks with another method: `Allow` has those there are | 405 | `MethodNotAllowed` |
| has a body that is not `Content-Type: application/json`, alone or with `charset=utf-8` | 415 | `UnsupportedMediaType` |
| has a body and is a `GET` or `HEAD` | 400 | `BadRequest` |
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
| the time in which nothing of an answer is taken | 10 s; whoever takes 20 kB a second has all the time they need (Limits) | the connection ends |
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
- **One writer.** Calls run one after the other, on the world as the last one left it, whichever process that was. Those that wait together, 256 at most, are done in one write, and each has its own answer: a refusal undoes itself alone. So 64 callers at once had 10 to 20 times as many calls written in a second as one alone: 2,260 for 115 in Rust, 1,139 for 79 in TypeScript, 2,158 for 108 in C++, 771 for 76 in Ruby (a small store, 3 s of each on 2026-12-25, on Linux and a busy machine).
- **A question waits for no write.** It sees the world after some call, never half of one.
- **A store that takes no write** for a while, as on a full disk, is a 503 to whoever asks for one, and ends nobody.
- **What waits goes on**: timers, deadlines, events, and tasks with their calls to the outside, as in [`serve` of `cli`](../cli/real/README.md#what-waits). It has the same place as that one: a second server on the store waits for it before it listens.
- **It listens after its first turn**, in which it does what fell due while it was away, and for which it waits however long another process has the store. So whoever reads that it listens asks of a world that is up to date, and a store that nobody can read ends it before anybody asks. One that takes no write for a while does not hold it up.
- **A signal** ends it after the answers under way, with exit code 0. For calls to the outside that are out it waits 5 s at most.

### What it writes down

A line of JSON for each request on standard error:

```json
{"at":"2026-12-23T21:58:45.012Z","method":"POST","path":"/seats/{no}","call":"seats.take","by":7,"status":409,"error":"Taken","ms":0.8}
```

The path is the one that the program wrote, not the one that was sent, and no value of a request is in it but `by`. So nothing under `@pii` or `@secret` can be, for a `by` with such a label is left out. `by` is written also where it was found through a `@secret` table; give `by` a label and it stays out.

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
  let reply =
    http.call(SHOP, body: order.text, headers: Map("Idempotency-Key" -> "order-{order.text}"));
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
  assert open == Set() and http.calls.all(it.headers["Idempotency-Key"] == "order-1");
}
```

| Word | Is |
|---|---|
| `http.call(url, body: ..)` | asks and waits: a `Reply` with its `status` and `body`. A 503 is a reply, and no reply is `Unreachable`. Only a task may, and it states `http.call` in `@uses`. [Its parameters](#how-a-call-leaves) |
| `reply.ok()` | the status is one of 200 to 299 |
| `sign: Some(secret)` | the receiver can tell who sent it: in a test `call.verifies(secret)` |
| `http.is_public(host)` | whether everybody reaches this host, as far as its spelling says: not this machine, not what stands inside a network. For an address that somebody else gave. Public is only what is written in one of three ways, in any case: a name of letters, digits and `-` whose last label is none that IANA or a network keeps (`localhost`, `internal`, `lan`); four numbers without a zero before them; an IPv6 address in its `[ ]`. An address must also lie outside of what [IANA](https://www.iana.org/assignments/iana-ipv4-special-registry) lists as special, and one of IPv6 inside of what it has [given out](https://www.iana.org/assignments/ipv6-unicast-address-assignments). All else is refused, for others read more: `0x7f.1`, `127.1` and `[::ffff:7f00:1]` are 127.0.0.1 to a resolver |
| `http.reply(503, body: "..")` | in a test: what is answered from here on, in the tests and laws that start there too. Until then it is 200 for each call that may leave, so a law without it never sees another status: `@given(http.reply(503))`. A call that may not leave is `Unreachable` there too |
| `http.calls` | in a test: every request that came there in this test, in order, whether or not its answer was heard; none of those of a test it starts from |
| `net.drop(1)`, `net.drop(1, leg: request)` | in a test: the next answer is lost, or the next request |

### How a call leaves

In an app `http.call` is one HTTP/1.1 request on a connection of its own, the same bytes in every language. `cli` says [when it leaves and what a kill repeats](../cli/real/README.md#what-waits). The exchange is `http.answer`: `http.send` is over at once and nothing leaves by it, so whoever is killed between the two has asked nobody. A request that may not leave comes to `http.refuse` in place of `http.send`, which says why and fails.

**Nothing leaves around the check.** What `http.send` and `http.answer` take only this library can make, and does so of a request that may leave: a program that calls them itself is refused (`E-TYPE-MISMATCH`, `E-NAME-PRIVATE`). The runtime of each language asks the same of every request once more, before it looks a name up and before a proxy hears of it.

| Parameter | What leaves |
|---|---|
| `url` | `https://` or `http://`; the path and the query as the `Url` has them, never its fragment |
| `method: Post` | `Get`, `Post`, `Put`, `Patch` or `Delete` |
| `body: ""` | its UTF-8 bytes with `Content-Length`; none with `Get`. Whoever is told an `Id` wants its number: that is `order.text`, `7`, where `"{order}"` sends `Id(7)` |
| `headers: Map()` | each as it is written. Without a `content-type` there is `text/plain; charset=utf-8` where there is a body, without a `user-agent` there is `spec-lang` |
| `@secret bearer: none` | `Authorization: Bearer <token>` |
| `@secret keys: Map()` | headers too, for a key that somebody wants in `x-api-key`: each a name and a `Token` |
| `@secret sign: none` | the three headers of [Standard Webhooks](https://www.standardwebhooks.com): `webhook-id`, `webhook-timestamp` and `webhook-signature: v1,<base64>`, HMAC-SHA-256 over `<id>.<timestamp>.<body>`. The secret is an `http.Secret`: `whsec_` and 24 to 64 bytes in base64. `http.secret()` makes one |
| `inside: false` | only what everybody reaches is called, by `is_public`; `true` is for a service in a network of one's own |

**The same call is known by its key.** Every method but `Get` has an `Idempotency-Key`, 32 hex digits that are the same each time this step of this run is asked again, after a kill or by `@retry`, and never those of another step, run or store: the first half of the SHA-256 of `<the store's number>/<task>/<the run's key>/<step>`, so that whoever reads them learns nothing of the run. `webhook-id` is the same. A program that writes `idempotency-key` into `headers` has its own in both places.

A key is worth something only where the next try has the same one, so `spec-lang test` refuses a task with `@retry` or `@idempotent` where it cannot tell that (`E-OPEN`):

| The program | Then |
|---|---|
| makes a key in the try, of `random.token()`, `now()`, `run.attempt`, an answer, or a state that any rule writes | each try may be another call to whoever is asked. Make it of the arguments: `"shop-charge-{order}"` |
| gives none, and a step before the call, or which pass of a loop it is, hangs on such a thing | the step may have another number, and so another key, or that of another call. Give it a key of its own, or let a rule with the key of the task decide and return it |
| gives none, and asks with something that is chosen, `due.first` or `random.token()`, or that a step of the task moves on, `parts[order] + 1` | the number of the step is the same, and what is asked for another. Whoever is asked answers for the first. Let a rule with the key of the task choose it and return it, for that reply is kept, or give the call a key that names it |
| asks once more where the first call had no good answer, `call else call` | two calls, two keys. Give both the same one, or leave the asking again to `@retry` |

A key of your own is your promise: the same for the same thing in each try, and another for any other thing. So it names your app, the call and all that makes the run this one, the month too where a member is charged each month, and in a loop the item and never its place. **Where money moves, give one**: the number of the step is another where an update of the app has put one more step before the call, and whoever starts the task again then, for all its tries had failed, asks anew. The key is `Idempotency-Key`, in any letters. Whoever knows its calls by another header, `PayPal-Request-Id`, gets that of the app beside it, and `@assume` on the task says why that is right. A `Get` has no key and needs none. What is asked with may change under a steady key, a body with `now()` in it: then whoever is asked decides, and some refuse it.

**A reply** is a status and a body, whatever the status: a 503 is one, and so is a 302, for no redirect is ever followed. Nothing else of it is told. **Every other end is `Unreachable`**, never a hang and never half a reply; it may have been done all the same. Why is said on standard error in one of these words:

| Word | When |
|---|---|
| `request` | it is none that may leave, and nothing did: a scheme that is neither of the two, a `Get` with a body, a header of the list below, a name in both `headers` and `keys`, a `bearer` or `keys` over `http://` without `inside`. The same in a test. And a `bearer` or a key that is no token for a header, which only the runtime can see |
| `inside` | without `inside: true` the host is none that everybody reaches, as it is written or at any address that it has. As it is written, the same in a test |
| `address` | the name has no address |
| `connect` | nobody takes the connection, or it was not there, TLS and all, within 10 s |
| `certificate` | it is not valid now, not for this host, or not by a root that this machine trusts |
| `time` | the whole call took more than 60 s |
| `size` | the head has more than 16 KiB or 100 headers, the body more than 1 MiB, or what stands behind the sizes of its chunks and behind the last one more than 16 KiB in all |
| `broken` | it ended before its end, or it is no HTTP/1.1 by the letter: behind the size of a chunk stands nothing, or a `;` and a word. Over TLS also a reply that does not say how long it is, by `Content-Length` or in chunks: whoever cuts the connection would end it as well |
| `text` | the body is no UTF-8, or compressed though nobody asked for that |
| `proxy` | the proxy is not there, or refuses |

```text
{"at":"2026-12-24T21:58:45.012Z","calls":"https://shop.example","task":"shop.tell","key":"9f0c1c52be6a4d0f8e7d3b1a2c4e5f60","why":"certificate","ms":31.0}
```

- **Headers.** A name has letters, digits and ``!#$%&'*+-.^_`|~``, a value printable ASCII, and spaces and tabs inside it. In `headers` and `keys` stand none of the runtime's (`host`, `connection`, `content-length`, `transfer-encoding`, `accept-encoding`, `expect`, `te`, `trailer`, `upgrade`, `proxy-authorization`, `webhook-id`, `webhook-timestamp`, `webhook-signature`), and in `headers` neither `authorization` nor `cookie`: those are secrets, and `bearer` and `keys` have the label.
- **No secret is written down.** The line above has the scheme, the host and the port, no path and no query, for some addresses are secrets; the task, and the key that the other machine was given, not the run's own, which can be anything; no header, no body, no answer. What a library of the language raises is said by its type or its place, never with its message, which can have any of these. An app with a server or a task has no [`<BIN>_LOG`](../cli/README.md#a-log-of-its-calls), so `retrace` reads nothing of a call. The store has the whole call while it is out, with `bearer`, `keys` and `sign`, as it has the states that they came from: [its file](../cli/real/README.md#the-store) is readable by its owner alone.
- **Certificates** are verified, with the name of the host among the names that they are for, by TLS 1.2 or later. No parameter, variable or file turns that off. The roots are those of the system; the variable `SSL_CERT_FILE` names a file with others in their place.
- **Who owns a name cannot lead it inside.** It is looked up once, `is_public` is asked of the addresses it has, and the connection goes to one that was asked, not to the name a second time.
- **A proxy** is taken from the environment alone: `https_proxy` or `HTTPS_PROXY` for `https://`, `http_proxy` for `http://`, and `no_proxy` or `NO_PROXY`, hosts with commas between them, each with all below it, or `*`. An `https://` call goes through it as a tunnel, so it sees neither a path nor a header. It looks the name up, so `is_public` is asked of the spelling alone, and where the name leads is the proxy's to say.
- **Only an app that reaches `http.call` carries a client.** TypeScript and Ruby have all they need. Rust takes `rustls`, `aws-lc-rs` and `rustls-native-certs` with what these need, at the versions of its `Cargo.lock` and no others, for a lock that is not right ends the build, and builds them with a C compiler and nothing else beside Cargo. C++ links the libcurl of the system, 7.85 or newer, which makes the connection; without it the build ends, and names the package to install. What is said on the connection is read by the same rules everywhere, by code of this library.

[`src/bin/strangers`](../../scripts/strangers/README.md) plays such an app in every language against machines that answer as they like.

[`mistakes/table.json`](mistakes/table.json) has a mistake for each law and each property, a test with parameters, of [the suite](tests/), and one for the key that a call has in every try, which a test without parameters asks for. The gate plants them one at a time: each has to turn red.

## Limits

- Nothing says of a reply that it has a `@secret` or a `@pii` in it, neither `spec-lang test` nor the document.
- Strangers attack what listens, and three things are left to a proxy in front of it. It speaks no TLS: a key goes over the wire as it is. It counts nobody's requests, so whoever wants can ask, and guess keys, as fast as it answers. It does not know who is behind a proxy: `X-Forwarded-For` is a header like any other, and no line of the log has an address.
- A body is held as it came until its call is made, and read then, one at a time, so 1,024 requests of 1 MiB take more than 1 GiB, and as much again where each answer is as long; a proxy that takes less can keep them away. Measured on 2026-12-25 on Linux, x86-64, on a busy machine, one run of each: 1,000 connections send a body of 1 MiB but for its last byte, with its length, in one chunk or in 1,024, and the process has at most 1,061 MiB in Rust, 1,283 in C++, 1,423 in TypeScript and 1,388 in Ruby. In Ruby not every body had come within its 10 s, so all of them may take more there.
- A reader that takes an answer slowly and a thousand bodies that are held are played once a week (`src/bin/strangers --long`), not for each change, for they take minutes: 12 MB at 400 kB a second have to come whole, and 1,000 bodies of 1 MiB to take less than 1,700 MiB. Tried by hand on 2026-12-25 on Linux: 12 MB, taken at 400 kB a second, came whole in 31 s from the server of each language, and 5.4 MB came whole at 20 kB a second. At 10 kB a second that was cut in TypeScript and Ruby, and at 5 kB in all four, for the system says only now and then that there is room.
- TypeScript is served by Bun, which reads HTTP before this library does, and some of it otherwise than the three others. It takes more than 100 headers when they have one name, extensions and trailers of a chunk, and a byte in a path that is no UTF-8, for which the program is given U+FFFD. It refuses an empty line before a request. What Bun refuses itself has a status and no more, no `Cache-Control` either. It holds an answer for whoever takes nothing of it: a proxy ends that.
- A secret is in the memory of the process while it is used, and a dump of that memory has it: whoever runs an app where dumps are kept turns them off, `ulimit -c 0`.
- Every file that an app makes, the store, its locks and the log of its calls, is its owner's alone, whatever the umask is. A lock or a log that was there before keeps its mode.
- A certificate with no names in it whose common name is the host is taken by TypeScript and C++, and not by Rust and Ruby. Whether one of an authority may stand for a host, and which keys and signatures are strong enough, is for the TLS of each to say. Where `SSL_CERT_FILE` is not set, Rust reads the folder that `SSL_CERT_DIR` names, and the others do not.
- Where nothing waits, a line that a request says is lost when the server is killed between the write and the line.
- HTTP/1.1 without compression, files, streams and websockets. An answer is whole and in memory.
- `@page(20)` of a `query` changes nothing here: the answer has all of it.
- No rule sets a header, so none sets a cookie: whoever signs somebody in does it before this server.
- A program that has `use http;` has it in each of its apps: one that names nothing with a path has the commands `serve` and `openapi` all the same, and answers 404.
- It answers whatever `Host` a request names, so a page can give its own name the address `127.0.0.1` and read what a `get` without a `by` tells everybody.
- A key is looked for as any key of a `Map`, in a time that depends on it. Keys of `random.token()` have 128 bits; a word that somebody chose is no key.
- The trigger is the runtime's: `spec-lang test` calls the rule, as it calls any other, and sends no request.
- No header of a reply is told, so neither where a redirect leads nor `Retry-After`. No files, streams or cookies, and no certificate of one's own. No parameter makes a limit longer.
- A body that is no UTF-8 is `Unreachable` though the request was done, and so is a reply over TLS that does not say how long it is: a server that ends such a body by ending the connection cannot be asked. Bun does not tell that end from a cut, and an app says the same in every language.
- Whether a certificate was revoked is not asked.
- Nobody here takes a signed request: a program that is sent one gets no `verifies` for it, and none of its headers.
- In a test every other machine says the same.
- No program can look into a token, so in a test one with a line in it, or an empty one, is taken; an app says `request`.
- A call is two steps, the request and its answer, so a law whose tasks call out is asked of the loss of either.
- `is_public` looks at the host as it is written and asks no DNS, so in a rule it says nothing of where a public name leads; an app asks again of the address that it connects to. Behind a proxy the name is the proxy's to look up. A name that only a network of one's own knows, `db.prod`, and machines of one's own that have public addresses, count as public.
- It refuses what some could reach: `a.example.` with its dot, a name with `_` or with letters outside of ASCII (their `xn--` form is taken), an IPv6 address without its brackets or with an IPv4 one at its end, and what IANA gives out of IPv6 after 2026-12-24, until it stands in [`contract.slg`](contract.slg).
- In a test `verifies` compares the secret itself, and no signature is made.
