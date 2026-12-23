# `embedded`

The words of a program on a chip without an operating system. `use embedded;` gives one trigger:

| Word | Stands | Means |
|---|---|---|
| `irq(line: Int)` | in `@on` of a rule | the rule runs when that interrupt fires: `@on(irq(5))` |

A test calls the rule itself, so nothing here needs a pretend. Time is the core's: `now()`, and `every(10ms)` for a timer.

## Limits

- No runtime: a program with this library is checked and tested, its tests print in every language, and a build of an app that names it is refused.
- The number is any whole number. Which ones a chip has, and what each is wired to, no word here says.
- Nothing says which interrupt may come in the middle of another, so a law over traces sees one rule after the other.
