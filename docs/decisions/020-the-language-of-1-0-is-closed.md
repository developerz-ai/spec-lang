# 020 The language of 1.0 is closed

**Status:** accepted, 2026-12-23.

**Decision.** Every form of the grammar runs, or is a mistake with a code of its own that says what to write. "Refused for now" is no answer a program can get for its text: `E-UNSUPPORTED` is what one target, or one kind of check, does not do of a program that is well.

What was promised and does not run has gone one of two ways.

| Way | Means | Code |
|---|---|---|
| Reserved | a later 1.x may add it, so no program may give its name to something else | `E-RESERVED` |
| Out | the language has it no longer. A minor version adds a form where there was a mistake, and never changes one that runs | the code of the mistake it now is |

**Reserved.** Each is a promise that needs an engine of its own, and none has one.

| Form | Now |
|---|---|
| `@place(client)`, `Replicated[T, causal]` | a `foreign` library for the far side; a `task` where a reply crosses a network |
| a declaration without a body, `fn next(n: Int) -> Int;` | `= ?next;`, a hole: it runs until it is reached |
| `@pre` and `@post` on a `task` | `@guard`; a promise about its result stands on the `fn` that works it out |
| `@retry` on a `rule` | a `task`, which has a key and a journal |
| `@assume` on anything but a `task` | `@why`, and a test or a law beside it |

**Out.**

| Form | Write | Reason |
|---|---|---|
| `grid[1, 2]`, `xs[a:b]` | `grid[(1, 2)]`, `xs.drop(a).take(b - a)` | the key is one value, a tuple; two spellings of one read |
| `(x: 1, y: 2)` | a declared record | a type nobody named has no place for a claim, and two of them are equal by accident |
| `type Size = "small" \| "large"`, `type Any = Small \| Big` | `Small \| Large`; a sum whose variants hold the types | `\|` between names declares variants. A union would share the syntax and mean another thing |
| a range end that a call or an `if` gives | a constant, or `Int where ..` | a type is known before anything runs |
| `"a"..="m"` in a pattern | `if` | which texts lie between two is the order of code points, and nobody means that |
| `Err(Taken(n))` where `Taken` is only a name | `type Taken(n: Int);` | nothing says what type `n` has |
| `Int[m]` | `Float[m]`, `Decimal[2]` | a measure is not whole |
| `{x}` in a note's text | plain text; `\{` for the sign. In the path of a trigger, `@on(http.get("/orders/{id}"))`, it names a parameter ([021](021-a-request-is-a-call.md)) | a reason is said and not computed |
| an escape nobody knows, `\q` | the sign itself, `\\` for a backslash, `\u{71}` in a text, `\x71` in `Bytes` | a guess would keep or drop the backslash |
| `fn f[T: Ord]`, a type parameter of a `rule` | no bound; the type | every value is compared and ordered, so a bound says nothing |
| a function in a record, a `state` or a `rule`'s parameter | an argument or the result of a `fn`; a variant for each choice | what is kept is compared, shown, drawn and written down, and a function is none of these |
| a `state` or a `type` inside the braces of a `type`, a `test` or a `law` inside a generic one | beside it | a place belongs to a module; a test runs at one type |
| `Trace[..]` in a record or a `test`, a state in a named set of rules | a parameter of a `law` or a `fn`; the rules by name | a `test` goes one way, and what is so of every way is a law; [014](014-a-trace-of-a-state.md) |
| `t.eventually(..)` in a `fn`, over an index of steps, over one of two traces | in the `law` itself, of the steps, of one trace | the step it is asked from would silently be the first |
| `after:` where the record sits in an `Option`, a variant or a tuple, a flow of a record in a list, a set or a key | a map from an id to the record | which record moved is said by its key |
| `@alloc` on a `task`, `over:` on a `rule` | on what it calls | a journal takes memory; a rule that has written cannot be stopped half way |
| a `fn` with `@access` called in a `task` | the state read in the task's `@access`, or a rule | a task has no reader to ask about |
| a `handler` or type parameters in a template, copies of copies | the declaration written out | a template is text with names put in, checked at each use: what it brings is read there and not worked out |
| a `Url` with a host outside ASCII, `xn--`, or a `\`; `re"\p{L}"` | the ASCII name of the host; `%5C`; the ranges, `[a-zà-öø-ÿ]` | which names and which letters there are changes with each table of Unicode |
| a generic that calls itself at ever other types | a type that ends | its instances have no end |

**Why close it.** A form that parses and does not run costs a model a turn each time, for it was taught by the card itself. What 1.x adds is then only ever a mistake that becomes a program.

**Rejected.** *Build all of them for 1.0*: `Replicated` alone is a merge function, a log and a consensus round with laws of its own, and half of one is a wrong answer. *Keep them under `E-UNSUPPORTED`*: it says "later" of forms that nobody plans, and a reader cannot tell which. *Drop the names too*: a program that calls its own note `@place` would change its meaning with the version that adds one.

**Cost accepted.** Distribution is a design without a form until a 1.x has one ([23](../idea/23-memory-concurrency-distribution.md)). A declaration that a model leaves for a prover to derive is a hole, and is counted as one.

**Revisit when** a program needs one of the forms and what stands beside it costs more than one line.

**Not claimed.** That no program will miss one: it was weighed on the programs of these docs, the corpus and the proofs of concept.
