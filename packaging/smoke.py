"""Prueba los instaladores de target/packager en una máquina desechable de GitHub Actions.

Instala esta versión, abre un video con ella, hace que se actualice sola desde un servidor
local y la desinstala. No ejecutar en un equipo con Lume Player: usa la instalación real.
"""

import functools
import hashlib
import http.server
import json
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile
import threading
import time

ROOT = pathlib.Path(__file__).resolve().parent.parent
PACKAGES = ROOT / "target" / "packager"
KEY = ROOT / "target" / "prueba.key"
SHOTS = ROOT / "target" / "smoke"
WORK = pathlib.Path(tempfile.mkdtemp())
VERSION = re.search(r'^version = "([^"]+)"', (ROOT / "Cargo.toml").read_text("utf-8"), re.M)[1]
PORT = 47811


def run(*command, ok=True, timeout=300, **options):
    command = [str(c) for c in command]
    print("$", *command, flush=True)
    done = subprocess.run(command, capture_output=True, text=True, errors="replace", timeout=timeout, **options)
    if ok and done.returncode:
        raise SystemExit(f"código {done.returncode}\n{done.stdout}\n{done.stderr}")
    return done.stdout.strip()


def wait(what, test, seconds=40):
    limit = time.time() + seconds
    while time.time() < limit:
        value = test()
        if value:
            print("  bien:", what, flush=True)
            return value
        time.sleep(0.5)
    shot("fallo")
    raise SystemExit(f"FALLO: {what}")


def licenses(folder):
    """Los textos que piden las licencias de lo que se instala, completos."""
    expected = {
        "LICENSE.txt": "MIT License",
        "THIRD_PARTY_NOTICES.md": "# Third-party notices",
        "libmpv-LICENSE.txt": "Version 2.1, February 1999",
        "licenses/LGPL-3.0.txt": "GNU LESSER GENERAL PUBLIC LICENSE",
        "licenses/GPL-3.0.txt": "END OF TERMS AND CONDITIONS",
        "licenses/GCC-exception-3.1.txt": "GCC RUNTIME LIBRARY EXCEPTION",
        "licenses/libmpv-components.txt": "FFmpeg/FFmpeg",
        "licenses/Inter-OFL.txt": "SIL OPEN FONT LICENSE",
        "licenses/Lucide.txt": "Cole Bemis",
        "licenses/rust-crates.txt": "iced_core",
    }
    for name, text in expected.items():
        file = pathlib.Path(folder) / name
        assert file.exists() and text in file.read_text("utf-8"), f"falta la licencia {name}"
    print("  bien: textos de licencia", flush=True)


def package(suffix):
    found = [f for f in PACKAGES.iterdir() if f.name.endswith(suffix)]
    assert len(found) == 1, (suffix, found)
    return found[0]


def digest(file):
    return hashlib.sha256(pathlib.Path(file).read_bytes()).hexdigest()


def shot(name):
    SHOTS.mkdir(parents=True, exist_ok=True)
    file = SHOTS / f"{sys.platform}-{name}.png"
    if sys.platform == "win32":
        code = (
            "Add-Type -AssemblyName System.Drawing,System.Windows.Forms;"
            "$s=[Windows.Forms.Screen]::PrimaryScreen.Bounds;"
            "$b=New-Object Drawing.Bitmap $s.Width,$s.Height;"
            "[Drawing.Graphics]::FromImage($b).CopyFromScreen(0,0,0,0,$b.Size);"
            f"$b.Save('{file}')"
        )
        run("powershell", "-NoProfile", "-Command", code, ok=False)
    elif sys.platform == "darwin":
        run("screencapture", "-x", file, ok=False)
    else:
        run("import", "-window", "root", file, ok=False)


def video(name):
    file = WORK / name
    shutil.copyfile(ROOT / "tests/clip.mkv", file)
    return file.resolve()


def self_update(target, kind, file, folder, env=None):
    """La versión de prueba (0.0.9) se actualiza a la de este commit."""
    served = WORK / "servidor"
    served.mkdir(exist_ok=True)
    copy = served / f"nueva{file.suffix}"
    shutil.copyfile(file, copy)
    run("cargo-packager", "signer", "sign", "--private-key", KEY.read_text(), "--password", "prueba", copy)
    entry = {"signature": pathlib.Path(f"{copy}.sig").read_text().strip(), "url": f"http://127.0.0.1:{PORT}/{copy.name}", "format": kind}
    (served / "latest.json").write_text(json.dumps({"version": VERSION, "platforms": {target: entry}}))
    exe = "update_lab.exe" if sys.platform == "win32" else "update_lab"
    lab = folder / exe
    shutil.copy2(ROOT / "target" / "debug" / "examples" / exe, lab)
    print(run(lab, "--install", env={**os.environ, **(env or {})}))
    return lab


