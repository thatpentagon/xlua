import * as vscode from "vscode";
import * as path from "path";
import {
  LanguageClient,
  LanguageClientOptions,
  ServerOptions,
} from "vscode-languageclient/node";

let client: LanguageClient;

export function activate(context: vscode.ExtensionContext) {
  const serverPath: string =
    vscode.workspace.getConfiguration("xlua").get("serverPath") || "xlua-lsp";

  const serverOptions: ServerOptions = {
    command: serverPath,
  };

  const clientOptions: LanguageClientOptions = {
    documentSelector: [{ scheme: "file", language: "xlua" }],
    synchronize: {
      fileEvents: vscode.workspace.createFileSystemWatcher("**/*.xl"),
    },
  };

  client = new LanguageClient(
    "xlua-lsp",
    "Xlua Language Server",
    serverOptions,
    clientOptions
  );

  client.start();
}

export function deactivate(): Thenable<void> | undefined {
  if (!client) {
    return undefined;
  }
  return client.stop();
}
