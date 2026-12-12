# Xlua for VS Code

Syntax highlighting, snippets, and language-server support for **Xlua**.

## Features

- Syntax highlighting for `.xl` / `.xlua` files
- Snippets for common constructs (`func`, `struct`, `for`, `rblx.`, …)
- Diagnostics via the Xlua language server
- Hover and completion

## Build the extension

You need [Rust](https://rustup.rs/) and [Node.js](https://nodejs.org/).

```sh
cd vscode
npm install          # once, install JS deps
npm run build        # builds the Rust LSP + compiles the TypeScript
```

`npm run build` runs `scripts/build-lsp.js`, which:

1. runs `cargo build --release --bin xlua-lsp` in the repo root, and
2. copies the binary into `bin/` so the published extension is self-contained.

### Package a `.vsix`

```sh
npm run package      # builds everything and runs `vsce package`
```

This produces `xlua-0.1.0.vsix`, installable via:

```sh
code --install-extension xlua-0.1.0.vsix
```

### Run in development

Open this folder in VS Code and press `F5` (a launch config is provided). The
extension resolves the server from, in order: the `xlua.serverPath` setting,
a bundled `bin/xlua-lsp`, then `xlua-lsp` on the `PATH`.
