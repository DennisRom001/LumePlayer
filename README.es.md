<div align="center">

<img src="assets/icons/app/256x256.png" alt="Lume Player" width="112" />

# Lume Player

**Un reproductor de video nativo, rápido y minimalista. Disponible para Windows, con macOS y Linux en camino.**

[English](README.md) · **Español**

[![Licencia: MIT](https://img.shields.io/badge/licencia-MIT-2e9e6b.svg)](LICENSE)
[![Plataforma: Windows](https://img.shields.io/badge/plataforma-Windows%20(macOS%20%C2%B7%20Linux%20pronto)-2e9e6b.svg)](#instalación)
[![Hecho con Rust, iced y libmpv](https://img.shields.io/badge/hecho%20con-Rust%20%2B%20iced%20%2B%20libmpv-2e9e6b.svg)](#cómo-funciona)

</div>

<p align="center"><img src="docs/demo.gif" alt="Lume Player: abrir un video, saltar, elegir subtítulos, cambiar la velocidad y pantalla completa" width="720" /></p>

---

Abres un video y se reproduce, con unos controles flotantes que se apartan solos. Lume Player es un único proceso nativo escrito en Rust: [libmpv](https://mpv.io) decodifica y dibuja el video con Direct3D 11, e [iced](https://iced.rs) dibuja solo los controles. No lleva Chromium, WebView2, Node.js ni `wgpu`.

La interfaz está en español.

## Rendimiento

Medido en Windows 11 (Radeon 780M), con la ventana a 1400x870 y la caché de disco caliente.

| Medida | Lume Player |
|---|---|
| Ventana visible | ~124 ms |
| Primer fotograma | ~720 ms |
| Memoria, 1080p / 4K | 157 / 189 MB |
| CPU, 1080p / 4K (% de un núcleo) | 7,9 / 14,3 % |
| GPU, 1080p / 4K | 9,3 / 36,4 % |
| Minimizada, CPU | 2,8 % |
| Minimizada, GPU | 0 % |

Los tiempos de arranque son la mediana de 6 aperturas. El método de captura añade algo de retraso al primer fotograma. Las cifras son de la compilación anterior a añadir el actualizador y cambian en otros equipos.

En disco, el programa ocupa 6,5 MB más `libmpv-2.dll`, que son 126 MB (unos 56 MB comprimida). Los instaladores pesan 45 MB (`.exe`) y 58 MB (`.msi`).

## Funciones

- **Formatos:** MP4, MKV, WebM, MOV, AVI, M4V, MPEG, TS, M2TS, WMV, FLV, OGV y 3GP.
- **Decodificación por hardware** con Direct3D 11, y por software cuando la tarjeta gráfica no admite el formato.
- **Pistas de audio y subtítulos**, incluidos los `.srt` que estén junto al video.
- **Velocidad** de 0,5x a 2x, y video anterior / siguiente de la carpeta.
- **Controles flotantes** que se ocultan solos y suben los subtítulos para no taparlos.
- **Se abre con un botón, arrastrando o desde la línea de comandos.**
- **Recuerda** el volumen y el modo de ventana.
- **Actualizaciones firmadas** desde la propia app.
- **Solo local.** Sin cuenta ni telemetría. No abre direcciones web y rechaza las listas que apuntan a otro sitio. La única conexión es la búsqueda de actualizaciones, y se puede desactivar.

## Instalación

Descarga el archivo de la [última versión](https://github.com/DennisRom001/LumePlayer/releases/latest).

| Sistema | Archivo |
|---|---|
| **Windows 10/11** (x64) | `LumePlayer_x.y.z_x64-setup.exe` o `LumePlayer_x.y.z_x64_en-US.msi` |
| **macOS** y **Linux** | Aún sin publicar ni probar |

Lume Player no lleva un certificado de firma de pago, así que Windows avisa la primera vez. Si aparece SmartScreen, elige **Más información → Ejecutar de todas formas**. Si el **Control inteligente de aplicaciones** está activado, Windows puede bloquear la app sin opción de permitirla.

Cada versión incluye `SHA256SUMS.txt`. Compáralo con `Get-FileHash <archivo>`.

Los instaladores añaden Lume Player a **Abrir con** y no cambian tu reproductor predeterminado.

## Actualizaciones

Lume Player consulta GitHub Releases una vez cada vez que se abre, unos 3 segundos después de iniciar y en segundo plano. Si hay una versión nueva, el botón de actualizaciones de la barra se resalta. Púlsalo o usa la tecla `U` para ver el estado o buscar a mano.

No se descarga nada hasta que pulsas **Descargar e instalar**. Antes de instalar, la app comprueba la firma del archivo con la llave pública que lleva dentro y rechaza lo que esté firmado con otra. Después, el instalador cierra la app, reemplaza a la vez el programa y `libmpv-2.dll`, y la vuelve a abrir. Las copias sin instalador abren la página de descarga.

Para desactivar la búsqueda automática, pulsa `U` y apaga **Buscar al abrir**.

## Atajos de teclado

| Tecla | Acción |
|---|---|
| `Espacio` | Reproducir / pausar |
| `←` `→` | Retroceder / avanzar 5 segundos |
| `↑` `↓` · `M` | Volumen · silenciar |
| `Re Pág` `Av Pág` | Video anterior / siguiente de la carpeta |
| `F` o doble clic | Pantalla completa |
| `Esc` | Cerrar el menú o salir de pantalla completa |
| `Ctrl+O` | Abrir un archivo |
| `U` | Buscar actualizaciones |

## Compilar desde el código

Necesitas Windows 10/11 x64, [Rust](https://rustup.rs/) estable 1.94 o posterior con las herramientas de MSVC, y Python 3.11 o posterior.

```bash
git clone https://github.com/DennisRom001/LumePlayer.git
cd LumePlayer
python packaging/libmpv.py
cargo run --release
```

`packaging/libmpv.py` descarga [libmpv 0.42.0](https://github.com/DennisRom001/LumePlayer/releases/tag/libmpv-0.42.0-lume1) (compilación LGPL), comprueba su SHA-256 con `native/libmpv.toml` y la deja en `native/windows-x86_64/`. Para hacerlo a mano, descarga `libmpv-0.42.0-lume1-windows-x86_64.zip` y copia `libmpv-2.dll` y `libmpv-components.txt` en esa carpeta. Al compilar, la DLL se coloca junto al programa.

Esa DLL se compila aparte con [`packaging/libmpv/build.sh`](packaging/libmpv/build.sh), ejecutando a mano el workflow `libmpv`. Las versiones normales solo la descargan.

| Comando | Qué hace |
|---|---|
| `cargo run --release -- video.mkv` | Abre un video |
| `cargo test` | Ejecuta las pruebas |
| `cargo clippy --all-targets` | Revisa el código |
| `cargo packager --release --formats nsis,wix` | Crea los instaladores en `target/packager/` (necesita `cargo install cargo-packager --version 0.11.8 --locked`) |

Para publicar una versión, cambia el número en `Cargo.toml`, escribe `RELEASE_NOTES.md` y sube una etiqueta igual, como `v0.1.0`. GitHub Actions la compila, prueba, firma y publica. Hacen falta dos secretos en el repositorio, `CARGO_PACKAGER_SIGN_PRIVATE_KEY` y `CARGO_PACKAGER_SIGN_PRIVATE_KEY_PASSWORD`, en **Settings → Secrets and variables → Actions**.

## Cómo funciona

- mpv dibuja directamente en la ventana con Direct3D 11. iced dibuja los controles con la CPU, solo en la franja que ocupan, y la tarjeta gráfica mezcla ambos.
- La app duerme hasta que hay un fotograma o un evento. Minimizada deja de dibujar, y a los 5 segundos también deja de decodificar el video.
- mpv funciona sin scripts, sin configuración externa y con acceso solo a archivos locales.

## Licencia

El código propio de Lume Player tiene [licencia MIT](LICENSE). Incluye estos componentes de terceros:

| Componente | Licencia |
|---|---|
| [libmpv 0.42.0](https://github.com/mpv-player/mpv/releases/tag/v0.42.0) con FFmpeg, como `libmpv-2.dll` separada y reemplazable ([compilación exacta](https://github.com/DennisRom001/LumePlayer/releases/tag/libmpv-0.42.0-lume1)) | LGPL 3.0 o posterior (el código propio de mpv: LGPL 2.1 o posterior) |
| [iced](https://github.com/iced-rs/iced) | MIT |
| Iconos de [Lucide](https://lucide.dev) | ISC, y MIT los que vienen de Feather |
| Tipografía [Inter](https://rsms.me/inter/) | OFL 1.1 |

En [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) están los enlaces al código fuente y todos los detalles (en inglés). Los instaladores incluyen todos los textos de licencia.
