// The parts of the build that only compute.

import { describe, expect, test } from "bun:test";
import { treeFiles } from "../../scripts/lib/files.ts";
import { addressOf, fileOf, link, sourceOf } from "../scripts/address.ts";
import { groups, read } from "../scripts/book.ts";
import { codesOf, linked } from "../scripts/errors.ts";
import { install } from "../scripts/front.ts";
import { textOf } from "../scripts/html.ts";
import { lesson, lessons } from "../scripts/lessons.ts";
import { type Around, type Known, keyOf, render, target } from "../scripts/markdown.ts";
import { printed, written } from "../scripts/printed.ts";

const none: Around = { pages: new Set(), programs: new Map() };

describe("an address", () => {
  test("is the path of the source without its ending", () => {
    const of = ["docs/idea/01-language-card.md", "libs/web/README.md", "docs/learn/README.md", "docs/learn/cards.slg", "README.md"];
    expect(of.map(addressOf)).toEqual(["docs/idea/01-language-card", "libs/web/", "learn/", "learn/cards", ""]);
    expect([addressOf("play/README.md"), addressOf("src/crates/diag/codes.md")]).toEqual(["play/README", "errors/"]);
  });

  test("has a file, and a source beside it", () => {
    expect(["", "learn/", "learn/cards"].map(fileOf)).toEqual(["index.html", "learn/index.html", "learn/cards.html"]);
    expect([sourceOf("docs/idea/"), sourceOf("errors/E-OPEN"), sourceOf("learn/cards", "slg")]).toEqual([
      "docs/idea/README.md",
      "errors/E-OPEN.md",
      "learn/cards.slg",
    ]);
  });

  test("is reached from any other by a relative link", () => {
    expect(link("", "learn/")).toBe("learn/");
    expect(link("learn/cards", "learn/")).toBe("./");
    expect(link("learn/cards", "learn/sizes")).toBe("sizes");
    expect(link("docs/idea/", "docs/idea/01-language-card")).toBe("01-language-card");
    expect(link("docs/idea/01-language-card", "")).toBe("../../");
    expect(link("docs/idea/01-language-card", "assets/site.css")).toBe("../../assets/site.css");
  });
});

test("every page has one address, and no two the same", () => {
  const addresses = groups()
    .flatMap((g) => g.files)
    .map(addressOf);
  expect(new Set(addresses).size).toBe(addresses.length);
});

describe("a link of the Markdown", () => {
  const pages = new Set(["docs/idea/README.md", "docs/idea/06-logic-and-tests.md", "docs/learn/cards.slg"]);
  const to = (href: string) => target(href, "docs/idea/06-logic-and-tests.md", pages);

  test("leads to the page of a file or a folder that has one", () => {
    expect(to("README.md#what-runs")).toBe("./#what-runs");
    expect(to("../idea/")).toBe("./");
    expect(to("../learn/cards.slg")).toBe("../../learn/cards");
    expect(to("#budgets")).toBe("#budgets");
  });

  test("leads to the repository for what has none, and is left alone when it is an address", () => {
    expect(to("../../src/Cargo.toml")).toBe("https://github.com/developerz-ai/spec-lang/blob/main/src/Cargo.toml");
    expect(to("../../src/crates")).toBe("https://github.com/developerz-ai/spec-lang/tree/main/src/crates");
    expect(to("https://example.org/a")).toBe("https://example.org/a");
    expect(target("README.md#license", "CONTRIBUTING.md", new Set(["README.md"]))).toBe(
      "https://github.com/developerz-ai/spec-lang/blob/main/README.md#license",
    );
  });
});

