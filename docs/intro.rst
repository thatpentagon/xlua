Introduction
============

Xlua is a transpiler written in Rust. You write a small, clean language and it
produces real Luau code for Roblox.

Why Xlua?
----------

* **Familiar**: the syntax is close to Python, but without the surprising
  bits (``and``/``or``/``not`` are ``&&``/``||``/``!`` instead).
* **Typed**: structs map to native Luau type annotations, so Roblox Studio's
  type checking works out of the box.
* **Roblox-first**: ``rblx.`` and ``rblx->`` give you the whole API.
* **Fast**: multi-threaded compilation with Rayon.

A tiny example
--------------

.. code-block:: python

   func greet(name: string) -> string {
       return "Hello " .. name
   }

   print(greet("Roblox"))

compiles to:

.. code-block:: lua

   local function greet(name: string): string
       return "Hello " .. name
   end

   print(greet("Roblox"))
