//! Núcleo de mpv: un hilo lee los eventos y otro envía las órdenes.
//!
//! El hilo de la ventana dibuja, y mpv prohíbe llamar desde ahí a sus funciones
//! normales (render.h, «Threading»). Por eso todo pasa por un canal.

use super::ffi::{self, Api, Handle};
use crate::core::tracks::{self, Track};
use std::{
    ffi::{c_char, c_int, c_void, CStr, CString},
    path::{Path, PathBuf},
    ptr,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    thread::{self, JoinHandle},
};

const OPTIONS: &[(&str, &str)] = &[
    ("vo", "libmpv"),
    // En Windows no vale `auto`: probaría VA-API, que carga una DLL desde la raíz de la
    // unidad actual (`\opt\ffbuild\bin`), donde cualquiera podría dejar la suya.
    (
        "hwdec",
        if cfg!(windows) {
            "d3d11va,d3d11va-copy"
        } else {
            "auto-safe"
        },
    ),
    // Con 4 (por defecto) un video 4K usa unos 70 MB más.
    ("hwdec-threads", "2"),
    // Memoria acotada: por defecto serían 150 + 50 MiB.
    ("cache", "auto"),
    ("demuxer-max-bytes", "32MiB"),
    ("demuxer-max-back-bytes", "8MiB"),
    ("demuxer-donate-buffer", "no"),
    // El audio marca el ritmo y no se inventan fotogramas.
    // `fast` sin más activa el modo simple de mpv: una sola pasada, la mitad de carga 3D.
    // A cambio, ese modo no usa la caché de shaders y el primer fotograma tarda ~100 ms más.
    ("profile", "fast"),
    ("video-sync", "audio"),
    ("interpolation", "no"),
    ("framedrop", "vo"),
    // mpv no debe bloquear el hilo de la ventana.
    ("video-timing-offset", "0"),
    ("background", "color"),
    ("background-color", "#161715"),
    ("border-background", "color"),
    // Sin configuración externa ni scripts: ni los del usuario ni los de la carpeta del video.
    ("config", "no"),
    ("load-scripts", "no"),
    ("load-stats-overlay", "no"),
    ("load-console", "no"),
    ("load-commands", "no"),
    ("load-select", "no"),
    ("load-positioning", "no"),
    ("load-auto-profiles", "no"),
    ("load-context-menu", "no"),
    ("ytdl", "no"),
    // Solo archivos locales: una lista o un SDP disfrazados de video abrirían la red.
    ("access-references", "no"),
    ("demuxer-lavf-o", "protocol_whitelist=file"),
    ("osc", "no"),
    ("osd-level", "0"),
    ("resume-playback", "no"),
    ("keep-open", "yes"),
    ("audio-client-name", "Lume Player"),
];

#[derive(Debug, Clone)]
pub enum Event {
    Loaded,
    FileError(String),
    Pause(bool),
    Position(f64),
    Duration(f64),
    Volume(f64),
    Mute(bool),
    HasAudio(bool),
    Speed(f64),
    Tracks(Vec<Track>),
}

pub enum Command {
    Run(Vec<String>),
    Set(&'static str, String),
}

/// Puntero al núcleo. La API de mpv admite llamadas desde varios hilos.
#[derive(Clone, Copy)]
struct Core(*mut Handle);
// SAFETY: client.h garantiza que el handle se puede usar desde cualquier hilo.
unsafe impl Send for Core {}

pub struct Player {
    api: &'static Api,
    core: Core,
    commands: Option<mpsc::Sender<Command>>,
    quit: Arc<AtomicBool>,
    threads: Vec<JoinHandle<()>>,
}

pub fn library_path() -> PathBuf {
    let name = if cfg!(windows) {
        "libmpv-2.dll"
    } else if cfg!(target_os = "macos") {
        "../Frameworks/libmpv.2.dylib"
    } else {
        "libmpv.so.2"
    };
    std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(|dir| dir.join(name)))
        .unwrap_or_else(|| name.into())
}

