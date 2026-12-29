"""Descarga la libmpv de native/libmpv.toml, comprueba su SHA-256 y la deja en su carpeta.

python packaging/libmpv.py [plataforma]
"""

import hashlib
import io
import pathlib
import sys
import tomllib
import urllib.request
import zipfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
KEEP = ("libmpv-components.txt",)


def main(platform="windows-x86_64"):
    source = tomllib.loads((ROOT / "native/libmpv.toml").read_text("utf-8"))[platform]
    folder = ROOT / "native" / platform
    stamp = folder / "sha256.txt"
    wanted = [source["file"], *KEEP]
    if stamp.exists() and stamp.read_text() == source["sha256"] and all((folder / n).exists() for n in wanted):
        print(f"{source['file']}: ya está")
        return
    print(f"Descargando {source['url']}")
    with urllib.request.urlopen(source["url"], timeout=60) as reply:
        data = reply.read()
    found = hashlib.sha256(data).hexdigest()
    if found != source["sha256"]:
        sys.exit(f"SHA-256 inesperado: {found}")
    folder.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(io.BytesIO(data)) as archive:
        for name in wanted:
            entries = [e for e in archive.namelist() if e.rsplit("/", 1)[-1] == name]
            if len(entries) != 1:
                sys.exit(f"Se esperaba un {name} en el zip y hay {len(entries)}")
            (folder / name).unlink(missing_ok=True)  # target/ puede tener un enlace a la anterior
            (folder / name).write_bytes(archive.read(entries[0]))
    stamp.write_text(source["sha256"])
    print(f"{source['file']}: lista en {folder.relative_to(ROOT)}")


if __name__ == "__main__":
    main(*sys.argv[1:])
