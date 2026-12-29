# Third-party notices

Lume Player's own code is under the MIT License (`LICENSE.txt` in the installers). The components below are distributed with it and keep their own licenses.

The installers place this file next to the program, and the full license texts in its `licenses` folder. The text of the LGPL version 2.1 is in `libmpv-LICENSE.txt`.

## libmpv (`libmpv-2.dll`)

Lume Player loads this library at run time as a separate file. You can replace it with another compatible build of libmpv: close the app and overwrite `libmpv-2.dll` in the installation folder.

| | |
|---|---|
| Version | mpv 0.42.0, commit [`b0841e8`](https://github.com/mpv-player/mpv/tree/b0841e8c4d156b8403dc1876c4cbd9011eb583f3), without changes to its code |
| Binary | [`libmpv-0.42.0-lume1-windows-x86_64.zip`](https://github.com/DennisRom001/LumePlayer/releases/tag/libmpv-0.42.0-lume1). Its SHA-256 is in [`native/libmpv.toml`](https://github.com/DennisRom001/LumePlayer/blob/main/native/libmpv.toml) |
| Build recipe | [`packaging/libmpv/build.sh`](https://github.com/DennisRom001/LumePlayer/blob/main/packaging/libmpv/build.sh), run by the [`libmpv`](https://github.com/DennisRom001/LumePlayer/blob/main/.github/workflows/libmpv.yml) workflow |
| mpv license | LGPL-2.1-or-later (`-Dgpl=false`) |
| FFmpeg license | LGPL-3.0-or-later (`--enable-version3`, without `--enable-gpl` or `--enable-nonfree`) |
| License of the whole file | **LGPL-3.0-or-later** |

The recipe is mpv's official script for its LGPL build, with the same versions of the code and one difference: it leaves out libzvbi (teletext subtitles), because some of its files are GPL-2.0-only.

**Why version 3.** FFmpeg requires it for three libraries: [GMP](https://github.com/BtbN/gmplib) and [aribb24](https://github.com/nkoriyama/aribb24), which are under LGPL-3.0, and [OpenCORE AMR](https://sourceforge.net/projects/opencore-amr/), under Apache-2.0.

**Why there is a copy of the GPL.** No library in this file is used under the plain GPL. The text is included for two reasons: the LGPL version 3 is written as additional permissions on top of the GPL version 3, and the GCC runtime (libgcc, libstdc++ and libgomp) is under GPL-3.0 with the GCC Runtime Library Exception, which allows it in programs under any license.

x264, x265, Xvid, Rubber Band, vid.stab, FFTW, the DVD libraries and the GPL plug-ins of Little CMS are not included. The recipe checks this in the symbols of the finished library.

### Source code

- mpv: <https://github.com/mpv-player/mpv/archive/refs/tags/v0.42.0.tar.gz>
- FFmpeg, commit `baa68e6`: <https://github.com/FFmpeg/FFmpeg/tree/baa68e68b34e2de912eb7e94342cebd2545f05ed>
- LuaJIT, libsixel, libarchive, uchardet and subrandr: the exact commits are in [`packaging/libmpv/versions.sh`](https://github.com/DennisRom001/LumePlayer/blob/main/packaging/libmpv/versions.sh).
- All the other libraries: the [FFmpeg-Builds recipes](https://github.com/FFmpeg-Builds/FFmpeg-Builds/tree/162691525a439dbec17f5d01a8d241f134b7516d/scripts.d) give the repository and commit of each one.

`licenses/libmpv-components.txt`, installed with the app, lists every component with its source code and full license.

## Fonts and icons

| Component | Copyright | License |
|---|---|---|
| [Inter](https://github.com/rsms/inter) | 2016 The Inter Project Authors | OFL-1.1, in `licenses/Inter-OFL.txt` |
| [Lucide](https://github.com/lucide-icons/lucide) | 2026 Lucide Icons and Contributors | ISC, in `licenses/Lucide.txt` |
| [Feather](https://github.com/feathericons/feather), the origin of some Lucide icons | 2013-present Cole Bemis | MIT, in `licenses/Lucide.txt` |

## Rust libraries

The program includes [iced](https://github.com/iced-rs/iced) 0.14 (MIT, Copyright 2019 Héctor Ramón, Iced contributors) and other crates. `Cargo.lock` has their exact versions, and their source code is on [crates.io](https://crates.io).

Nearly all of them are under permissive licenses: MIT, Apache-2.0, BSD, ISC, Zlib, BSL-1.0 or Unicode-3.0. The exception is [option-ext](https://crates.io/crates/option-ext/0.2.0), under MPL-2.0 and used without changes. `self_cell` offers a choice of licenses and is used under Apache-2.0.

`licenses/rust-crates.txt` lists every crate with its version, source and full license. [`packaging/notices.py`](https://github.com/DennisRom001/LumePlayer/blob/main/packaging/notices.py) generates it from `Cargo.lock` each time the installers are built.
