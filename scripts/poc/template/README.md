# sample

> **Example.** The text `bin/new-poc` starts a proof of concept with: say here in one sentence what yours proves.

The program is in `src/`; `spec-lang build` prints it as Rust, TypeScript, Ruby and C++ into `gen/`.

```bash
bin/check                      # the gate: `spec`, `apps` or both
bin/regen                      # print gen/ again after a change of src/
bin/sample rust gcd 1071 462   # one backend's program
```

## Laws

| Law or test | Planted mistake | What the toolchain answered |
|---|---|---|
| `counted_once` | `ask` adds 2 | false after 1 call: `ask(0, b: 0)`, `asked: 0 -> 2` |
| `divides_both` | `gcd` always gives 1 | nothing: 1 divides everything, so only the cases catch it. A law is missing here |

## Limits

- An example: replace the program, the vectors and this text.
