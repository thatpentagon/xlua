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
standard Language Server Protocol over stdio.
