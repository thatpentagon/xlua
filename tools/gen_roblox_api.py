#!/usr/bin/env python3
"""Generate a compact Roblox API dataset for the Xlua language server.

Reads a Roblox API dump (API-Dump.json) and writes a compact JSON containing
only the members needed for IntelliSense: properties, functions, events and
callbacks, plus enum item names.

Usage:
    python3 tools/gen_roblox_api.py /path/to/API-Dump.json src/data/roblox_api.json
"""

import json
import sys


def type_name(t):
    """Best-effort display name for a ValueType/ReturnType/Type object."""
    if t is None:
        return "void"
    if isinstance(t, str):
        return t
    if isinstance(t, list):
        # Multiple return values.
        if not t:
            return "void"
        return ", ".join(type_name(x) for x in t)
    category = t.get("Category", "")
    name = t.get("Name", "any")
    if category == "Optional" and "ValueType" in t:
        inner = type_name(t.get("ValueType"))
        return f"{inner}?"
    if category == "Union" and "ValueTypes" in t:
        parts = [type_name(v) for v in t.get("ValueTypes", [])]
        return " | ".join(parts)
    if name is None:
        return "any"
    return name


def main():
    if len(sys.argv) != 3:
        print(__doc__)
        sys.exit(1)

    src_path, out_path = sys.argv[1], sys.argv[2]
    dump = json.load(open(src_path, encoding="utf-8"))

    classes = {}
    for c in dump.get("Classes", []):
        name = c.get("Name")
        members = {}
        for m in c.get("Members", []):
            mtype = m.get("MemberType")
            if mtype not in ("Property", "Function", "Event", "Callback"):
                continue
            mname = m.get("Name")
            entry = {"kind": mtype}
            if mtype == "Property":
                entry["type"] = type_name(m.get("ValueType"))
            else:
                params = [
                    {"name": p.get("Name", ""), "type": type_name(p.get("Type"))}
                    for p in m.get("Parameters", [])
                ]
                entry["params"] = params
                if mtype == "Function":
                    entry["ret"] = type_name(m.get("ReturnType"))
                elif mtype == "Event" or mtype == "Callback":
                    entry["ret"] = type_name(m.get("ReturnType"))
            members[mname] = entry
        classes[name] = {"super": c.get("Superclass"), "members": members}

    enums = {}
    for e in dump.get("Enums", []):
        enums[e.get("Name")] = [i.get("Name") for i in e.get("Items", [])]

    out = {
        "version": dump.get("Version"),
        "classes": classes,
        "enums": enums,
    }
    with open(out_path, "w", encoding="utf-8") as f:
        json.dump(out, f, separators=(",", ":"))

    n_members = sum(len(c["members"]) for c in classes.values())
    print(f"wrote {out_path}: {len(classes)} classes, {len(enums)} enums, "
          f"{n_members} members")


if __name__ == "__main__":
    main()
