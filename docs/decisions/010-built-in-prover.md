# 010 A built-in prover, checked by a small kernel

**Status:** accepted, 2026-12-21. Built: the kernel, `src/crates/proof`, with certificates written by hand for 19 obligations, most of them laws of the todo app and the corpus. Not built: the search that finds certificates, the translation of a program into the kernel's terms, and `spec-lang prove`. Nothing prints `proven`.

**Decision.** `proven` means one thing: the kernel accepted a certificate. The work is split by who must be trusted:

| Part | Is | Trusted |
|---|---|---|
| **kernel** | terms, a certificate format, and a checker that replays each step; Rust with the standard library only, no `unsafe`, no search | yes, assumed: small and reviewed |
| **encoder** | the program's rules and laws as the kernel's terms | yes, to be sampled: compared with steps of the engine |
| **search** | finds a certificate, or a counterexample, or gives up after a number of steps | no |

A certificate is a list of steps: a fact added by one of 13 rules, a case split, or the reason a branch is contradictory. The rules cover equality, records and sums, linear integers with `mod` by a constant, maps, sets as maps to one value, membership in lists, sums and counts over all of them, and quantifiers one instance at a time. The checker recomputes every fact, so a wrong step is refused whoever wrote it. It has a version, `kernel@1`, that a `proven` row names, and a test that fails when the source changes and the version does not.

**Why.** A solver's "yes" is worth what the solver is worth, and general solvers are large, and some of their answers change when nothing that matters did ([18](../idea/18-prior-art.md)). A certificate moves the trust from the program that searches, which is clever and changes often, to the one that checks, which is simple and changes rarely. The kernel can be tested in a way a solver cannot: each rule is evaluated in a reference model over every value of small domains, and random proofs are compared with it. It also keeps the promises already made: one binary with nothing else to install ([006](006-interpreter-first-in-rust.md)), budgets counted in steps, and the same answer on every machine ([04](../idea/04-evidence.md)).

**Rejected.** *Z3 or cvc5 in the binary*: C++ through a foreign interface in a workspace that forbids `unsafe`, or a second program to ship per system; and a verdict that is taken on trust. *Their proof output, checked here*: the checker would have to know every rule they use, and it would be the largest part. *A proof assistant's kernel* (Lean, Coq): small and well understood, but the sums, maps and arithmetic of a law would each need a library of proofs in its language, and its toolchain would be needed to build ours. *A search that is trusted without a certificate*: every improvement to it could make a false law `proven`.

**Cost accepted.** What the rules do not cover is not proven: products of two variables, bits, the contents of text, the order and the places of a list, recursion, and laws over several steps of a trace. Those claims stay `bounded` or `sampled`, and say so. The search is ours to write and to tune. A certificate does not cover the encoder: if the terms say something other than the program, the kernel proves the wrong thing.

**Revisit when** laws people write often need a theory the kernel lacks. The first answer is then a rule, with its test in the model. Another solver may also be used to search, as long as its result is a certificate for this kernel; it is never asked to be believed.

**Not claimed.** How many laws will be proven without help, or how long that takes: the search is not built. That the kernel is free of mistakes: its rules are tested over small domains, which is evidence and not a proof.
