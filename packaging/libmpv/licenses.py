"""Reúne los textos de licencia de lo que lleva libmpv-2.dll, con el código exacto de cada parte.

python packaging/libmpv/licenses.py <carpeta de trabajo de build.sh> <carpeta de salida>

Sin compilar también funciona: descarga lo que falte. Entonces no incluye mujs ni los crates de subrandr.
"""

import concurrent.futures
import pathlib
import re
import subprocess
import sys
import urllib.request

HERE = pathlib.Path(__file__).resolve().parent
NAMES = re.compile(r"(licen[sc]e|copying|copyright|notice|unlicense|patents)([-_.].*)?$", re.I)
# No acaban en la DLL: solo sirven para compilar, build.sh las desactiva o las borra, o son cabeceras.
UNUSED = {
    "fftw3", "zvbi", "libsamplerate", "librsvg", "glib", "cairo", "pango", "pixman", "pcre2", "libffi",
    "rav1e", "openal", "rustdedup", "mingw-std-threads",
}  # fmt: skip
# Textos de programas o pruebas que no se compilan, o de la otra opción cuando hay dos.
IGNORED = {
    "ffmpeg": r"COPYING\.GPLv2",
    "gme": r"license\.gpl2\.txt",
    "libiconv": r"COPYING",
    "libsixel": r"LICENSE\.(images|pngsuite|mesa)",
    "mpv": r"LICENSE\.GPL",
    "xz": r"COPYING\.GPL.*",
    "zstd": r"COPYING",
}
# Licencias que no están en la raíz.
EXTRA = {
    "ffnvcodec": "include/ffnvcodec/nvEncodeAPI.h",  # solo cabeceras: va en cada una
    "ffnvcodec2": "include/ffnvcodec/nvEncodeAPI.h",
    "freetype": "docs/FTL.TXT",
}

RECIPES = r"""
export TARGET=win64 VARIANT=lgpl ADDINS_STR= FFBUILD_PREFIX=/opt/ffbuild
ffbuild_ffver() { echo 99999999; }
cd "$1"
for file in $(find scripts.d -name '*.sh' | sort); do (
    ffbuild_enabled() { return 0; }
    . "./$file" 2>/dev/null
    ffbuild_enabled >/dev/null 2>&1 || exit 0
    name=$(basename "$file" .sh)
    for n in '' 2; do
        repo=SCRIPT_REPO$n commit=SCRIPT_COMMIT$n rev=SCRIPT_REV$n
        [ -z "${!repo}" ] || echo "${name#??-}$n|${!repo}|${!commit:-${!rev}}"
    done
); done
"""


def run(*command, cwd=None, timeout=300):
    done = subprocess.run([str(c) for c in command], cwd=cwd, capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=timeout)
    if done.returncode:
        raise RuntimeError(f"{' '.join(map(str, command[:6]))}: {done.stderr.strip()[-300:]}")
    return done.stdout


def fetch(repo, commit, folder):
    """Solo el commit pedido, sin contenido que no se lea."""
    if (folder / ".listo").exists():
        return folder
    folder.mkdir(parents=True, exist_ok=True)
    if repo.startswith("https://svn"):
        # LAME. El servidor también da por HTTP los archivos de cada revisión.
        for name in ("COPYING", "LICENSE"):
            url = repo.replace("/svn/trunk", f"/svn/!svn/bc/{commit}/trunk")
            with urllib.request.urlopen(f"{url}/{name}", timeout=60) as reply:
                (folder / name).write_bytes(reply.read())
    else:
        if not (folder / ".git").exists():
            run("git", "init", "-q", folder)
        for left in (3, 2, 1, 0):
            try:
                run("git", "fetch", "-q", "--depth=1", "--filter=blob:none", repo, commit, cwd=folder)
                break
            except (RuntimeError, subprocess.TimeoutExpired):
                if not left:
                    raise
        if not run("git", "remote", cwd=folder).strip():
            run("git", "remote", "add", "origin", repo, cwd=folder)
        run("git", "config", "remote.origin.promisor", "true", cwd=folder)
        run("git", "config", "remote.origin.partialclonefilter", "blob:none", cwd=folder)
        run("git", "sparse-checkout", "set", "--cone", cwd=folder)
        run("git", "checkout", "-q", "FETCH_HEAD", cwd=folder)
    (folder / ".listo").touch()
    return folder


def texts(name, folder):
    """Los textos de la raíz, y los de LICENSES/ si existe."""
    ignored = re.compile(IGNORED.get(name, r"(?!)") + r"$|.*\.cfg$", re.I)
    files = [f for f in sorted(folder.iterdir()) if f.is_file() and NAMES.match(f.name) and not ignored.match(f.name)]
    found = [(f.name, f.read_text("utf-8", "replace")) for f in files]
    if name in EXTRA:
        text = run("git", "show", f"HEAD:{EXTRA[name]}", cwd=folder)
        found.append((EXTRA[name], text.split("*/")[0].strip("/* \n") if EXTRA[name].endswith(".h") else text))
    return [(file, text.replace("\r\n", "\n").strip()) for file, text in found]


