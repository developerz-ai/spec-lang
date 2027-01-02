# 022 An error says its sentence, and nothing secret

**Status:** accepted, 2026-12-25. The checker holds both rules; [`cli`](../../libs/cli/README.md) and [`http`](../../libs/http/README.md) say the sentence in all four languages.

**Decision.** Whoever a printed app refuses reads the name of the error, always, and the sentence that the program has for it, unless the sentence itself stops (below). On the command line it stands behind the name, in the answer of a server it is `why`, a member that may be missing, and `run` and `story` have the same words:

```slg
use errors;

error NotPaid(no: Int) = "ticket {no} is not paid";
```

```text
error: NotPaid: ticket 2 is not paid
{"error":"NotPaid","data":{"no":2},"why":"ticket 2 is not paid"}
```

| Rule | Because |
|---|---|
| The sentence is made of the data of its error and of constants: no state, no clock, no answer of a handler (`E-EFFECT-KIND`) | a refusal takes its writes back. A sentence that reads the world would say one thing before that and another after, and a third to whoever finds the error a day later |
| Nothing with a label goes into it, `@pii` neither (`E-LABEL-FLOW`) | the standard error of a program ends in logs, where nobody asked who may read it |
| The data of an error holds no `@secret`: not on a field, not by the field's type, not in what that holds, not by the default of a field (`E-LABEL-FLOW`, where the error is declared) | the data goes to whoever is refused, and that is whoever tried |
| A sentence that stops, by a division or an entry that is not there, is left out: no words behind the name, no `why` | the call was refused for a reason of its own, and that is what is answered. A fault in the words of it is no fault of the server |

`@pii` stays allowed in the data: who is refused may be the person, and only the program knows.

**A reply is not refused.** It goes out whole, `@secret` fields included, and stays so in 1.0. An error never needs the secret: it says what was wrong. A reply sometimes does, for a new key is shown once, to the one who asked for it, and no form lets a rule say that it means to. One made up now would be a door that cannot be closed. A 1.x is meant to warn of a reply with a `@secret` somewhere in it, which a minor version may ([STABILITY](../STABILITY.md)); open until then is how a rule says that it means it. Until then whoever does not want that returns a type without the field.

**Why now.** Each rule about an error refuses a program. Any 1.x may take one back, and none may bring one in ([STABILITY](../STABILITY.md)).

**Rejected.** *The sentence only in tests*, as it was: a person wrote `"ticket {no} is not paid"` and those who stand at the gate read `NotPaid`. *A hole, `?pii`, where a value has a label*: four printers would carry labels at run time for a text that says less than the one without the value. *The sentence worked out where the error is raised*: it could read the state then, and every refusal that a program handles itself would pay for words that nobody reads. *`@secret` in the data as long as nobody lets it out*: who lets it out is another module, or the next version.

**Cost accepted.** A caught error in a text, `"{e}"`, may be any that the program raises, so it has the labels of all their data: a program with a `@pii` field in one error matches the others by name before it prints them. A program that wants a value of its state in the sentence gives it to the error as data. One that raises an error with a secret inside, to compare it in a test, compares something else.

**Revisit when** a surface can say who reads it, so that a labelled value could be shown to its owner.

**Not claimed.** That a sentence tells nothing private: a value without a label goes in as it is, and only the program knows which should have one.
