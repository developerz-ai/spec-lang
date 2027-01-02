# What a trace without an end may take

A law may ask of every world of its trace, so each step keeps the world after it, and what a single call causes in a trace holds at most 256 MB ([Logic and tests](../../docs/idea/06-logic-and-tests.md)). The leg `room` of the gate runs into that number itself, once for each program in [`programs/`](programs/), in the engine, and for one in the evaluator too, with every thread there is. It is red when the law is not refused for that limit, and when the run needs 4 GB: it is ended there, and the machine goes on. `spec-lang prove` is asked about the law of one of them: it draws no trace in which something happens that nobody calls, so it has to answer that the law is `unknown`, no other level will do, and not to run into the limit.

| Program | What fills the trace |
|---|---|
| [`each_other.slg`](programs/each_other.slg) | the steps themselves: two listeners start each other, and nothing grows |
| [`map.slg`](programs/map.slg) | a map: whoever writes an entry has the whole of it anew |
| [`runs.slg`](programs/runs.slg) | what the world remembers of runs with a key, and a list: two tasks start each other under ever new keys |

Two programs are there that end, and have to be green on every trace that is asked for within the same 4 GB:

- [`dashboard.slg`](programs/dashboard.slg), whose law asks with `t.within(1h, ..)` for what comes after a trace: 3,600 rings of a timer, none of which does much.
- [`record.slg`](programs/record.slg), a chain that writes a record 1,500 times, each time with a list made anew and equal to the one before. Two worlds hold what is equal in them once. While each world had a list of its own, one trace took 740 MB and sixteen 5.7 GB (2027-01-02, one run each).

Every other test hands in a limit of its own, a few megabytes, and takes a few hundred at most ([`kept.rs`](../../src/crates/lir/tests/kept.rs), [`limits.rs`](../../src/crates/testing/tests/limits.rs)). Whoever writes one that runs into the real number writes a program here instead.

```bash
bin/check room
```

## Limits

- The evaluator (`spec-lang lir --eval`), which `spec-lang test` does not use, may take more than 4 GB: it copies a list whole at each write, so `runs.slg` took it 528 MB on one thread (2026-12-25, released binary, one run) where the interpreter took 345.
- What a step holds is a price for each thing in it, not what the memory manager says: the real memory is more or less than the number.
- The memory of a run is looked at twice a second: one that grows fast is past 4 GB by what it took in half a second, and what is given back in between is not seen.
- What comes after a trace may hold 512 MB, and no program here comes to that: one with 3,000 machines in place of the 500 of `dashboard.slg` took 4.4 to 4.6 GB on eight threads, more than the leg lets a run have (2026-12-25, the build of the tests, one run each with two allocators).
- 4 GB hold for the threads of one machine. One with four times as many has four times as many traces at once.