def submodules(name, folder, cache):
    """Lo que las recetas descargan aparte y también se enlaza."""
    if name == "shaderc":
        deps = (folder / "DEPS").read_text("utf-8")
        for part, repo in (("glslang", "KhronosGroup/glslang"), ("spirv_tools", "KhronosGroup/SPIRV-Tools")):
            commit = re.search(rf"'{part}_revision': '(\w+)'", deps)[1]
            yield f"{name}: {part}", f"https://github.com/{repo}.git", commit
        return
    wanted = {"libjxl": ("third_party/highway", "third_party/skcms"), "libplacebo": ("3rdparty/",), "nghttp3": ("lib/sfparse",)}
    if name not in wanted or not (folder / ".gitmodules").exists():
        return
    listing = run("git", "config", "-f", ".gitmodules", "--get-regexp", r"\.(path|url)$", cwd=folder)
    modules = {}
    for line in listing.splitlines():
        key, value = line.split(" ", 1)
        base, field = key.rsplit(".", 1)
        modules.setdefault(base, {})[field] = value
    for module in modules.values():
        if module["path"].startswith(wanted[name]):
            commit = run("git", "ls-tree", "HEAD", module["path"], cwd=folder).split()[2]
            yield f"{name}: {module['path'].rsplit('/', 1)[-1]}", module["url"], commit


def main(work, out):
    work, out = pathlib.Path(work).resolve(), pathlib.Path(out).resolve()
    cache = work / "licencias"
    out.mkdir(parents=True, exist_ok=True)
    versions = dict(re.findall(r"^([A-Z_]+)=(\S+)", (HERE / "versions.sh").read_text("utf-8"), re.M))
    recipes = cache / "FFmpeg-Builds"
    fetch(versions["RECIPES_REPO"], versions["RECIPES_COMMIT"], recipes)
    run("git", "sparse-checkout", "disable", cwd=recipes)
    parts = [("FFmpeg-Builds (recipes)", versions["RECIPES_REPO"], versions["RECIPES_COMMIT"])]
    for key in ("MPV", "FFMPEG", "LUAJIT", "LIBSIXEL", "LIBARCHIVE", "UCHARDET", "SUBRANDR"):
        parts.append((key.lower(), versions[f"{key}_REPO"], versions[f"{key}_COMMIT"]))
    listing = run("bash", "-c", RECIPES, "recetas", recipes.as_posix())
    rows = [line.split("|") for line in listing.splitlines()]
    if len(rows) < 60 or any(not commit for _, _, commit in rows):
        sys.exit(f"Recetas inesperadas: {rows}")
    known = {name: (repo, commit) for name, repo, commit in rows if name not in UNUSED}
    parts += [(name, *source) for name, source in known.items()]

    def load(part):
        name, repo, commit = part
        folder = fetch(repo, commit, cache / re.sub(r"\W+", "_", f"{name}_{commit[:12]}"))
        return name, repo, commit, texts(name, folder), list(submodules(name, folder, cache))

    with concurrent.futures.ThreadPoolExecutor(8) as pool:
        done = list(pool.map(load, parts))
        done += pool.map(load, [module for *_, modules in done for module in modules])

    # Solo existen después de compilar.
    for folder in sorted((work / "mpv/subprojects").glob("mujs-*")):
        done.append((folder.name, "https://github.com/ccxvii/mujs", folder.name[5:], texts("mujs", folder), []))
    if (work / "mpv/subrandr").exists():
        import json

        meta = json.loads(run("cargo", "metadata", "--format-version=1", "--locked", "--filter-platform", "x86_64-pc-windows-gnu", cwd=work / "mpv/subrandr"))
        for crate in meta["packages"]:
            if crate["source"]:
                folder = pathlib.Path(crate["manifest_path"]).parent
                found = texts(crate["name"], folder) or [("Cargo.toml", f"License: {crate['license']}\nAuthors: {', '.join(crate['authors'])}")]
                done.append((f"subrandr: {crate['name']}", f"https://crates.io/crates/{crate['name']}", crate["version"], found, []))

    lines = [
        "Third-party components of libmpv-2.dll",
        "",
        "mpv and FFmpeg are linked statically with the libraries below. The file as a whole is",
        "under the GNU Lesser General Public License, version 3 or later. Each entry gives the",
        "exact source code used and its license. Some libraries offer a choice of licenses:",
        "Mbed TLS is used under Apache-2.0, GMP under LGPL-3.0, Zstandard under BSD, uchardet",
        "under LGPL-2.1 or later and FreeType under the FreeType License.",
        "",
        "The GCC runtime (libgcc, libstdc++ and libgomp) is also included, under GPL-3.0 with",
        "the GCC Runtime Library Exception 3.1, which allows it in programs under any license.",
        "",
    ]
    empty = []
    for name, repo, commit, found, _ in sorted(done, key=lambda d: d[0].lower()):
        lines += ["=" * 80, name, f"{repo.removesuffix('.git')}  ({commit})", "=" * 80, ""]
        if not found:
            empty.append(name)
        for file, text in found:
            lines += [f"--- {file} ---", "", text, ""]
    if empty:
        sys.exit(f"Sin texto de licencia: {empty}")
    file = out / "libmpv-components.txt"
    file.write_text("\n".join(lines), "utf-8", newline="\n")
    print(f"{file.name}: {len(done)} componentes, {file.stat().st_size // 1024} KB")


if __name__ == "__main__":
    main(*sys.argv[1:])
