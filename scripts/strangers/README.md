# The judge of strangers

> **Status `As of 2026-12-24`.** One app that calls other machines by `http.call` and one that listens, printed in Rust, TypeScript, Ruby and C++, and strangers who answer and ask as they like. All four must hear, say and send what [`libs/http`](../../libs/http/README.md) says.

`src/bin/strangers [rust|ts|ruby|cpp]...` prints and builds the apps of [`src/corpus/app-hooks`](../../src/corpus/app-hooks/hooks.slg) and [`src/corpus/app-seats`](../../src/corpus/app-seats/seats.slg), C++ with AddressSanitizer and UndefinedBehaviorSanitizer, runs each project's own `bin/check`, plays the first at a shell and asks the server of the second. It is the leg `strangers` of `bin/check`. The corpus judge cannot ask this: it compares bytes, and why a call has no reply stands in a line with the time in it.

| File | Has |
|---|---|
| `replies.ts` | what a stranger says and what is to come of it: replies in every form that is allowed, broken ones, some without an end, and those that one reader takes for one reply and another for two. Short ones are said once more a byte at a time |
| `judge.ts` | the rest: the bytes of a request, its signature and its key; what never leaves; certificates; proxies; the limits of time, at their real length; a kill while the call is out; an app that stays while its store takes no write, and while nobody can say whether another that makes a call lives |
| `doors.ts` | what a server owes whoever knocks: values that are nearly of their type, each refused by name, and a server that is there still; a client that leaves in the middle, a call that stops, a folder that takes no file, a log that nobody reads, a kill in the middle of a write |
| `secrets.ts` | that every file which an app makes is its owner's alone, whatever it is called, for one that begins without a umask; and that no secret is written down. Every call and every request of the two above has a mark in each place where a secret can stand: the bearer, a key, the secret of a signature, the path and the query, both bodies, the head of a reply, the password of a proxy, a cookie, a header. At the end all that the app wrote is searched for them: standard error, standard output, each file in its folder and its name. Two places may have one, by name: what `list` answers, for it is asked for what came back, and the store with what a killed app left of its next one, for the program keeps the call there |
| `readers.ts` | that the four read alike: bodies, paths and heads made from a fixed seed and spoilt by a letter or a line, the same bytes to each server. Whatever two of them answer otherwise is shown with the request, the shortest first. It runs when more than one language is asked for |
| `server.ts` | the server of a printed app, and what comes back from it |
| `app.ts` | the app at a shell, and the one line that it may say of a call without a reply: anything more in it is wrong, for it could be a secret |
| `addresses.ts` | that each runtime keeps the same networks from being called as `is_public` of the library |
| `certificates.ts` | makes the authority and what it signs, by `openssl`, anew for each run |

The addresses that a name has cannot be played at a shell without a resolver of one's own: that a public name which leads to `127.0.0.1` is refused, and that a name is looked up once and never again, is asked by the tests that each runtime brings along, which that `bin/check` runs.

## Limits

- Everything happens on one machine, over its loopback. What a network does to a connection, a packet lost or one that comes twice, is not played.
- A server is asked for what is made from one seed, the same at each run. Those whom an app calls are the ones that somebody thought of.
- TypeScript is left out where heads are compared, for Bun reads them itself: [`libs/http`](../../libs/http/README.md#limits) says how it differs. That four readers agree does not say that they are right.
- TLS itself is that of rustls, Bun, OpenSSL and libcurl: which certificates they refuse is asked for seven kinds of them, not what else they do.
