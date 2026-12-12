import * as vscode from "vscode";
import * as path from "path";
import * as fs from "fs";
import {
  LanguageClient,
  LanguageClientOptions,
  ServerOptions,
} from "vscode-languageclient/node";

let client: LanguageClient;

/**
 * Resolve the language server binary.
 *
 * Order of precedence:
 *   1. `xlua.serverPath` setting (explicit override).
 *   2. A binary bundled with the extension under `bin/`.
 *   3. `xlua-lsp` on the PATH.
 */
function resolveServerPath(context: vscode.ExtensionContext): string {
  const configured = vscode.workspace
    .getConfiguration("xlua")
    .get<string>("serverPath");
  if (configured) {
    return configured;
  }

  const platform = process.platform;
  const exe = platform === "win32" ? "xlua-lsp.exe" : "xlua-lsp";
  const bundled = path.join(context.extensionPath, "bin", exe);
  if (fs.existsSync(bundled)) {
    return bundled;
  }

  return "xlua-lsp";
}

export function activate(context: vscode.ExtensionContext) {
  const serverPath = resolveServerPath(context);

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
