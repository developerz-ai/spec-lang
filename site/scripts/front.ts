// The front page: a program to break, the rule printed in four languages, how to get it, where to go on.

import type { Program } from "../../play/src/page/board.ts";
import type { Entry } from "../src/index.ts";
import { link, REPOSITORY } from "./address.ts";
import { read } from "./book.ts";
import { coloured } from "./colour.ts";
import { textOf, toHtml } from "./html.ts";
import type { Judge } from "./judge.ts";
import { board } from "./live.ts";
import { type Cut, LEDGER, type Printed, printed, written } from "./printed.ts";
import { type Snapshot, snapshot } from "./snapshot.ts";

export const TITLE = "spec-lang: errors before anything is built";
export const SENTENCE =
  "A programming language for AI authors: write rules, tests and laws, see what breaks them before anything is built, and let the compiler print the software.";

/** The line the reader is asked to take out, and what the playground calls that edit. */
const GUARD = "@guard(from != to else SameAccount)\n";
const GONE = "the guard `from != to else SameAccount` is gone";

/** The ledger, whose guard the reader takes out. The page says what must then happen, so the build tries it. */
async function ledger(judge: Judge): Promise<{ program: Program; whole: Snapshot; without: Snapshot; line: number }> {
  const text = await read(LEDGER);
  const line = text.slice(0, text.indexOf(GUARD)).split("\n").length;
  const file = (text: string) => ({ path: "ledger.slg", text });
  const program: Program = { files: [file(text)], breakFirst: GONE, invite: { text: GUARD, does: `Take out line ${line}` } };
  const whole = await snapshot(judge, program);
  const without = await snapshot(judge, { files: [file(text.replace(GUARD, ""))] });
  if (whole.verdict.is !== "runs") throw new Error(`${LEDGER} is not green`);
  const { units } = without.judged.opened;
  const { is, broken } = { broken: [], ...without.verdict };
  if (is !== "red" || broken.join() !== units.find((u) => u.kind === "law")?.name)
    throw new Error(`${LEDGER} without its guard should break its law alone`);
  return { program, whole, without, line };
}

/** How to get it. `release` is the newest one that is published; while there is none, the way is from the source. */
export function install(version: string, release: string): string {
  const assets = `${REPOSITORY}/releases/latest/download`;
  const get = release ? `curl -fsSL ${assets}/install.sh | sh` : `cargo install --locked --git ${REPOSITORY} spec-lang-cli`;
  const lines = [get, "spec-lang init coffee --app cli && cd coffee", "spec-lang test", "spec-lang build"];
  const how = release
    ? `This gets version ${toHtml(release)} for Linux and macOS; in PowerShell it is <code>irm ${assets}/install.ps1 | iex</code>. On Windows the tool itself runs; the apps it prints run on Linux and macOS.`
    : `There is no release yet: this builds version ${toHtml(version)} from the source, and needs Rust.`;
  return `<pre tabindex="0"><code>${coloured(lines.join("\n"), "bash").join("\n")}</code></pre>
<p>One binary; it needs no database, container or compiler to test a program. <code>init</code> writes a small one with a law, and says which line to take out. ${how}</p>`;
}

const source = ({ file, line }: Omit<Cut, "code">): string =>
  `<a href="${REPOSITORY}/blob/main/${file}#L${line}">${file.slice(file.lastIndexOf("/") + 1)}</a>, line ${line}`;

function backends(all: Printed[]): string {
  const tab = ({ name, language }: Printed) =>
    `<input type="radio" name="backend" id="in-${language}"${language === "ts" ? " checked" : ""}><label for="in-${language}">${name}</label>`;
  const panel = ({ language, name, file, line, code }: Printed) =>
    `<figure class="source printed" id="is-${language}" aria-label="${name}"><pre tabindex="0"><code>${coloured(code, language).join("\n")}</code></pre>
<figcaption>Printed: ${source({ file, line })}</figcaption></figure>`;
  return `${all.map(tab).join("\n")}\n${all.map(panel).join("\n")}`;
}

export async function front(judge: Judge, version: string, release: string): Promise<string> {
  const { program, whole, without, line } = await ledger(judge);
  const rule = await written();
  const four = await printed(rule.line);
  const to = (address: string) => link("", address);
  return `<main id="content" class="front">
<section class="claim">
<h1>See the mistake while you type it.</h1>
<p>${SENTENCE}</p>
</section>
<section class="try" aria-label="Try it">
<p class="ask">This ledger runs in your browser, with its tests and one law: a transfer neither makes money nor loses it. <strong id="next">Take out line ${line} and watch.</strong></p>
<div class="second">
<ol id="marks"></ol>
<p class="ends"><span>your edit</span><span>one second later</span></p>
</div>
<p id="measured" role="status">Where on this second does the answer land? It is timed here, on your machine.</p>
${board(program, whole)}
<noscript>
<p class="ask">With scripts, this is live. This is what line ${line} was for; without it:</p>
<div class="live alone"><section id="stage" aria-label="What the checks found without line ${line}">${without.stage}</section></div>
</noscript>
</section>
<section class="words">
<h2>How to read it</h2>
<dl>
<div><dt><code class="t-word">rule</code></dt><dd>Changes what the program remembers: all of it, or nothing.</dd></div>
<div><dt><code class="t-note">@guard</code></dt><dd>Is asked before the rule. Where it is false, the rule does not run, and says why.</dd></div>
<div><dt><code class="t-word">test</code></dt><dd>One run that somebody thought of.</dd></div>
<div><dt><code class="t-word">law</code></dt><dd>What holds in every run, also in those nobody thought of. Random calls look for one where it does not, and cut it down to the shortest.</dd></div>
</dl>
</section>
<section class="prints">
<h2>What holds is printed as software</h2>
<p>The rule that moves the money, and what <code>spec-lang build</code> makes of it. The four answer this program’s tests and its law as the interpreter does: <a href="${to("src/corpus/")}">the judge</a> of the repository asks them.</p>
<div class="pair">
<figure class="source"><pre tabindex="0"><code>${coloured(rule.code, "slg").join("\n")}</code></pre>
<figcaption>Written: ${source(rule)}</figcaption></figure>
<div class="backends" role="group" aria-label="Printed as">
${backends(four)}
</div>
</div>
</section>
<section class="get">
<h2 id="install">Install it</h2>
${install(version, release)}
</section>
<section class="on">
<h2>Go on</h2>
<ul>
<li><a href="${to("learn/")}">Learn it in ten programs</a> From a function to a law that finds what nobody asked. Each runs on its page.</li>
<li><a href="${to("play/")}">The playground</a> Your own program, sent as a link.</li>
<li><a href="${to("docs/idea/01-language-card")}">The language card</a> The whole language on one page.</li>
<li><a href="${to("docs/idea/")}#what-runs">What runs, and what does not</a> The status, form by form, each shown by a program.</li>
<li><a href="${to("docs/decisions/")}">Decisions</a> The doors that closed, and what was turned away.</li>
<li><a href="${to("llms.txt")}">For agents</a> <code>llms.txt</code>; every page here is also Markdown at its own address with <code>.md</code> behind it; <code>spec-lang mcp</code> serves the tools.</li>
</ul>
</section>
</main>`;
}

/** What the search finds of the front page. */
export const found = (version: string, release: string): Entry => [
  "",
  "spec-lang",
  [
    ["", "spec-lang", SENTENCE],
    ["install", "Install it", textOf(install(version, release)).replace(/\s+/g, " ")],
  ],
];

/** The front page as Markdown, for `README.md` beside it: the repository's own. */
export const asMarkdown = (): Promise<string> => read("README.md");
