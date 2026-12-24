# slow

Somebody outside who takes their time: what the apps of the [corpus](../../corpus/README.md) ask when they wait for a reply. No program outside it finds this library.

| Word | Is |
|---|---|
| `slow.say(word, ms)` | the word with a `!`, after `ms` milliseconds |
| `slow.count(words, ms)` | `Counted(words, letters)`, after as many |

Both only from a task. Below zero, the call is lost after `-ms` milliseconds: `Unreachable`.

`real/` has it for every language, as `libs/cli/real/README.md` says that a library makes a call. Where the variable `SLOW_LOG` names a file, each call appends `ask <operation> <key> <ms> <words>` to it when it begins and `end <operation> <key>` when it is over, so a test sees which were made, how often and which at once.

## Limits

- It is asked through no network: what a lost connection, a half-sent reply or a name that is not found do to an app is not tried by it.
