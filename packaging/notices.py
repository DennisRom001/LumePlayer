"""Prepara en target/licenses los textos de licencia que llevan los instaladores.

Lo ejecuta cargo-packager antes de crearlos (Cargo.toml, before-packaging-command).
Los archivos quedan ya con su nombre final porque el MSI conserva el de origen.
Los textos de los crates salen de Cargo.lock y del código descargado: siempre son los de lo que se compila.
"""

import json
import pathlib
import re
import shutil
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
STAGE = ROOT / "target/licenses"
OUT = STAGE / "licenses/rust-crates.txt"
COPIES = {
    "LICENSE.txt": "LICENSE",
    # Mismo nombre que en la 0.1.0: al actualizar se reemplaza y al desinstalar se borra.
    "libmpv-LICENSE.txt": "packaging/licenses/LGPL-2.1.txt",
    "licenses/LGPL-3.0.txt": "packaging/licenses/LGPL-3.0.txt",
    "licenses/GPL-3.0.txt": "packaging/licenses/GPL-3.0.txt",
    "licenses/GCC-exception-3.1.txt": "packaging/licenses/GCC-exception-3.1.txt",
    "licenses/libmpv-components.txt": "native/windows-x86_64/libmpv-components.txt",
    "licenses/Inter-OFL.txt": "assets/fonts/Inter-OFL.txt",
    "licenses/Lucide.txt": "assets/icons/ui/LICENSE.txt",
}
OWN = ROOT / "packaging/licenses/crates"
TARGET = "x86_64-pc-windows-msvc"
NAMES = re.compile(r"(licen[sc]e|copying|copyright|notice|unlicense)([-_.].*)?$", re.I)


def missing(name):
    """Crates que se publican sin el texto: copia del que está en su repositorio."""
    file = {"iced": "iced", "zune": "zune"}.get(re.split("[_-]", name)[0], name)
    return OWN / f"{file}.txt"


def cargo(*args):
    return subprocess.run(["cargo", *args, "--locked"], cwd=ROOT, check=True, capture_output=True, text=True, encoding="utf-8").stdout


def main():
    # `normal` deja fuera lo que solo sirve para compilar o probar.
    tree = cargo("tree", "--target", TARGET, "-e", "normal", "--prefix", "none", "--format", "{p}")
    used = {tuple(line.split()[:2]) for line in tree.splitlines() if line}
    packages = json.loads(cargo("metadata", "--format-version", "1", "--filter-platform", TARGET))["packages"]
    texts, lines, count = {}, [], 0
    for package in sorted(packages, key=lambda p: (p["name"], p["version"])):
        name, version = package["name"], package["version"]
        if (name, f"v{version}") not in used or not package["source"]:
            continue
        folder = pathlib.Path(package["manifest_path"]).parent
        files = [f for f in sorted(folder.iterdir()) if f.is_file() and NAMES.match(f.name)] or [missing(name)]
        if not files[0].exists():
            sys.exit(f"{name} {version} no trae su licencia: añádela a {OWN.relative_to(ROOT)}")
        numbers = []
        for file in files:
            text = file.read_text("utf-8", "replace").replace("\r\n", "\n").strip()
            numbers.append(texts.setdefault(text, len(texts) + 1))
        count += 1
        lines.append(f"{name} {version}  ({package['license']})\n    https://crates.io/crates/{name}/{version}\n    Texts: {', '.join(map(str, numbers))}")
    std = (OWN / "rust-std.txt").read_text("utf-8").strip()
    lines.insert(0, f"Rust standard library  (MIT OR Apache-2.0)\n    https://github.com/rust-lang/rust\n    Texts: {texts.setdefault(std, len(texts) + 1)}")
    head = "Rust crates included in Lume Player\n\nEach crate lists the numbers of its license texts, which follow the list.\n"
    parts = [head, "\n".join(lines), ""]
    for text, number in texts.items():
        parts += [f"{'=' * 80}\nText {number}\n{'=' * 80}\n", text, ""]
    shutil.rmtree(STAGE, ignore_errors=True)
    OUT.parent.mkdir(parents=True)
    for name, source in COPIES.items():
        shutil.copyfile(ROOT / source, STAGE / name)
    OUT.write_text("\n".join(parts), "utf-8", newline="\n")
    print(f"{OUT.relative_to(ROOT)}: {count} crates, {len(texts)} textos, {OUT.stat().st_size // 1024} KB")


if __name__ == "__main__":
    main()