describe("a page from Markdown", () => {
  const page = render(
    "docs/x.md",
    "# A `b`\n\nWhat this page is about, in a sentence.\n\n## One\n\ntext <b> & more\n\n## One\n\n| a |\n|---|\n| `x \\| y` |\n",
    none,
  );

  test("has a title, a description, and the anchors GitHub gives", () => {
    expect([page.title, page.description]).toEqual(["A b", "What this page is about, in a sentence."]);
    expect(page.headings.map((h) => h.id)).toEqual(["a-b", "one", "one-1"]);
  });

  test("shows markup in the text as text", () => {
    expect(page.html).toContain("<p>text &lt;b&gt; &amp; more</p>");
    expect(page.html).toContain("<td><code>x | y</code></td>");
  });

  test("keeps what an author notes for the checks to itself, but not a program that has such a line", () => {
    const text =
      "# T\n\nBefore.\n<!-- slg F-LAW -->\n```slg\nlet a = 1;\n<!-- kept -->\n```\n\n<!-- slg\ntype Hidden;\n-->\n```slg\nlet b = 1;\n```\nAfter `<!--`.\n";
    const { html, sections } = render("docs/x.md", text, none);
    expect(textOf(html)).not.toMatch(/F-LAW|Hidden/);
    expect(textOf(html)).toContain("<!-- kept -->");
    expect(textOf(html)).toContain("After <!--.");
    expect(JSON.stringify(sections)).not.toMatch(/F-LAW|Hidden/);
  });

  describe("says under a program what became of it", () => {
    const under = (known: Known) => {
      const programs = new Map([[keyOf("let a = 1;", ""), known]]);
      return render("docs/x.md", "# T\n\n```slg\nlet a = 1;\n```\n", { ...none, programs }).html.split("<figcaption>")[1] ?? "";
    };

    test("that runs, and that more of it is in the playground when lines are left out", () => {
      const verdict = { is: "runs", checks: 2 } as const;
      const whole = under({ verdict, isCut: false, fragment: "#p1=a" });
      expect(textOf(whole)).toStartWith("✓ Runs. Its 2 checks pass. Open it in the playground");
      expect(whole).toContain('href="../play/#p1=a"');
      expect(textOf(under({ verdict, isCut: true, fragment: "#p1=a" }))).toStartWith(
        "✓ Runs, with lines around it that are not shown here.",
      );
    });

    test("by what stands around it: the same text may be whole on one page and cut on another", () => {
      const verdict = { is: "runs", checks: 1 } as const;
      const programs = new Map([
        [keyOf("let a = 1;", ""), { verdict, isCut: false, fragment: "#whole" }],
        [keyOf("let a = 1;", "use text;"), { verdict, isCut: true, fragment: "#cut" }],
      ]);
      const text = "# T\n\n<!-- slg\nuse text;\n-->\n```slg\nlet a = 1;\n```\n\n```slg\nlet a = 1;\n```\n";
      const said = render("docs/x.md", text, { ...none, programs })
        .html.split("<figcaption>")
        .slice(1);
      expect(said.map((s) => [textOf(s).startsWith("✓ Runs, with lines around it"), /#(whole|cut)/.exec(s)?.[1]])).toEqual([
        [true, "cut"],
        [false, "whole"],
      ]);
    });

    test("that is there to show a mistake, with a link to what it is", () => {
      const html = under({
        verdict: { is: "wrong", code: "E-OPEN", why: "`/` on Int: say how to round" },
        isCut: false,
        fragment: "#p1=a",
      });
      expect(textOf(html)).toStartWith("✗ Here to show a mistake, E-OPEN: / on Int: say how to round.");
      expect(html).toContain("<code>/</code> on Int");
      expect(html).toContain('href="../errors/E-OPEN"');
    });
  });

  test("is searched by its sections", () => {
    expect(page.sections).toEqual([
      { id: "a-b", title: "A b", text: "What this page is about, in a sentence." },
      { id: "one", title: "One", text: "text <b> & more" },
      { id: "one-1", title: "One", text: "a x | y" },
    ]);
  });

  test("says under a marked line what the line got", () => {
    const { html } = render("docs/x.md", "# T\n\n```slg\nlet a = 1; //~ nobody reads <a>\n```\n", none);
    expect(html).toContain('<span class="mark">nobody reads &lt;a&gt;</span>');
    expect(html).not.toContain("//~");
  });

  test("shows no picture of another server", () => {
    expect(() => render("docs/x.md", "# T\n\n![a](https://example.org/a.png)\n", none)).toThrow("on another server");
  });
});

describe("the messages", () => {
  test("are all that a program of src/golden gets, each once", async () => {
    const codes = codesOf(await read("src/crates/diag/codes.md")).map((c) => c.code);
    const golden = treeFiles().flatMap((f) => /^src\/golden\/([A-Z-]+)\//.exec(f)?.[1] ?? []);
    expect(golden.length).toBeGreaterThan(0);
    expect([...new Set(golden)].filter((c) => !codes.includes(c))).toEqual([]);
    expect(new Set(codes).size).toBe(codes.length);
  });

  test("lead to what they enforce", () => {
    const files = ["docs/idea/01-language-card.md", "docs/idea/30-type-rules.md", "docs/idea/07-agent-loop.md"];
    expect(linked("`30` section 2", files)).toBe("[`30`](../../../docs/idea/30-type-rules.md) section 2");
    expect(linked("card, Tests", files)).toBe("[card](../../../docs/idea/01-language-card.md), Tests");
    expect(linked("07 The verbs", files)).toBe("[07](../../../docs/idea/07-agent-loop.md) The verbs");
  });
});

describe("a lesson", () => {
  test("is the comment on top, and the program under it", () => {
    const { title, prose, program, red } = lesson(
      "docs/learn/a.slg",
      4,
      "// 4. A law\n//\n// Run it:\n//\n//   spec-lang test\n\nlaw l = 1; //~ F-LAW\n",
    );
    expect([title, prose, red]).toEqual(["A law", "# A law\n\nRun it:\n\n    spec-lang test\n", true]);
    expect(program.files).toEqual([{ path: "a.slg", text: "law l = 1;\n" }]);
  });

  test("is one of ten", async () => {
    const all = await lessons();
    expect(all.map((l) => l.number)).toEqual([1, 2, 3, 4, 5, 6, 7, 8, 9, 10]);
    expect(all.length).toBe(treeFiles().filter((f) => /^docs\/learn\/\w+\.slg$/.test(f)).length);
  });
});

test("the rule of the front page is found in what every backend printed", async () => {
  const rule = await written();
  expect(rule.code).toStartWith("@why(");
  const all = await printed(rule.line);
  expect(all.map((p) => p.name)).toEqual(["Rust", "TypeScript", "Ruby", "C++"]);
  for (const { code } of all) {
    expect(code).toMatch(/\btransfer\b.*[{(,)]/);
    expect(code).toContain("SameAccount");
    expect(code).toMatch(/^\S.*[\s\S]*\n(}|end)$/);
  }
});

describe("how to get it", () => {
  test("is from the source while there is no release, and says so", () => {
    const text = textOf(install("0.1.0", ""));
    expect(text).toContain("cargo install --locked --git https://github.com/developerz-ai/spec-lang spec-lang-cli");
    expect(text).toContain("There is no release yet: this builds version 0.1.0 from the source, and needs Rust.");
    expect(text).not.toContain("/releases/");
  });

  test("is the installer of the newest release once there is one", () => {
    const text = textOf(install("1.0.0", "1.0.0"));
    expect(text).toContain("curl -fsSL https://github.com/developerz-ai/spec-lang/releases/latest/download/install.sh | sh");
    expect(text).toContain("This gets version 1.0.0");
    expect(text).toContain("On Windows the tool itself runs; the apps it prints run on Linux and macOS.");
    expect(text).not.toMatch(/cargo install|no release/);
  });
});
