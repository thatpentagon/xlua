#!/usr/bin/env python3
"""Tiny htmx backend for the Xlua website.

Serves static files and exposes POST /api/transpile, which shells out to the
`xlua` binary and returns the Luau output (or an error).

Usage:
    python3 server.py [--port 8000]
"""

import argparse
import http.server
import json
import os
import subprocess
import tempfile

HERE = os.path.dirname(os.path.abspath(__file__))


class Handler(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        if self.path in ("/", "/index.html"):
            self._serve(os.path.join(HERE, "index.html"), "text/html")
        elif self.path == "/style.css":
            self._serve(os.path.join(HERE, "style.css"), "text/css")
        else:
            self.send_error(404)

    def do_POST(self):
        if self.path != "/api/transpile":
            self.send_error(404)
            return
        length = int(self.headers.get("Content-Length", 0))
        body = self.rfile.read(length).decode("utf-8")
        source = json.loads(body).get("source", "")

        output = transpile(source)
        self.send_response(200)
        self.send_header("Content-Type", "text/html")
        self.end_headers()
        self.wfile.write(output.encode("utf-8"))

    def _serve(self, path, ctype):
        try:
            with open(path, "rb") as f:
                data = f.read()
        except OSError:
            self.send_error(404)
            return
        self.send_response(200)
        self.send_header("Content-Type", ctype)
        self.end_headers()
        self.wfile.write(data)


def transpile(source: str) -> str:
    with tempfile.NamedTemporaryFile("w", suffix=".xl", delete=False) as f:
        f.write(source)
        path = f.name
    try:
        result = subprocess.run(
            ["xlua", "--check", path] if False else ["xlua", path],
            capture_output=True,
            text=True,
        )
        if result.returncode != 0:
            return f"<pre class='output error'>{escape(result.stderr)}</pre>"
        with open(path.rsplit(".", 1)[0] + ".luau") as f:
            return f"<pre class='output'><code>{escape(f.read())}</code></pre>"
    finally:
        os.unlink(path)
        luau = path.rsplit(".", 1)[0] + ".luau"
        if os.path.exists(luau):
            os.unlink(luau)


def escape(s: str) -> str:
    return s.replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--port", type=int, default=8000)
    args = parser.parse_args()
    http.server.HTTPServer(("127.0.0.1", args.port), Handler).serve_forever()


if __name__ == "__main__":
    main()
