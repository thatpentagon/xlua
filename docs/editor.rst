Editor support
==============

VS Code
-------

A full extension lives in the ``vscode/`` folder:

* syntax highlighting for ``.xl`` / ``.xlua``
* snippets
* language-server diagnostics, hover, and completion

Build the language server first:

.. code-block:: sh

   cargo build --release --bin xlua-lsp

Then open ``vscode/`` and press ``F5`` to run the extension in development.

Language server
---------------

Start it directly with ``xlua lsp`` (or the ``xlua-lsp`` binary). It speaks the
standard Language Server Protocol over stdio and provides:

Roblox API IntelliSense
    The full Roblox API (classes, properties, functions, events, callbacks and
    enums from the official API dump) is embedded. Completions and hover docs
    resolve member chains such as ``rblx.game.Players.LocalPlayer.Character``.
    ``Instance.new("Part")`` resolves to the ``Part`` class, so its members are
    offered after a following dot.

Error handling
    Syntax errors are reported as diagnostics with source line/column.

Import helper
    ``import `` lists the ``.xl`` modules next to the current file, and
    go-to-definition opens the imported file.

Multi-file support
    Open documents are indexed, so functions, structs and top-level variables
    from other files appear in completions and cross-file definitions.

Regenerating the API dataset
----------------------------

The embedded dataset is generated from Roblox's ``API-Dump.json``:

.. code-block:: sh

   python3 tools/gen_roblox_api.py /path/to/API-Dump.json src/data/roblox_api.json
