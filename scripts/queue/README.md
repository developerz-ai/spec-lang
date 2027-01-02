# The queue

`bin/take` gives an agent a worktree, `bin/land` hands it in, its changed programs laid out first by the newest `spec-lang` that is built. What waits is merged one on another, up to eight at a time, checked as merged, and lands as a commit each on the branch `queue`. Whoever waits first with nobody leading leads the run; one that is killed leaves nothing that holds the others up. `bin/land --help` has the commands.

## Where a landing is checked

`git config queue.where github` in the repository sends it to GitHub's machines, for all its worktrees; unset, or `here`, it is checked on this machine.

1. Here: each member is merged and gets its first look, the legs that take seconds. A member that brings something private or secret is told, and nothing of it is published.
2. Here: the tools mend what needs nothing built, such as layouts.
3. There: the merged files go to `try/queue` as one commit on what is published already, and the legs that a landing asks run on it. Those that are green here or there for exactly what they read are not run again.
4. What is red there and a built toolchain can mend, printed code for one, is mended here now, and the run is asked anew. What lands is always the tree of the last run.
5. Red all the same: in the legs that the branch was asked at this commit it is known what was red before, so what else is red there is new, and nobody waits for more. A single member is told at once; of several, each is left out once, all at the same time on `try/queue-1` and so on. Whoever makes the difference is told the leg and its log; the others are checked again and land. Only when all that is red is in legs that the branch was not asked at this commit is it asked those by itself first, once; that ends when all members are taken back.

Each branch is deleted when its run ends. A run gives way to pull requests that wait for a machine, of this repository and of others, for five minutes; then it stands in GitHub's own line, which serves who came first. `bin/try` gives way to them and to landings for a quarter of an hour. `bin/land --status` says since when a run waits for machines, and for whom.

While a run gives way, what is due is checked here instead when it is little: only legs that build nothing, the tests of the scripts for one, and less than five minutes of them. A landing with more to ask is not split: its other legs need the machines all the same, and it would land no sooner.

When GitHub gives no answer, it is left alone for 15 minutes, or, when no questions are left for this hour, until the time it names; `bin/land --status` says so with the reason. A run that is out there goes on, and is asked about later; only one that GitHub, asked four times, does not know is begun anew here. Else the queue waits for that time when this machine would take longer for what is due, and whoever has handed in by then is in the same run. Else it begins here, and what is not green yet when GitHub answers again goes there, if that is more than ten minutes of work. A landing with which nobody can say what GitHub would be asked, for it brings a table of legs that cannot be read, is checked here too, and GitHub is not left alone for that.

No answer is: no way there or no login, no questions left for this hour, a run of which no job begins or ends in 30 minutes, and a job that is red without a word of what.

GitHub counts the questions of an hour for a login, whoever asks. So the queue and every `bin/try` of this machine share what it said, in `github/` of the repository's `.git`: who waits for a turn takes an answer that another has had within the last half minute, and only who waits for a run of its own asks about that anew. A question says which answer is known, and is not counted when there is no other. `asked-<day>.log` there has a line for each question.

## What a landing takes

Real landings, from the moment one led the run to the commit on the branch, by the clock of the queue; the time on GitHub from its own pages.

| When | Where | Members | Took | Of that |
|---|---|---|---|---|
| 2026-12-24, 23:18 | here | 1 | 33 min | a machine of eight cores that ten agents share |
| 2026-12-24, 23:52 | here | 2 | 52 min | the same |
| 2026-12-25, 00:44 | here | 1 | 48 min | the same |
| 2026-12-25, 01:33 | GitHub | 1 | 8 min 47 s | 7 min 16 s there, for all 35 legs that take longer than seconds |
| 2026-12-25, 01:44 | GitHub | 1 | 9 min 31 s | 5 min 18 s there; 3 min 29 s went into building the toolchain here, which has been left to step 4 since |
| 2026-12-25, 01:54 | GitHub | 2 | 8 min 46 s | 6 min 15 s there; the toolchain was built here once more, for its leader still had the old queue |
| 2026-12-25, 02:02 | GitHub | 1 | 2 min 31 s | 1 min 21 s there, for two legs: it changed scripts alone |

A red run was rehearsed once on GitHub, on a branch of its own on 2026-12-25: three members, one with a mistake planted in a test of the scripts. It took 8 min 10 s and six runs there, one leg each; the two good ones landed, and the third was told the test.

## Limits

- Few landings are in the table, and each asked other legs: it says how long these took, not how long the next one will.
- Published is published: the scan knows home folders, addresses, keys and files that hold secrets by their names, and nothing else.
- Two that are red only together: the first of them in the order of suspicion is told, though either could mend it.
- A leg that no landing asks, such as the printed apps, is asked by the pull request alone.
- The worktrees hold several versions of these scripts at once, and what one writes into `tmp/queue`, `.git/github` or the folder of `bin/slot` the others read. A test has the forms that older ones write; that an older one reads what a newer one writes nobody tests.
- A leader ended by force leaves its branch on GitHub until the next one leads.
