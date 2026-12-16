"""Mirror locale (SOLO PROVE) del catalogo ALMA: serve la cartella di rilascio e il modello base, con supporto Range.
Ascolta solo su 127.0.0.1. Uso: python mirror.py RELEASE_DIR BASE_DIR[;BASE_DIR2...] [PORT]  (i file base/ si cercano nelle cartelle in ordine)"""
import sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

REL = Path(sys.argv[1]).resolve()
BASES = [Path(b).resolve() for b in sys.argv[2].split(";")]
PORT = int(sys.argv[3]) if len(sys.argv) > 3 else 8765


class H(BaseHTTPRequestHandler):
    def _file(self):
        p = self.path.split("?")[0].lstrip("/")
        roots, rel = (BASES, p[5:]) if p.startswith("base/") else ([REL], p)
        for root in roots:
            f = (root / rel).resolve()
            if f.is_file() and root in f.parents:
                return f
        return None

    def do_GET(self):  # noqa: N802
        f = self._file()
        if not f:
            self.send_error(404); return
        size = f.stat().st_size
        start = 0
        rng = self.headers.get("Range", "")
        if rng.startswith("bytes="):
            start = int(rng[6:].split("-")[0] or 0)
            self.send_response(206)
            self.send_header("Content-Range", f"bytes {start}-{size - 1}/{size}")
        else:
            self.send_response(200)
        self.send_header("Content-Length", str(size - start))
        self.send_header("Accept-Ranges", "bytes")
        self.end_headers()
        with open(f, "rb") as fh:
            fh.seek(start)
            while b := fh.read(1 << 20):
                try:
                    self.wfile.write(b)
                except (ConnectionResetError, BrokenPipeError):
                    return

    def log_message(self, *a):
        pass


print(f"mirror su http://127.0.0.1:{PORT}", flush=True)
ThreadingHTTPServer(("127.0.0.1", PORT), H).serve_forever()
