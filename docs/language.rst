The Xlua language
=================

Comments
--------

Use ``#`` or ``--`` for line comments.

Variables
---------

Declare variables with ``let`` (mutable) or ``const`` (immutable, by
convention):

.. code-block:: python

   let x = 5
   const name = "Steve"

Types are optional but encouraged:

.. code-block:: python

   let hp: number = 100

Logical operators
-----------------

Unlike Python, Xlua uses C-style operators:

=========== =========
Xlua        Luau
=========== =========
``&&``      ``and``
``||``      ``or``
``!``       ``not``
``==``      ``==``
``!=``      ``~=``
=========== =========

Functions
---------

.. code-block:: python

   func add(a: number, b: number) -> number {
       return a + b
   }

Both brace blocks and indentation blocks are allowed.

Ranges
------

Ranges use Rust-style syntax. ``a..b`` is exclusive and ``a..=b`` is
inclusive:

.. code-block:: python

   for i in 0..10 { ... }      # 0, 1, ..., 9
   for i in 0..=10 { ... }     # 0, 1, ..., 10

A range used outside a loop becomes a table with ``start`` and ``stop``
fields.

String concatenation
--------------------

Concatenate strings with ``++`` (it compiles to Luau's ``..``):

.. code-block:: python

   let greeting = "Hello " ++ name

Structs
-------

Structs become Luau type aliases:

.. code-block:: python

   struct Point {
       x: number
       y: number
   }

   let p = Point { x = 1, y = 2 }

Control flow
------------

.. code-block:: python

   if x > 0 && y < 10 {
       print("in range")
   } else {
       print("out")
   }

   while x < 10 {
       x = x + 1
   }

   for i in range(1, 10) {      # numeric loop
       print(i)
   }

   for i in 1..10 {             # range, exclusive
       print(i)
   }

   for i in 1..=10 {            # range, inclusive
       print(i)
   }

   for item in some_list {      # generic loop
       print(item)
   }
