#!/usr/bin/env bash
# Compila libmpv-2.dll sin código GPL. Se ejecuta en la imagen de .github/workflows/libmpv.yml.
#
#   packaging/libmpv/build.sh <carpeta de trabajo> <carpeta de salida>
#
# Usa el script oficial de mpv 0.42.0 con las versiones de la DLL oficial, salvo dos cambios:
#   - Sin libzvbi (teletexto): tiene archivos solo GPL 2, incompatibles con la LGPL 3 de FFmpeg.
#   - Borra de la imagen las bibliotecas GPL, para que nada pueda enlazarlas sin querer.
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
work=$1 out=$2
mkdir -p "$work" "$out"
work=$(cd "$work" && pwd) out=$(cd "$out" && pwd)
. "$here/versions.sh"
: "${FFBUILD_PREFIX:?falta la imagen de FFmpeg-Builds}"
[[ $VARIANT == lgpl ]] || { echo "La imagen debe ser la variante lgpl" >&2; exit 1; }

# Deja en <carpeta> justo el commit pedido.
fetch() {
    git init -q "$3"
    git -C "$3" fetch -q --depth=1 "$1" "$2"
    git -C "$3" checkout -q FETCH_HEAD
    git -C "$3" submodule update -q --init --recursive --depth=1
}

cd "$work"
fetch "$MPV_REPO" "$MPV_COMMIT" mpv
fetch "$FFMPEG_REPO" "$FFMPEG_COMMIT" mpv/ffmpeg
fetch "$LUAJIT_REPO" "$LUAJIT_COMMIT" mpv/LuaJIT
fetch "$LIBSIXEL_REPO" "$LIBSIXEL_COMMIT" mpv/libsixel
fetch "$LIBARCHIVE_REPO" "$LIBARCHIVE_COMMIT" mpv/libarchive
fetch "$UCHARDET_REPO" "$UCHARDET_COMMIT" mpv/uchardet
fetch "$SUBRANDR_REPO" "$SUBRANDR_COMMIT" mpv/subrandr
cd mpv

# Bibliotecas GPL de la imagen: libzvbi, FFTW y los complementos GPL 3 de Little CMS.
lib=$FFBUILD_PREFIX/lib
rm -fv "$lib"/libzvbi*.a "$lib"/pkgconfig/zvbi*.pc "$lib"/libfftw3*.a "$lib"/pkgconfig/fftw3*.pc \
       "$lib"/liblcms2_{fast_float,threaded}.a
sed -i -E 's/-llcms2_(fast_float|threaded)//g' "$lib/pkgconfig/lcms2.pc"

# El código ya está descargado: el script oficial no debe clonar otras versiones.
change() {
    grep -qE -- "$2" "$1" || { echo "$1 ya no contiene: $2" >&2; exit 1; }
    sed -i -E "s~$2~$3~" "$1"
}
script=ci/build-mingw64-full.sh
change "$script" '^\$gitclone .*(FFmpeg|LuaJIT|libsixel|libarchive|uchardet)\.git.*$' ':'
if grep -n '^\$gitclone' "$script"; then echo "Queda algo sin fijar" >&2; exit 1; fi
change ci/build-common.sh '^ *git clone .*subrandr\.git$' '    :'
change "$script" '--disable-\{librav1e,librsvg,openal\}' '--disable-{librav1e,librsvg,openal,libzvbi}'

# meson prueba con Wine los programas que compila; el HOME de Actions es de otro usuario.
export WINEPREFIX=$work/wine
# Sin esto, mpv se presentaría como «0.42.0-dev-dirty»: el código es el de la etiqueta, solo cambian esos dos scripts.
git tag v0.42.0
git update-index --assume-unchanged "$script" ci/build-common.sh
[[ $(git describe --tags --dirty) == v0.42.0 ]]

bash "$script"

# La DLL de build/ conserva los símbolos: con ellos se ve qué código lleva de verdad.
symbols=$work/symbols.txt
"${FFBUILD_CROSS_PREFIX}nm" build/libmpv-2.dll | awk '{print $NF}' | sort -u > "$symbols"
for known in avcodec_version cmsCreateTransform mpv_create; do
    grep -qx "$known" "$symbols" || { echo "Sin símbolos no se puede comprobar: falta $known" >&2; exit 1; }
done
# FFmpeg tiene su propio xvid_idct_*, con licencia LGPL: solo cuenta la API de la biblioteca Xvid.
gpl='^_?(vbi_|cmsFastFloatExtensions|cmsThreadedExtensions|fftwf?_|x26[45]_|xvid_(global|decore|encore|plugin)|rubberband_|vsTransform|dvdnav_|dvdcss_|DVDOpen|davs2_|xavs2_|f0r_|cdio_|smbc_|postproc_|pp_postprocess)'
if grep -E "$gpl" "$symbols"; then echo "::error::La DLL contiene código GPL"; exit 1; fi
grep -q '^#define CONFIG_GPL 0' ffmpeg/config.h
grep -q '^#define CONFIG_NONFREE 0' ffmpeg/config.h
grep -q '^#define CONFIG_LIBZVBI 0' ffmpeg/config.h
grep -q '^#define FFMPEG_LICENSE "LGPL version 3 or later"' ffmpeg/config.h

cp artifact-libmpv/libmpv-2.dll "$out/"
{
    echo "libmpv-2.dll para Lume Player: mpv 0.42.0 sin libzvbi"
    echo "Receta: https://github.com/${GITHUB_REPOSITORY:-DennisRom001/LumePlayer}/tree/${GITHUB_SHA:-main}/packaging/libmpv"
    echo "Imagen: ${IMAGE:-desconocida}"
    echo
    grep -E '^[A-Z_]+=' "$here/versions.sh"
    echo
    echo "FFmpeg: $(sed -n 's/^#define FFMPEG_CONFIGURATION //p' ffmpeg/config.h)"
    echo
    echo "Bibliotecas de la imagen (pkg-config):"
    pkg-config --list-all | cut -d' ' -f1 | sort | while read -r name; do
        echo "  $name $(pkg-config --modversion "$name")"
    done
    echo "  mujs $(ls -d subprojects/mujs-*/ | grep -oE '[0-9.]+[0-9]' | head -1)"
} > "$out/BUILD-INFO.txt"
python3 "$here/licenses.py" "$work" "$out"
