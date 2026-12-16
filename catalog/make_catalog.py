"""Catalogo firmato dei moduli ALMA: catalog.json + catalog.json.sig (ed25519, chiave privata offline dell'autore).
Uso: python make_catalog.py OUT_DIR KEY_FILE id=MANIFEST_PATH=MANIFEST_URL [id=...]
Il launcher accetta solo cataloghi firmati con la chiave pubblica incorporata (hub/src-tauri/keys/alma-catalog.pub)."""
import hashlib
import json
import subprocess
import sys
from pathlib import Path

HUB = Path(__file__).resolve().parents[1] / "hub" / "src-tauri"


def build(out: Path, key: Path, entries: list[tuple[str, Path, str]]) -> Path:
    mods = []
    for mid, mpath, url in entries:
        m = json.loads(mpath.read_text(encoding="utf-8"))
        assert m["id"] == mid, (m["id"], mid)
        mods.append({"id": mid, "version": m["version"], "manifest_url": url,
                     "manifest_sha256": hashlib.sha256(mpath.read_bytes()).hexdigest()})
    out.mkdir(parents=True, exist_ok=True)
    cat = out / "catalog.json"
    cat.write_text(json.dumps({"schema": 1, "modules": mods}, indent=1), encoding="utf-8")
    subprocess.run(["cargo", "run", "-q", "--example", "catalog_tool", "--", "sign", str(key), str(cat)], cwd=HUB, check=True)
    return cat


if __name__ == "__main__":
    out, key = Path(sys.argv[1]), Path(sys.argv[2])
    ents = [tuple(a.split("=", 2)) for a in sys.argv[3:]]
    print(build(out, key, [(i, Path(p), u) for i, p, u in ents]))
