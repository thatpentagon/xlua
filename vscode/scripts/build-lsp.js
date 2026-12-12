// Builds the xlua-lsp Rust binary and copies it into the extension's
// `bin/` directory so the published extension is self-contained.
//
// Usage: node scripts/build-lsp.js
// Requires: cargo on the PATH, run from the `vscode/` directory.

const { execSync } = require("child_process");
const fs = require("fs");
const path = require("path");

const repoRoot = path.resolve(__dirname, "..", "..");
const binDir = path.join(__dirname, "..", "bin");
const exeName = process.platform === "win32" ? "xlua-lsp.exe" : "xlua-lsp";
const targetDir =
  process.platform === "win32"
    ? path.join(repoRoot, "target", "release", "xlua-lsp.exe")
    : path.join(repoRoot, "target", "release", "xlua-lsp");

function run(cmd, cwd) {
  console.log(`> ${cmd}`);
  execSync(cmd, { cwd, stdio: "inherit" });
}

console.log("Building xlua-lsp (release)...");
run("cargo build --release --bin xlua-lsp", repoRoot);

fs.mkdirSync(binDir, { recursive: true });
fs.copyFileSync(targetDir, path.join(binDir, exeName));
fs.chmodSync(path.join(binDir, exeName), 0o755);

console.log(`Copied ${exeName} -> ${path.join(binDir, exeName)}`);
