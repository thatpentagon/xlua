# ✨ Xlua

> A friendly language that compiles to **Roblox Luau** 🎮

Xlua is a transpiler written in **Rust** 🦀. It turns a clean, Python-like
syntax into real Luau code you can drop straight into Roblox Studio.

- 🐍 Python-like syntax, minus the weird parts
- ⚡ `&&`, `||`, `!` instead of `and`, `or`, `not`
- 🧱 Structs, with real Luau type annotations
- 🌍 Global Roblox API: `rblx.game`, `rblx->event`
- 📦 Imports with `import name`
- 🔗 Roblox Studio project integration (Rojo + `.rbxmx`)
- 🧩 Snippets & a layer of simpler built-in functions
- 🚩 Lots of transpiling flags
- 🧵 Multi-threaded compilation
- 🧠 A real LSP + VS Code extension

---

## 📦 Installation

You need [Rust](https://rustup.rs/) (stable is fine):

```sh
git clone https://github.com/yourname/xlua
cd xlua
cargo build --release
```

The binaries land in `target/release/`:

| Binary | What it does |
|--------|--------------|
| `xlua` | The command-line transpiler |
| `xlua-lsp` | The language server |

Add it to your `PATH` for convenience:

```sh
cargo install --path .
```

---

## 🚀 Quick start

Write a file `hello.xl`:

```python
func greet(name: string) -> string {
    return "Hello " ++ name
}

print(greet("Roblox"))
```

Compile it:

```sh
xlua hello.xl            # writes hello.luau next to it
xlua hello.xl --out build
xlua .                   # compile every .xl file in the folder (multi-threaded!)
```

You get clean Luau:

```lua
local function greet(name: string): string
    return "Hello " .. name
end

print(greet("Roblox"))
```

---

## 🗣️ The language in 60 seconds

```python
# comments use # (or --)

import utils                       # 📦 imports

struct Player {                    # 🧱 structs -> Luau types
    name: string
    hp: number
}

func heal(p: Player, amount: number) {   # ⚡ typed functions
    p.hp = p.hp + amount
}

let p = Player { name = "Steve", hp = 50 }   # struct literal

if p.hp > 0 && p.name != "" {              # ⚡ && / || / !
    heal(p, 10)
} else {
    print("ded 💀")
}

for i in 1..10 {                # 🔁 range (exclusive)
    print(i)
}

for i in 1..=10 {               # 🔁 range (inclusive)
    print(i)
}
```

### ❌ Not like Python

| Python | Xlua |
|--------|------|
| `and` / `or` / `not` | `&&` / `\|\|` / `!` |
| `class` | `struct` (data only, no inheritance) |
| `def` | `func` |
| `self` | plain parameter, like Lua |

---

## 🌍 Roblox API support

Reach the whole Roblox API through two prefixes:

### `rblx.` — call any API

```python
let players = rblx.game.Players          # -> game.Players
let part = rblx.Instance.new("Part")     # -> Instance.new("Part")
```

Everything after `rblx.` is emitted **verbatim** as Luau.

### `rblx->` — connect an event trigger

```python
rblx->part.Touched(func(hit) {
    print(hit.Name)
})
```

This becomes:

```lua
part.Touched:Connect(function(hit)
    print(hit.Name)
end)
```

---

## 📦 Imports

```python
import utils
utils.doThing()
```

By default this emits a `require`:

```lua
local utils = require("utils")
```

Use `--inline` to bake imported files into the output instead:

```sh
xlua main.xl --inline
```

The compiler looks for `utils.xl`, `utils/init.xl`, or `utils/mod.xl`.

---

## 🚩 Transpiling flags

```
xlua [FILES...] [OPTIONS]

  -o, --out <DIR>      output directory
  --inline             inline imports (no require)
  --threads <N>        number of compile threads (default: all cores)
  --emit <FORMAT>      luau | module | script
  --check              parse only, don't write anything

SUBCOMMANDS
  init-project [NAME]  print a Rojo default.project.json
  project --project P  compile every source dir in a Rojo project
  lsp                  start the language server
```

| `--emit` value | Output |
|----------------|--------|
| `luau` (default) | plain `.luau` source |
| `module` | a `ModuleScript` `.rbxmx` fragment |
| `script` | a `Script` `.rbxmx` fragment |

---

## 🔗 Roblox Studio integration

Xlua speaks the Roblox ecosystem:

- **Rojo**: `xlua init-project` prints a ready-to-use `default.project.json`
  that maps your `src/*.xl` files into `ReplicatedStorage` as scripts.
- **Model files**: `--emit module` / `--emit script` wrap output as
  `.rbxmx` XML you can import into Studio.

```sh
xlua init-project mygame > default.project.json
xlua project --project default.project.json
```

---

## 🧩 Snippets & the simpler function layer

The VS Code extension ships snippets for `func`, `struct`, `for`, `if`,
`rblx.`, and more — just type the prefix and hit `Tab`.

The **function layer** is a set of tiny conveniences the compiler understands,
so you can write less:

```python
for i in range(1, 10) { ... }   # numeric for, no pairs() boilerplate
```

More helpers land over time; each one compiles to the idiomatic Luau form.

---

## 🧵 Multi-threaded compilation

Compilation is parallel by default using Rayon. Compiling a whole project
(`xlua .`) fans out across every core. Tune it with `--threads N`.

---

## 🧠 LSP & editor support

```sh
xlua lsp          # or run the xlua-lsp binary directly
```

The language server ships with:

- 🌍 **Roblox API IntelliSense** — the full Roblox API (970 classes, 670
  enums, 8,500+ members from the official API dump) is embedded. Get accurate
  completions and hover docs for chains like
  `rblx.game.Players.LocalPlayer.Character`, and `Instance.new("Part").`
  resolves to `Part` members.
- 🛠️ **Error handling** — syntax errors are reported as editor diagnostics
  with source positions.
- 📦 **Import helper** — `import ` suggests available modules, and
  go-to-definition jumps to the imported file.
- 📁 **Multi-file support** — open documents are indexed so symbols from other
  files show up in completions and definitions.

The `vscode/` folder contains a full VS Code extension (syntax highlighting,
snippets, and LSP wiring).

---

## 📚 Documentation

- **Sphinx** docs live in [`docs/`](docs/) — build with `make -C docs html`.
- **Man pages** live in [`man/`](man/) for the desperate: `man xlua`.

---

## 🏗️ Development

```sh
cargo test      # run the test suite
cargo build     # dev build
cargo build --release
```

Contributions are welcome! Check the [issue tracker](https://github.com/yourname/xlua/issues).

---

## 📄 License

MIT — see [LICENSE](LICENSE).
