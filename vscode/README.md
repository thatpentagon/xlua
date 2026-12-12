# Xlua for VS Code

Syntax highlighting, snippets, and language-server support for **Xlua**.

## Features

- Syntax highlighting for `.xl` / `.xlua` files
- Snippets for common constructs (`func`, `struct`, `for`, `rblx.`, …)
- Diagnostics via the Xlua language server
- Hover and completion

## Setup

1. Build the language server binary (`xlua-lsp`) from the Xlua repository:
   ```sh
   cargo build --release --bin xlua-lsp
   ```
2. Put the binary on your `PATH`, or set `xlua.serverPath` to its full path.
3. Press `F5` from this folder to launch a development instance of the extension.
