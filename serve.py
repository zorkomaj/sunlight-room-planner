"""Serve docs/ on http://localhost:8137 for local use. Run: py serve.py"""

from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

# Fixed: the browser ties saved rooms to the address, port included.
PORT = 8137
ROOT = Path(__file__).resolve().parent / "docs"


class Handler(SimpleHTTPRequestHandler):
    # The Windows registry can hold wrong types for these, so set them here.
    extensions_map = SimpleHTTPRequestHandler.extensions_map | {
        ".wasm": "application/wasm",
        ".js": "text/javascript",
        ".css": "text/css",
        ".html": "text/html",
        ".json": "application/json",
        ".glb": "model/gltf-binary",
    }

    def end_headers(self):
        self.send_header("Cache-Control", "no-store")
        super().end_headers()


class Server(ThreadingHTTPServer):
    # On Windows, address reuse would let two servers share the port silently.
    allow_reuse_address = False


if __name__ == "__main__":
    with Server(("127.0.0.1", PORT), partial(Handler, directory=str(ROOT))) as server:
        print(f"Serving {ROOT} on http://localhost:{PORT}  (Ctrl+C stops)", flush=True)
        try:
            server.serve_forever()
        except KeyboardInterrupt:
            pass