impl Player {
    /// Tarda: se llama fuera del hilo de la ventana.
    pub fn start(
        library: &Path,
        initial: &[(&str, String)],
        emit: impl Fn(Event) + Send + 'static,
    ) -> Result<Self, String> {
        let api = Api::load(library)?;
        // SAFETY: `handle` se comprueba antes de usarlo y vive hasta `Drop`.
        let core = unsafe {
            let handle = (api.create)();
            if handle.is_null() {
                return Err("mpv_create falló".into());
            }
            let initial = initial.iter().map(|(name, value)| (*name, value.as_str()));
            for (name, value) in OPTIONS.iter().copied().chain(initial) {
                let (n, v) = (c(name), c(value));
                let code = (api.set_option_string)(handle, n.as_ptr(), v.as_ptr());
                if code < 0 {
                    // Varias protegen al usuario: sin ellas es mejor no arrancar.
                    let error = message(api, code);
                    (api.terminate_destroy)(handle);
                    return Err(format!("opción {name}: {error}"));
                }
            }
            if let Some(dir) = cache_dir() {
                // mpv no la crea, y sin ella recompilaría los shaders en cada apertura.
                let _ = std::fs::create_dir_all(&dir);
                let (n, v) = (c("gpu-shader-cache-dir"), c(&dir.to_string_lossy()));
                (api.set_option_string)(handle, n.as_ptr(), v.as_ptr());
            }
            let code = (api.initialize)(handle);
            if code < 0 {
                let error = message(api, code);
                (api.terminate_destroy)(handle);
                return Err(error);
            }
            for (name, format) in [
                (c"pause", ffi::FORMAT_FLAG),
                (c"mute", ffi::FORMAT_FLAG),
                (c"time-pos", ffi::FORMAT_DOUBLE),
                (c"duration", ffi::FORMAT_DOUBLE),
                (c"volume", ffi::FORMAT_DOUBLE),
                (c"speed", ffi::FORMAT_DOUBLE),
                (c"track-list", ffi::FORMAT_STRING),
                (c"aid", ffi::FORMAT_STRING),
            ] {
                (api.observe_property)(handle, 0, name.as_ptr(), format);
            }
            Core(handle)
        };

        let quit = Arc::new(AtomicBool::new(false));
        let (commands, inbox) = mpsc::channel();
        let threads = vec![
            spawn("mpv-eventos", {
                let quit = quit.clone();
                move || read_events(api, core, &quit, emit)
            }),
            spawn("mpv-ordenes", move || {
                let core = core;
                while let Ok(command) = inbox.recv() {
                    run(api, core, command);
                }
            }),
        ];
        Ok(Self {
            api,
            core,
            commands: Some(commands),
            quit,
            threads,
        })
    }

    pub fn api(&self) -> &'static Api {
        self.api
    }

    pub fn handle(&self) -> *mut Handle {
        self.core.0
    }

    pub fn send(&self, command: Command) {
        if let Some(commands) = &self.commands {
            let _ = commands.send(command);
        }
    }

    pub fn run(&self, args: &[&str]) {
        self.send(Command::Run(args.iter().map(|a| a.to_string()).collect()));
    }

    pub fn set(&self, name: &'static str, value: impl ToString) {
        self.send(Command::Set(name, value.to_string()));
    }
}

/// El contexto de dibujo tiene que estar liberado antes.
impl Drop for Player {
    fn drop(&mut self) {
        self.commands = None;
        self.quit.store(true, Ordering::Release);
        // SAFETY: los hilos terminan antes de destruir el núcleo.
        unsafe {
            (self.api.wakeup)(self.core.0);
            for thread in self.threads.drain(..) {
                let _ = thread.join();
            }
            (self.api.terminate_destroy)(self.core.0);
        }
    }
}

