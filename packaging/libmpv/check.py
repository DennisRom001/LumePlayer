"""Prueba una libmpv-2.dll con un video, sin ventana ni sonido. Usa las opciones de seguridad de la app.

python packaging/libmpv/check.py <libmpv-2.dll> [video]

Sin video usa tests/clip.mkv. Comprueba la licencia, que no lleve libzvbi, las pistas de
video, audio y subtítulos, y que la reproducción llegue al final de los primeros segundos.
"""

import ctypes
import json
import os
import pathlib
import sys
import time

ROOT = pathlib.Path(__file__).resolve().parents[2]


def main(dll, video=ROOT / "tests/clip.mkv"):
    dll, video = pathlib.Path(dll).resolve(), pathlib.Path(video).resolve()
    code = dll.read_bytes()
    bad = [s for s in (b"libzvbi_teletextdec", b"zvbi 0.", b"--enable-gpl", b"--enable-nonfree", b"-Dgpl=true") if s in code]
    assert not bad, f"No debería contener {bad}"
    assert b"libavcodec license: LGPL version 3 or later" in code and b"-Dgpl=false" in code, "licencia inesperada"
    del code

    mpv = ctypes.CDLL(str(dll), winmode=0x100 | 0x800)  # solo su carpeta y System32
    mpv.mpv_create.restype = ctypes.c_void_p
    mpv.mpv_get_property_string.restype = ctypes.c_void_p
    core = ctypes.c_void_p(mpv.mpv_create())

    def text(value):
        return str(value).encode()

    def get(name):
        found = mpv.mpv_get_property_string(core, text(name))
        if not found:
            return None
        value = ctypes.string_at(found).decode("utf-8", "replace")
        mpv.mpv_free(ctypes.c_void_p(found))
        return value

    options = {
        "config": "no", "load-scripts": "no", "ytdl": "no", "access-references": "no",
        "demuxer-lavf-o": "protocol_whitelist=file", "hwdec": "d3d11va-copy",
        "vo": "null", "ao": "null", "sub-auto": "fuzzy", "keep-open": "yes",
    }  # fmt: skip
    for name, value in options.items():
        assert mpv.mpv_set_option_string(core, text(name), text(value)) >= 0, name
    assert mpv.mpv_initialize(core) >= 0
    print("mpv", get("mpv-version"), "· FFmpeg", get("ffmpeg-version"))
    command = (ctypes.c_char_p * 3)(b"loadfile", os.fsencode(video), None)
    assert mpv.mpv_command(core, command) >= 0

    limit = time.time() + 30
    while time.time() < limit and (float(get("time-pos") or 0) < 2 and get("eof-reached") != "yes"):
        time.sleep(0.1)
    tracks = json.loads(get("track-list") or "[]")
    for track in tracks:
        print(f"  {track['type']}: {track.get('codec')} {track.get('lang', '')}{' (elegida)' if track['selected'] else ''}")
    print(f"  posición {get('time-pos')} de {get('duration')} s · decodificador {get('hwdec-current')} · fotogramas perdidos {get('decoder-frame-drop-count')}")
    kinds = {t["type"] for t in tracks}
    assert "video" in kinds, "sin video"
    assert float(get("time-pos") or 0) > 0, "no avanza"
    assert (get("video-params/w") or "0") != "0", "no decodifica el video"
    if "audio" in kinds:
        assert get("audio-params/samplerate"), "no decodifica el audio"
    mpv.mpv_terminate_destroy(core)
    print("libmpv: correcto")


if __name__ == "__main__":
    main(*sys.argv[1:])
