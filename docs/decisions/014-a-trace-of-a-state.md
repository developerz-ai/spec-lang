# 014 A trace of a state is every rule that writes it

**Status:** accepted, 2026-12-23.

**Decision.** `Trace[lines]`, where `lines` is a state, is the trace of every rule and task that can be called from outside and writes `lines`: itself, or through what it calls, starts or emits.

```slg
state lines: Map[Int, Text];

@uses(lines[no].write)
@guard(text != "" else NoText)
pub rule add(no: Int, text: Text) = { lines[no] = text; }

rule drop(no: Int) = { lines.remove(no); }

@uses(lines[no].write)
pub rule clear(no: Int) = { drop(no); }

law no_line_is_empty(t: Trace[lines]) = t.states.all(w => w.lines.values.all(it != ""));
```

This law asks of `add` and `clear`. A rule `edit` added tomorrow is asked too, without a word in the law.

| Question | Answer |
|---|---|
| from outside | the rule is `pub`, has a trigger, is named by an app, or is called by no other rule or task |
| a private rule that others call | counts through them: its arguments are theirs to give |
| a rule that only starts a task or emits an event whose listener writes | in the set. The listener is too, and the trace does not call it by itself where it emits its event |
| a part of a use of a kind | a rule like any other: in a template, `Trace[this]` is every rule of the program that writes the rows of this use |
| what a new rule does to the law | the law asks of every way to the state that the program has, before and after. A private rule that gets its first caller is asked through that caller from then on |
| no rule writes the state | `E-VACUOUS`, an error of the check: no trace has a step |
| where it may stand | where every trace may: in a parameter of a `law` or a `fn`. Anywhere else, a `test` too, it is `E-TYPE-MISMATCH`, and in a named set `type Change = add \| lines;` it is `E-NAME-KIND` |
| beside rules, `Trace[lines \| tick]` | the union, each rule once |

**Why.** A law that names its rules is true of those, and silent about the one that is written next month: the author of that rule has to know the law and add a name to it, and nothing says so. What `entity` promises of its rows cannot be written at all with names, since the kind does not know the rules of the program that uses it.

**One meaning of "from outside".** What can be called from outside is one function of the toolchain. The set of a trace, the calls that build the world a trace starts from, and the question which rules could break a law all ask it. Did they differ, a law would be judged on worlds made by a rule that it does not trace.

**Rejected.** *Every rule that writes it, private ones too*: a private rule is then called with arguments that no caller gives, and the law is refuted by a call that cannot be. *Only `pub`, triggered and named rules*: a private rule that nobody calls yet still builds the worlds that traces start from, and a program without a `pub` would have empty traces. *A word of its own, `Trace[writers(lines)]`*: a second form for what a name of a state cannot mean otherwise. *A warning when a law leaves out a writer*: it leaves the names to be kept by hand, and a kind has none to give.

**Cost accepted.** One word may trace many rules, so a sampled law sees fewer calls of each. What the report says of a law names every rule that it traced.

**Not claimed.** That the law holds of what another process does to a stored state.