fn spawn(name: &str, work: impl FnOnce() + Send + 'static) -> JoinHandle<()> {
    thread::Builder::new()
        .name(name.into())
        .stack_size(256 * 1024)
        .spawn(work)
        .expect("crear hilo")
}

fn run(api: &Api, core: Core, command: Command) {
    // SAFETY: las cadenas viven hasta que termina la llamada.
    unsafe {
        match command {
            Command::Run(args) => {
                let args: Vec<CString> = args.iter().map(|a| c(a)).collect();
                let mut list: Vec<*const c_char> = args.iter().map(|a| a.as_ptr()).collect();
                list.push(ptr::null());
                (api.command)(core.0, list.as_ptr())
            }
            Command::Set(name, value) => {
                let (name, value) = (c(name), c(&value));
                (api.set_property_string)(core.0, name.as_ptr(), value.as_ptr())
            }
        }
    };
}

fn read_events(api: &Api, core: Core, quit: &AtomicBool, emit: impl Fn(Event)) {
    let mut second = -1;
    while !quit.load(Ordering::Acquire) {
        // SAFETY: el evento es válido hasta la siguiente llamada, en este mismo hilo.
        unsafe {
            let event = &*(api.wait_event)(core.0, -1.0);
            match event.event_id {
                ffi::EVENT_NONE => {}
                ffi::EVENT_SHUTDOWN => return,
                ffi::EVENT_FILE_LOADED => {
                    second = -1;
                    emit(Event::Loaded);
                }
                ffi::EVENT_END_FILE => {
                    let end = &*event.data.cast::<ffi::EventEndFile>();
                    if end.reason == ffi::END_FILE_REASON_ERROR {
                        emit(Event::FileError(message(api, end.error)));
                    }
                }
                ffi::EVENT_PROPERTY_CHANGE => {
                    let property = &*event.data.cast::<ffi::EventProperty>();
                    if let Some(change) = read_property(property) {
                        // mpv avisa en cada fotograma; a la interfaz le basta un aviso por segundo.
                        if let Event::Position(position) = change {
                            if position as i64 == second {
                                continue;
                            }
                            second = position as i64;
                        }
                        emit(change);
                    }
                }
                _ => {}
            }
        }
    }
}

/// SAFETY: `property` tiene que venir de `mpv_wait_event`.
unsafe fn read_property(property: &ffi::EventProperty) -> Option<Event> {
    let name = CStr::from_ptr(property.name).to_bytes();
    let data: *mut c_void = property.data;
    if data.is_null() {
        return None;
    }
    match property.format {
        ffi::FORMAT_FLAG => {
            let on = *data.cast::<c_int>() != 0;
            match name {
                b"pause" => Some(Event::Pause(on)),
                b"mute" => Some(Event::Mute(on)),
                _ => None,
            }
        }
        ffi::FORMAT_DOUBLE => {
            let value = *data.cast::<f64>();
            match name {
                b"time-pos" => Some(Event::Position(seconds(value))),
                b"duration" => Some(Event::Duration(seconds(value))),
                b"volume" => Some(Event::Volume(value)),
                b"speed" => Some(Event::Speed(value)),
                _ => None,
            }
        }
        ffi::FORMAT_STRING => {
            let value = text(*data.cast::<*const c_char>());
            match name {
                b"aid" => Some(Event::HasAudio(value != "no" && value != "auto")),
                b"track-list" => Some(Event::Tracks(tracks::parse(&value))),
                _ => None,
            }
        }
        _ => None,
    }
}

/// El archivo declara su duración; un valor absurdo cerraría la app al dibujar la barra.
fn seconds(value: f64) -> f64 {
    if value.is_finite() {
        value.clamp(0.0, 1e9)
    } else {
        0.0
    }
}

fn cache_dir() -> Option<PathBuf> {
    let base = if cfg!(windows) {
        std::env::var_os("LOCALAPPDATA").map(PathBuf::from)
    } else {
        std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".cache"))
    };
    base.map(|dir| dir.join("app.lumeplayer.desktop").join("shaders"))
}

