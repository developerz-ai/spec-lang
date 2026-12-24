# p05-elevator

The program of [05](../../../docs/pocs/05-elevator/program.md), and a table for `step`, on every side: `spec-lang test src/corpus/p05-elevator --deny warnings`, 14 checks (8 `@cases` rows, 3 laws, 2 scenarios, 1 property), all pass.

## Beside the design

- `@cases` on `step`: eight rows, among them a turn at each end of the shaft.
- A law added, `only_an_open_door_answers`: a call leaves the set only at the floor where the car stands open.
- A property added, `two_calls_are_answered_in_forty_ticks`: the bound of `every_call_is_answered`, from the start and for every two floors.

## Limits

- The design asks whether the checker sees that `l.at + 1` stays a `Floor`. The claim is watched while it runs, and a `step` that never turns stops with `E-CLAIM`. Nothing here is proven.
- `spec-lang test --mutate`, seed 0: of 28 changes 25 are noticed. Of the three in `ahead` that are not, two change nothing (a call at the floor where the car stands is answered before `ahead` is asked), and `all` for `any` answers every call in time by another way.