def serve():
    folder = WORK / "servidor"
    folder.mkdir(exist_ok=True)
    handler = functools.partial(http.server.SimpleHTTPRequestHandler, directory=folder)
    server = http.server.ThreadingHTTPServer(("127.0.0.1", PORT), handler)
    threading.Thread(target=server.serve_forever, daemon=True).start()


def windows():
    import winreg

    folder = pathlib.Path(os.environ["LOCALAPPDATA"]) / "Lume Player"
    exe = folder / "lume-player.exe"
    menu = pathlib.Path(os.environ["APPDATA"]) / "Microsoft/Windows/Start Menu/Programs"
    user, machine = winreg.HKEY_CURRENT_USER, winreg.HKEY_LOCAL_MACHINE
    mkv = r"Software\Classes\.mkv"

    def value(root, path, name=""):
        try:
            with winreg.OpenKey(root, path) as key:
                return winreg.QueryValueEx(key, name)[0]
        except OSError:
            return None

    def installed():
        found = []
        for root in (user, machine):
            base = r"Software\Microsoft\Windows\CurrentVersion\Uninstall"
            with winreg.OpenKey(root, base) as key:
                for i in range(winreg.QueryInfoKey(key)[0]):
                    sub = f"{base}\\{winreg.EnumKey(key, i)}"
                    if value(root, sub, "DisplayName") == "Lume Player":
                        found.append(value(root, sub, "DisplayVersion"))
        return found

    def tasks():
        return run("tasklist", "/V", "/FO", "CSV", "/FI", "IMAGENAME eq lume-player.exe", ok=False)

    def running():
        return "lume-player.exe" in tasks()

    def close():
        run("taskkill", "/IM", "lume-player.exe", ok=False)
        wait("la ventana se cierra sola", lambda: not running(), 15)

    print("== EXE: instalar y abrir")
    winreg.SetValue(user, mkv, winreg.REG_SZ, "Otro.Programa")
    run(package("-setup.exe"), "/S", "/NS")
    wait("instalada", lambda: installed() == [VERSION] and exe.exists())
    licenses(folder)
    assert value(user, mkv) == "Otro.Programa", "no debe quitarle los MKV a otro programa"
    assert value(user, mkv + r"\OpenWithProgids", "LumePlayer.MKV") == "", "falta en «Abrir con»"
    clip = video("video de prueba.mkv")
    subprocess.Popen([str(exe), str(clip)])
    wait("abre el video", lambda: clip.name in tasks())
    time.sleep(3)
    shot("exe")
    close()

    print("== EXE: se actualiza sola")
    key = winreg.CreateKey(user, r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Lume Player")
    winreg.SetValueEx(key, "DisplayVersion", 0, winreg.REG_SZ, "0.0.9")
    # Otra libmpv, y en uso por una ventana abierta: el instalador tiene que cerrarla y reemplazarla.
    dll = folder / "libmpv-2.dll"
    right = digest(ROOT / "native/windows-x86_64/libmpv-2.dll")
    assert digest(dll) == right
    with dll.open("ab") as file:
        file.write(b"vieja")
    links = list(menu.rglob("Lume Player.lnk"))
    assert links, "falta el acceso directo del menú Inicio"
    for link in links:
        link.unlink()
    subprocess.Popen([str(exe), str(clip)])
    wait("la versión anterior está abierta", lambda: clip.name in tasks())
    lab = self_update("windows-x86_64-nsis", "nsis", package("-setup.exe"), folder)
    wait("instalada desde la propia app", lambda: installed() == [VERSION], 90)
    wait("se vuelve a abrir", running)
    assert digest(dll) == right, "libmpv no es la de esta versión"
    assert not list(menu.rglob("Lume Player.lnk")), "no debe recrear accesos directos borrados"
    close()
    lab.unlink()

    print("== EXE: desinstalar")
    run(folder / "uninstall.exe", "/S")
    wait("sin restos", lambda: not folder.exists() and not installed())
    assert value(user, mkv) == "Otro.Programa"
    assert value(user, mkv + r"\OpenWithProgids", "LumePlayer.MKV") is None
    assert value(user, r"Software\Classes\LumePlayer.MKV") is None

    print("== MSI")
    log = WORK / "msi.log"
    run("msiexec", "/i", package(".msi"), "/passive", "/promptrestart", "AUTOLAUNCHAPP=True", "/l*v", log)
    wait("instalada", lambda: installed() == [VERSION])
    wait("se abre sola", running)
    assert value(machine, mkv + r"\OpenWithProgids", "LumePlayer.MKV") == "", "falta en «Abrir con»"
    licenses(pathlib.Path(os.environ["ProgramFiles"]) / "Lume Player")
    shot("msi")
    close()
    run("msiexec", "/x", package(".msi"), "/qn", "/norestart")
    wait("desinstalada", lambda: not installed())


def macos():
    app = pathlib.Path("/Applications/Lume Player.app")
    exe = app / "Contents/MacOS/lume-player"

    def running():
        return bool(run("pgrep", "-x", "lume-player", ok=False))

    def plist(name):
        return run("defaults", "read", app / "Contents/Info", name)

    def close():
        run("osascript", "-e", 'tell application "Lume Player" to quit', ok=False)
        wait("Salir cierra la app", lambda: not running(), 15)

    print("== DMG: instalar y abrir")
    point = WORK / "imagen"
    run("hdiutil", "attach", package(".dmg"), "-nobrowse", "-readonly", "-mountpoint", point)
    run("cp", "-R", point / "Lume Player.app", app)
    run("hdiutil", "detach", point)
    assert plist("CFBundleShortVersionString") == VERSION
    run("codesign", "--verify", "--deep", "--strict", app)
    archs = run("lipo", "-archs", exe).split()
    assert sorted(archs) == ["arm64", "x86_64"], archs
    run("open", "-a", app, video("video de prueba.mkv"))
    wait("se abre", running)
    time.sleep(3)
    shot("dmg")
    close()

    print("== app: se actualiza sola")
    run("plutil", "-replace", "CFBundleShortVersionString", "-string", "0.0.9", app / "Contents/Info.plist")
    arch = "aarch64" if os.uname().machine == "arm64" else "x86_64"
    self_update(f"darwin-{arch}-app", "app", package(".app.tar.gz"), app / "Contents/MacOS")
    assert plist("CFBundleShortVersionString") == VERSION
    run("codesign", "--verify", "--deep", "--strict", app)
    run("open", app)
    wait("la versión nueva se abre", running)
    close()


def linux():
    def stop(process):
        process.terminate()
        process.wait(10)

    def titles():
        return run("xwininfo", "-root", "-tree", ok=False)

    print("== DEB")
    env = {**os.environ, "DEBIAN_FRONTEND": "noninteractive"}
    retry = ["-o", "Acquire::Retries=5", "-o", "Acquire::http::Timeout=30"]
    run("sudo", "-E", "apt-get", *retry, "install", "-y", package(".deb"), env=env, timeout=1200)
    assert run("dpkg-query", "-W", "-f", "${Version}", "lume-player") == VERSION
    entry = pathlib.Path("/usr/share/applications/lume-player.desktop")
    print(entry.read_text())
    run("desktop-file-validate", entry)
    assert re.search("%[fFuU]", entry.read_text()) and "video/x-matroska" in entry.read_text()
    missing = [l for l in run("ldd", "/usr/bin/lume-player").splitlines() if "not found" in l]
    assert not missing, missing
    clip = video("prueba-deb.mkv")
    process = subprocess.Popen(["lume-player", clip.name], cwd=WORK)
    wait("abre un video con ruta relativa", lambda: clip.name in titles())
    time.sleep(3)
    shot("deb")
    stop(process)
    run("sudo", "apt-get", "remove", "-y", "lume-player")
    assert not pathlib.Path("/usr/bin/lume-player").exists()

    print("== AppImage")
    image = WORK / "LumePlayer.AppImage"
    shutil.copyfile(package(".AppImage"), image)
    image.chmod(0o755)
    clip = video("prueba-appimage.mkv")
    process = subprocess.Popen([str(image), clip.name], cwd=WORK)
    wait("abre un video con ruta relativa", lambda: clip.name in titles())
    time.sleep(2)
    shot("appimage")
    stop(process)
    run("pkill", "-x", "lume-player", ok=False)

    print("== AppImage: se actualiza sola")
    image.write_bytes(b"version anterior")
    lab = self_update("linux-x86_64-appimage", "appimage", package(".AppImage"), WORK, {"APPIMAGE": str(image)})
    assert image.read_bytes() == package(".AppImage").read_bytes()
    assert os.access(image, os.X_OK)
    lab.unlink()


if __name__ == "__main__":
    if os.environ.get("GITHUB_ACTIONS") != "true":
        raise SystemExit("Solo para GitHub Actions: instala y desinstala Lume Player de verdad.")
    shutil.rmtree(SHOTS, ignore_errors=True)
    serve()
    {"win32": windows, "darwin": macos, "linux": linux}[sys.platform]()
    print("Instaladores: correcto")
