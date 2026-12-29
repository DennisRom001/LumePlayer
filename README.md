<div align="center">

<img src="assets/icons/app/256x256.png" alt="Lume Player" width="112" />

# Lume Player

**A fast, minimal, native video player. Available for Windows, with macOS and Linux on the way.**

**English** · [Español](README.es.md)

[![License: MIT](https://img.shields.io/badge/license-MIT-2e9e6b.svg)](LICENSE)
[![Platform: Windows](https://img.shields.io/badge/platform-Windows%20(macOS%20%C2%B7%20Linux%20soon)-2e9e6b.svg)](#installation)
[![Built with Rust, iced and libmpv](https://img.shields.io/badge/built%20with-Rust%20%2B%20iced%20%2B%20libmpv-2e9e6b.svg)](#how-it-works)

</div>

<p align="center"><img src="docs/demo.gif" alt="Lume Player: opening a video, seeking, choosing subtitles, changing the speed and going full screen" width="720" /></p>

---

Open a video and it plays, with floating controls that get out of the way. Lume Player is a single native process written in Rust: [libmpv](https://mpv.io) decodes and draws the video with Direct3D 11, and [iced](https://iced.rs) draws only the controls. There is no Chromium, WebView2, Node.js or `wgpu` inside.

The interface is currently in Spanish.

## Performance

Measured on Windows 11 (Radeon 780M) with a 1400x870 window and a warm disk cache.

| Metric | Lume Player |
|---|---|
| Window visible | ~124 ms |
| First frame | ~720 ms |
| Memory, 1080p / 4K | 157 / 189 MB |
| CPU, 1080p / 4K (% of one core) | 7.9 / 14.3 % |
| GPU, 1080p / 4K | 9.3 / 36.4 % |
| Minimized, CPU | 2.8 % |
| Minimized, GPU | 0 % |

Start-up times are the median of 6 runs. The capture method adds some delay to the first frame. Figures come from the build just before the updater was added and will vary on other hardware.

On disk, the program is 6.5 MB plus `libmpv-2.dll`, which takes 126 MB (about 56 MB compressed). The installers are 45 MB (`.exe`) and 58 MB (`.msi`).

## Features

- **Formats:** MP4, MKV, WebM, MOV, AVI, M4V, MPEG, TS, M2TS, WMV, FLV, OGV and 3GP.
- **Hardware decoding** through Direct3D 11, with software decoding when the graphics card cannot handle the format.
- **Audio and subtitle tracks**, including `.srt` files next to the video.
- **Speed** from 0.5x to 2x, and previous / next video in the folder.
- **Floating controls** that hide on their own and move the subtitles up so they are never covered.
- **Open with a button, by drag and drop or from the command line.**
- **Remembers** the volume and the window mode.
- **Signed updates** from inside the app.
- **Local only.** No account and no telemetry. It does not open web addresses, and playlists that point elsewhere are rejected. The only network request is the update check, which you can turn off.

## Installation

Download the file from the [latest release](https://github.com/DennisRom001/LumePlayer/releases/latest).

| System | File |
|---|---|
| **Windows 10/11** (x64) | `LumePlayer_x.y.z_x64-setup.exe` or `LumePlayer_x.y.z_x64_en-US.msi` |
| **macOS** and **Linux** | Not published yet, and not tested |

Lume Player has no paid code-signing certificate, so Windows warns you the first time. If SmartScreen appears, choose **More info → Run anyway**. If **Smart App Control** is turned on, Windows can block the app with no way to allow it.

Every release includes `SHA256SUMS.txt`. Compare it with `Get-FileHash <file>`.

The installers add Lume Player to **Open with** and leave your default video player as it is.

## Updates

Lume Player checks GitHub Releases once each time it opens, about 3 seconds after starting and in the background. When there is a new version, the update button in the bar lights up. Click it or press `U` to see the status or check by hand.

Nothing is downloaded until you click **Descargar e instalar** (Download and install). Before installing, the app verifies the file's signature against the public key built into it and refuses anything signed with another key. The installer then closes the app, replaces the program and `libmpv-2.dll` together, and opens it again. Copies without an installer open the download page instead.

To turn off the automatic check, press `U` and switch off **Buscar al abrir** (Check on startup).

## Keyboard shortcuts

| Key | Action |
|---|---|
| `Space` | Play / pause |
| `←` `→` | Back / forward 5 seconds |
| `↑` `↓` · `M` | Volume · mute |
| `Page Up` `Page Down` | Previous / next video in the folder |
| `F` or double click | Full screen |
| `Esc` | Close the menu or exit full screen |
| `Ctrl+O` | Open a file |
| `U` | Check for updates |

## Build from source

You need Windows 10/11 x64, stable [Rust](https://rustup.rs/) 1.94 or newer with the MSVC tools, and Python 3.11 or newer.

```bash
git clone https://github.com/DennisRom001/LumePlayer.git
cd LumePlayer
python packaging/libmpv.py
cargo run --release
```

`packaging/libmpv.py` downloads [libmpv 0.42.0](https://github.com/DennisRom001/LumePlayer/releases/tag/libmpv-0.42.0-lume1) (LGPL build), checks its SHA-256 against `native/libmpv.toml` and leaves it in `native/windows-x86_64/`. To do it by hand, download `libmpv-0.42.0-lume1-windows-x86_64.zip` and copy `libmpv-2.dll` and `libmpv-components.txt` to that folder. The build then places the DLL next to the program.

That DLL is built separately with [`packaging/libmpv/build.sh`](packaging/libmpv/build.sh), by running the `libmpv` workflow by hand. Releases only download it.

| Command | What it does |
|---|---|
| `cargo run --release -- video.mkv` | Opens a video |
| `cargo test` | Runs the tests |
| `cargo clippy --all-targets` | Checks the code |
| `cargo packager --release --formats nsis,wix` | Builds the installers in `target/packager/` (needs `cargo install cargo-packager --version 0.11.8 --locked`) |

To release a version, set the number in `Cargo.toml`, write `RELEASE_NOTES.md` and push a matching tag such as `v0.1.0`. GitHub Actions builds, tests, signs and publishes it. This needs two repository secrets, `CARGO_PACKAGER_SIGN_PRIVATE_KEY` and `CARGO_PACKAGER_SIGN_PRIVATE_KEY_PASSWORD`, in **Settings → Secrets and variables → Actions**.

## How it works

- mpv draws straight into the window with Direct3D 11. iced draws the controls with the CPU, only in the strip they occupy, and the graphics card blends both.
- The app sleeps until there is a new frame or an event. When minimized, it stops drawing, and after 5 seconds it stops decoding video as well.
- mpv runs without scripts, without external configuration and with access limited to local files.

## License

Lume Player's own code is under the [MIT License](LICENSE). It includes these third-party components:

| Component | License |
|---|---|
| [libmpv 0.42.0](https://github.com/mpv-player/mpv/releases/tag/v0.42.0) with FFmpeg, as a separate, replaceable `libmpv-2.dll` ([exact build](https://github.com/DennisRom001/LumePlayer/releases/tag/libmpv-0.42.0-lume1)) | LGPL 3.0 or later (mpv's own code: LGPL 2.1 or later) |
| [iced](https://github.com/iced-rs/iced) | MIT |
| [Lucide](https://lucide.dev) icons | ISC, and MIT for those from Feather |
| [Inter](https://rsms.me/inter/) typeface | OFL 1.1 |

See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) for the source code links and the full details. The installers include every license text.
