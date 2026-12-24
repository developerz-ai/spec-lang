// The language server: started when a .slg file is opened, and again when the setting says that it is another program.
import { type ExtensionContext, window, workspace } from "vscode";
import { type ClientCapabilities, ExecuteCommandRequest, LanguageClient, type StaticFeature } from "vscode-languageclient/node";
import { type Commands, HEARS } from "./protocol.ts";

const PATH = "spec-lang.server.path";

/** What each start of the server is prepared with. */
type Prepare = (client: LanguageClient) => void;

const experimental: StaticFeature = {
  fillClientCapabilities(capabilities: ClientCapabilities) {
    capabilities.experimental = { ...capabilities.experimental, ...HEARS };
  },
  initialize() {},
  getState: () => ({ kind: "static" }),
  clear() {},
};

export class Server {
  #client: LanguageClient | undefined;
  readonly #prepare: Prepare;

  constructor(context: ExtensionContext, prepare: Prepare) {
    this.#prepare = prepare;
    context.subscriptions.push(
      workspace.onDidChangeConfiguration(async (change) => {
        if (change.affectsConfiguration(PATH)) await this.restart();
      }),
    );
  }

  static program(): string {
    return workspace.getConfiguration().get<string>(PATH) || "spec-lang";
  }

  async restart(): Promise<void> {
    await this.stop();
    const run = { command: Server.program(), args: ["lsp"] };
    const client = new LanguageClient("spec-lang", run, { documentSelector: [{ scheme: "file", language: "slg" }] });
    client.registerFeature(experimental);
    this.#prepare(client);
    this.#client = client;
    try {
      await client.start();
    } catch (why) {
      this.#client = undefined;
      // Colours, brackets and snippets do without it.
      const choice = await window.showWarningMessage(
        `The spec-lang server does not start: ${why}. The setting ${PATH} says where the program is.`,
        "Open the setting",
      );
      if (choice) await openSetting();
    }
  }

  async stop(): Promise<void> {
    const client = this.#client;
    this.#client = undefined;
    await client?.stop();
  }

  /** Ask the server to do something with a document. The error says why it does not. */
  async ask<C extends keyof Commands>(command: C, uri: string, ...takes: Commands[C]["takes"]): Promise<Commands[C]["gives"]> {
    if (!this.#client?.isRunning()) throw new Error("the spec-lang server does not run");
    return await this.#client.sendRequest(ExecuteCommandRequest.type, { command, arguments: [uri, ...takes] });
  }
}

async function openSetting(): Promise<void> {
  const { commands } = await import("vscode");
  await commands.executeCommand("workbench.action.openSettings", PATH);
}
