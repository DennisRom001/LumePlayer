# Lume Player v0.1.0

[Español](#español) · [English](#english)

## Español

Primera versión de Lume Player, un reproductor de video nativo para Windows escrito en Rust con [iced](https://iced.rs) y [libmpv](https://mpv.io). No usa WebView2, Chromium ni Node.js: es un solo proceso.

- **Reproduce** MP4, MKV, WebM, MOV, AVI, TS, WMV y más, con decodificación por hardware mediante Direct3D 11.
- **Lo esencial:** pistas de audio y subtítulos, velocidad de 0,5x a 2x, pantalla completa y anterior/siguiente en la carpeta.
- **Controles flotantes** que se ocultan solos y suben los subtítulos para no taparlos.
- **Actualizaciones firmadas** desde la barra. Nada se descarga sin que lo pidas.

### Avisos

- Los instaladores no llevan certificado comercial. Si aparece SmartScreen, elige **Más información → Ejecutar de todas formas**. El Control inteligente de aplicaciones puede bloquear la app sin opción de permitirla.
- macOS y Linux están en camino: todavía no hay paquetes para ellos.

Si algo falla, [abre una incidencia](https://github.com/DennisRom001/LumePlayer/issues).

---

## English

First version of Lume Player, a native video player for Windows written in Rust with [iced](https://iced.rs) and [libmpv](https://mpv.io). It does not use WebView2, Chromium or Node.js: it is a single process. The interface is currently in Spanish.

- **Plays** MP4, MKV, WebM, MOV, AVI, TS, WMV and more, with hardware decoding through Direct3D 11.
- **The essentials:** audio and subtitle tracks, 0.5x to 2x speed, full screen, and previous/next in the folder.
- **Floating controls** that hide on their own and move the subtitles up so they are never covered.
- **Signed updates** from the bar. Nothing is downloaded until you ask for it.

### Please note

- The installers have no paid code-signing certificate. If SmartScreen appears, choose **More info → Run anyway**. Smart App Control can block the app with no way to allow it.
- macOS and Linux are on the way: there are no packages for them yet.

If something fails, please [open an issue](https://github.com/DennisRom001/LumePlayer/issues).
