Command line
============

Run ``xlua --help`` for the full list.

.. code-block:: text

   xlua [FILES...] [OPTIONS]

   -o, --out <DIR>      output directory
   --inline             inline imports instead of require
   --threads <N>        compile thread count (default: all cores)
   --emit <FORMAT>      luau | module | script
   --check              parse only

Subcommands
-----------

``init-project [NAME]``
    Print a Rojo ``default.project.json``.

``project --project P``
    Compile every source directory declared in a Rojo project.

``lsp``
    Start the language server over stdio.
