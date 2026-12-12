# Xlua website

A small htmx-powered site for Xlua.

## Run

```sh
# build the compiler first (from the repo root)
cargo build --release
export PATH="$PWD/target/release:$PATH"

# serve the site
python3 server.py --port 8000
```

Then open <http://127.0.0.1:8000>.

The "Try it" box POSTs your source to `/api/transpile`, which runs the real
`xlua` binary and returns the Luau output.
