"""Comprobaciones, latest.json y sumas de las versiones. Lo usan los workflows.

python packaging/release.py matrix                           sistemas activos, para la matriz de build.yml
python packaging/release.py check v1.2.3                     etiqueta, versión, notas y secretos
python packaging/release.py key <archivo.sig>                la firma es de la llave de la app
python packaging/release.py bundle v1.2.3 <origen> <destino> nombres públicos, latest.json y SHA256SUMS.txt
"""

import base64
import datetime
import hashlib
import json
import os
import pathlib
import re
import shutil
import sys

SECRETS = ["CARGO_PACKAGER_SIGN_PRIVATE_KEY", "CARGO_PACKAGER_SIGN_PRIVATE_KEY_PASSWORD"]

MATRIX = {
    "windows": {"os": "windows-latest", "formats": "nsis,wix", "native": "windows-x86_64"},
    # Intel: crea la misma app universal, y los de Apple Silicon no siempre están libres.
    "macos": {"os": "macos-15-intel", "formats": "app,dmg", "native": "darwin-universal"},
    "linux": {"os": "ubuntu-22.04", "formats": "appimage,deb", "native": "linux-x86_64"},
}

# Cada copia busca la clave de su instalador. La del .deb solo sirve para avisar: lo
# actualiza el sistema, pero el actualizador exige un `format` que conozca.
UPDATES = [
    ("windows", "-setup.exe", "x64-setup.exe", "nsis", ["windows-x86_64-nsis"]),
    ("windows", ".msi", "x64_en-US.msi", "wix", ["windows-x86_64-msi"]),
    ("macos", ".app.tar.gz", "universal.app.tar.gz", "app", ["darwin-aarch64-app", "darwin-x86_64-app"]),
    ("linux", ".AppImage", "amd64.AppImage", "appimage", ["linux-x86_64-appimage"]),
    ("linux", ".deb", "amd64.deb", "appimage", ["linux-x86_64-deb"]),
]


def fail(message):
    sys.exit(f"::error::{message}")


def read(path):
    return pathlib.Path(path).read_text(encoding="utf-8")


def platforms():
    return json.loads(read("packaging/platforms.json"))


def matrix():
    print(json.dumps([{"name": name, **MATRIX[name]} for name in platforms()]))


def version(tag):
    found = re.search(r'^version = "([^"]+)"', read("Cargo.toml"), re.M).group(1)
    if not re.fullmatch(r"v\d+\.\d+\.\d+", tag):
        fail(f"La etiqueta debe tener la forma v1.2.3, no «{tag}»")
    if tag != f"v{found}":
        fail(f"La etiqueta {tag} no coincide con la versión {found} de Cargo.toml")
    return found


def key_id(encoded):
    """Identificador de la llave en una llave pública o una firma de minisign."""
    line = base64.b64decode(encoded.strip()).decode().splitlines()[1]
    return base64.b64decode(line)[2:10]


def check_key(signature, name):
    source = read("src/platform/update.rs")
    key = re.search(r'UPDATE_PUBKEY"\).*?None => "([^"]+)"', source, re.S).group(1)
    if key_id(signature) != key_id(key):
        fail(f"{name}: la firma no corresponde a la llave pública de la app")


def check(tag):
    version(tag)
    if read("RELEASE_NOTES.md").splitlines()[0] != f"# Lume Player {tag}":
        fail(f"RELEASE_NOTES.md no es de la versión {tag}")
    for name in SECRETS:
        if not os.environ.get(name):
            fail(f"Falta el secreto de {name}")


def bundle(tag, source, target):
    number = version(tag)
    files = [f for f in pathlib.Path(source).rglob("*") if f.is_file()]
    out = pathlib.Path(target)
    out.mkdir(parents=True)

    def only(suffix):
        found = [f for f in files if f.name.endswith(suffix)]
        if len(found) != 1:
            fail(f"Se esperaba un archivo *{suffix} y hay {len(found)}")
        return found[0]

    def publish(file, name):
        name = f"LumePlayer_{number}_{name}"
        shutil.copyfile(file, out / name)
        return name

    active, entries = platforms(), {}
    if "macos" in active:
        publish(only(".dmg"), "universal.dmg")
    for system, suffix, name, kind, targets in UPDATES:
        if system not in active:
            continue
        file = only(suffix)
        signature = read(f"{file}.sig").strip()
        check_key(signature, file.name)
        repo = os.environ["GITHUB_REPOSITORY"]
        url = f"https://github.com/{repo}/releases/download/{tag}/{publish(file, name)}"
        publish(f"{file}.sig", f"{name}.sig")
        for key in targets:
            entries[key] = {"signature": signature, "url": url, "format": kind}
    date = datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ")
    latest = {"version": number, "notes": f"Lume Player {tag}", "pub_date": date, "platforms": entries}
    (out / "latest.json").write_text(json.dumps(latest, indent=2), encoding="utf-8")
    sums = [f"{hashlib.sha256(f.read_bytes()).hexdigest()}  {f.name}\n" for f in sorted(out.iterdir())]
    (out / "SHA256SUMS.txt").write_text("".join(sums), encoding="utf-8", newline="\n")


if __name__ == "__main__":
    command, *args = sys.argv[1:]
    if command == "matrix":
        matrix()
        sys.exit()
    if command == "key":
        check_key(read(args[0]), args[0])
    else:
        {"check": check, "bundle": bundle}[command](*args)
    print(f"{command}: correcto")