fn c(value: &str) -> CString {
    CString::new(value.replace('\0', "")).expect("sin ceros")
}

unsafe fn text(value: *const c_char) -> String {
    if value.is_null() {
        String::new()
    } else {
        CStr::from_ptr(value).to_string_lossy().into_owned()
    }
}

fn message(api: &Api, code: c_int) -> String {
    // SAFETY: mpv devuelve una cadena estática.
    unsafe { text((api.error_string)(code)) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    fn library() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("native/windows-x86_64/libmpv-2.dll")
    }

    #[test]
    fn bounds_times() {
        assert_eq!(seconds(12.5), 12.5);
        assert_eq!(seconds(-3.0), 0.0);
        assert_eq!(seconds(1e300), 1e9);
        assert_eq!(seconds(f64::INFINITY), 0.0);
        assert_eq!(seconds(f64::NAN), 0.0);
    }

    #[test]
    #[cfg(windows)]
    fn never_probes_va_api() {
        let hwdec = OPTIONS.iter().find(|(name, _)| *name == "hwdec").unwrap().1;
        assert!(
            hwdec.split(',').all(|m| m.starts_with("d3d11va")),
            "{hwdec}"
        );
    }

    /// Un archivo que apunta a otro sitio se rechaza sin abrir ese sitio.
    #[test]
    #[cfg(windows)]
    fn rejects_files_that_point_elsewhere() {
        let dir = tempfile::tempdir().unwrap();
        let (send, events) = mpsc::channel();
        let player = Player::start(&library(), &[], move |event| {
            let _ = send.send(event);
        })
        .unwrap();
        for (name, text) in [
            ("m3u.mp4", "#EXTM3U\nhttp://127.0.0.1:9/a.mp4\n"),
            (
                "url.mp4",
                "[InternetShortcut]\nURL=http://127.0.0.1:9/a.mp4\n",
            ),
            ("edl.mp4", "# mpv EDL v0\nhttp://127.0.0.1:9/a.mp4\n"),
            (
                "hls.mp4",
                "#EXTM3U\n#EXT-X-TARGETDURATION:5\n#EXTINF:5,\nhttp://127.0.0.1:9/a.ts\n",
            ),
            (
                "sdp.mp4",
                "v=0\r\no=- 0 0 IN IP4 127.0.0.1\r\ns=x\r\nc=IN IP4 127.0.0.1\r\nt=0 0\r\n\
                 m=video 50060 RTP/AVP 96\r\na=rtpmap:96 H264/90000\r\n",
            ),
        ] {
            let path = dir.path().join(name);
            std::fs::write(&path, text).unwrap();
            player.run(&["loadfile", &path.to_string_lossy()]);
            let error = loop {
                match events.recv_timeout(std::time::Duration::from_secs(5)) {
                    Ok(Event::FileError(error)) => break error,
                    Ok(_) => {}
                    Err(_) => panic!("{name}: mpv no lo rechazó"),
                }
            };
            // Si siguiera la dirección, el error sería «loading failed».
            assert_eq!(error, "unrecognized file format", "{name}");
        }
    }

    #[test]
    #[cfg(windows)]
    fn mpv_accepts_every_option() {
        let api = Api::load(&library()).expect("descarga libmpv: ver native/libmpv.toml");
        // SAFETY: el handle se crea y se destruye aquí.
        unsafe {
            let handle = (api.create)();
            assert!(!handle.is_null());
            for (name, value) in OPTIONS {
                let (n, v) = (c(name), c(value));
                let code = (api.set_option_string)(handle, n.as_ptr(), v.as_ptr());
                assert!(code >= 0, "{name}={value}: {}", message(api, code));
            }
            assert!((api.initialize)(handle) >= 0);
            (api.terminate_destroy)(handle);
        }
    }
}
