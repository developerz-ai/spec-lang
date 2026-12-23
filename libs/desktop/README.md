# `desktop`

The words of a program in a window of its platform. `use desktop;` gives one trigger:

| Word | Stands | Means |
|---|---|---|
| `key(chord: Text)` | in `@on` of a rule | the rule runs when the chord is typed: `@on(key("ctrl+z"))` |

A test calls the rule itself, so nothing here needs a pretend.

## Limits

- No runtime: `real/` is empty, so a program with this library is checked and tested, and a build of it is refused.
- The chord is any text. Which names it may hold (`ctrl`, `cmd`, `f5`) and how each platform maps them is not decided, so a misspelt one is found by nobody.
- No widgets, menus, dialogs or accessibility tree.
