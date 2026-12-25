import { afterAll, describe, expect, it } from "bun:test";
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { ROOT } from "../lib/files.ts";

const PLUGIN = join(ROOT, "plugins/spec-lang");
const json = (path: string) => JSON.parse(readFileSync(path, "utf8"));
/** A variable as the files of a plugin write it. */
const variable = (name: string) => `$\{${name}}`;
const dir = mkdtempSync(join(tmpdir(), "plugin-"));
afterAll(() => rmSync(dir, { recursive: true, force: true }));

describe("the plugin", () => {
  it("is what the marketplace of this repository names, and has no version of its own", () => {
    const { plugins } = json(join(ROOT, ".claude-plugin/marketplace.json"));
    expect(plugins).toHaveLength(1);
    expect(join(ROOT, plugins[0].source)).toBe(PLUGIN);
    const manifest = json(join(PLUGIN, ".claude-plugin/plugin.json"));
    expect([manifest.name, plugins[0].version, manifest.version]).toEqual([plugins[0].name, undefined, undefined]);
  });

  it("has the one text of the skill, to which the folders of the agents lead", () => {
    const skill = realpathSync(join(PLUGIN, "skills/slg/SKILL.md"));
    for (const folder of [".claude", ".agents"]) expect(realpathSync(join(ROOT, folder, "skills/slg/SKILL.md"))).toBe(skill);
    // What every reader of the format asks for: https://agentskills.io/specification.
    const [, name, description] = /^---\nname: (.*)\ndescription: (.*)\n---\n/.exec(readFileSync(skill, "utf8")) ?? [];
    expect(name).toBe("slg");
    expect(description?.length).toBeWithin(1, 1025);
  });

  it("starts the server and the language server by the commands there are", () => {
    expect(json(join(PLUGIN, ".mcp.json")).mcpServers["spec-lang"]).toEqual({
      command: "spec-lang",
      args: ["mcp", variable("CLAUDE_PROJECT_DIR")],
    });
    expect(json(join(PLUGIN, ".lsp.json"))["spec-lang"]).toMatchObject({ command: "spec-lang", args: ["lsp"] });
    for (const command of ["mcp", "lsp", "test"]) expect(existsSync(join(ROOT, `src/crates/cli/src/help/${command}.txt`))).toBe(true);
  });
});

describe("the hook", () => {
  const { hooks } = json(join(PLUGIN, "hooks/hooks.json"));
  const script = join(PLUGIN, "scripts/test-on-save.sh");

  /** What the hook says of a change of `file`, with a `spec-lang` that prints `report` and ends with `code`. */
  function after(file: string, report: string, code: number) {
    const bin = join(dir, "bin");
    mkdirSync(bin, { recursive: true });
    writeFileSync(
      join(bin, "spec-lang"),
      `#!/bin/sh\necho "$@" > "${dir}/asked"\npwd > "${dir}/ran"\ncat <<'END'\n${report}\nEND\nexit ${code}\n`,
    );
    chmodSync(join(bin, "spec-lang"), 0o755);
    rmSync(join(dir, "ran"), { force: true });
    const input = JSON.stringify({ tool_name: "Write", tool_input: { file_path: file, content: '"file_path": "x.slg"' }, cwd: "/" });
    const done = Bun.spawnSync([script], { stdin: Buffer.from(input), env: { PATH: `${bin}:/usr/bin:/bin` } });
    const ran = existsSync(join(dir, "ran")) ? readFileSync(join(dir, "ran"), "utf8").trim() : "";
    return { code: done.exitCode, said: done.stderr.toString(), printed: done.stdout.toString(), ran };
  }

  it("is asked after each of the two tools that write a file", () => {
    const [{ matcher, hooks: handlers }] = hooks.PostToolUse;
    expect([matcher, handlers.map((h: { if: string }) => h.if)]).toEqual(["Write|Edit", ["Write(*.slg)", "Edit(*.slg)"]]);
    for (const h of handlers) expect(h.command).toBe(`"${variable("CLAUDE_PLUGIN_ROOT")}/scripts/test-on-save.sh"`);
  });

  it("gives the model what is red, tested where the file lies, and is silent on green", () => {
    const shop = join(dir, "my shop");
    mkdirSync(shop, { recursive: true });
    const red = after(join(shop, "a.slg"), "  shop\n    pass    test  one\n    FAIL    law  two", 1);
    expect(red).toEqual({ code: 2, said: "  shop\n    FAIL    law  two\n", printed: "", ran: realpathSync(shop) });
    // The first failure is enough for whoever mends it.
    expect(readFileSync(join(dir, "asked"), "utf8")).toBe("test --fail-fast\n");
    expect(after(join(shop, "a.slg"), "1 check: 1 passed", 0)).toMatchObject({ code: 0, said: "", printed: "" });
  });

  it("leaves other files alone, and a machine without the binary", () => {
    expect(after(join(dir, "a.ts"), "x", 1)).toEqual({ code: 0, said: "", printed: "", ran: "" });
    const input = Buffer.from(JSON.stringify({ tool_input: { file_path: join(dir, "a.slg") } }));
    expect(Bun.spawnSync([script], { stdin: input, env: { PATH: "/usr/bin:/bin" } }).exitCode).toBe(0);
  });
});
