# sample

> **Example.** The text `bin/new-poc` starts a proof of concept with: say here in one sentence what yours proves.

The program is in `src/`; `spec-lang build` prints it as Rust, TypeScript, Ruby and C++ into `gen/`.

```bash
bin/check                      # the gate: `spec`, `planted`, `apps` or all of it
bin/regen                      # print gen/ again after a change of src/
bin/sample rust gcd 1071 462   # one backend's program
```

## Laws

[`mistakes/table.json`](mistakes/table.json) has a mistake for each. `bin/check planted` makes one at a time in a copy of the program and prints what the checks answer; every one named here has to be red.

| Planted mistake | Seen by |
|---|---|
| a question counts twice | `counted_once`, `one_question` |
| what does not divide both is an answer | `divides_both`, the cases of `gcd` |
| 1 is always the answer | the cases of `gcd` alone: 1 divides everything. A law is missing here |

## Limits

- An example: replace the program, the vectors and this text.
