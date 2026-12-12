Roblox API support
==================

Xlua gives you the entire Roblox API through two prefixes.

``rblx.`` — call the API
------------------------

Everything after ``rblx.`` is emitted verbatim as Luau:

.. code-block:: python

   let players = rblx.game.Players
   let part = rblx.Instance.new("Part")

.. code-block:: lua

   local players = game.Players
   local part = Instance.new("Part")

``rblx->`` — connect an event
-----------------------------

.. code-block:: python

   rblx->part.Touched(func(hit) {
       print(hit.Name)
   })

compiles to:

.. code-block:: lua

   part.Touched:Connect(function(hit)
       print(hit.Name)
   end)

Roblox Studio integration
-------------------------

* ``xlua init-project`` prints a Rojo ``default.project.json``.
* ``--emit module`` / ``--emit script`` wrap output as ``.rbxmx`` XML.
