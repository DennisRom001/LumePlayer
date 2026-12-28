//! Ventana y bucle de eventos.
//!
//! El bucle de winit es propio, sin el de iced: así mpv dibuja directamente en la ventana
//! con Direct3D 11 y la app duerme hasta que hay algo que hacer.

mod update;

use crate::{
    core::{
        folder,
        settings::{Screen, Settings},
        text::clean,
        tracks::Kind,
    },
    mpv::{self, player::library_path, Player},
    platform::update::Update,
    render::{Device, Gpu, Overlay, Video},
    ui::{self, theme, updates::Updates, Menu, Message, Model},
};
use iced::{advanced::mouse, Event, Point};
use iced_winit::conversion;
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};
use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    event::{ElementState, MouseButton, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy},
    keyboard::{KeyCode, ModifiersState, PhysicalKey},
    raw_window_handle::{HasWindowHandle, RawWindowHandle},
    window::{Fullscreen, Window, WindowId},
};

const HIDE_AFTER: Duration = Duration::from_millis(2500);
/// Minimizada este tiempo, también se detiene la decodificación del video.
const SUSPEND_AFTER: Duration = Duration::from_secs(5);
/// Para no competir con la apertura del video.
const CHECK_AFTER: Duration = Duration::from_secs(3);
const DOUBLE_CLICK: Duration = Duration::from_millis(400);

enum UserEvent {
    Player(Result<Player, String>),
    Mpv(mpv::Event),
    Folder(PathBuf, Vec<PathBuf>),
    Picked(Option<PathBuf>),
    /// mpv tiene algo nuevo que dibujar.
    Frame,
    Update(update::Event),
}

pub fn run(file: Option<PathBuf>) -> Result<(), Box<dyn std::error::Error>> {
    // Lo lento va en paralelo con la ventana: tarjeta gráfica, fuentes y libmpv.
    let device = std::thread::spawn(Device::new);
    std::thread::spawn(ui::fonts::load);
    let events = EventLoop::<UserEvent>::with_user_event().build()?;
    events.set_control_flow(ControlFlow::Wait);

    let settings = Settings::load(&Settings::path());
    let initial = settings.options();
    let proxy = events.create_proxy();
    std::thread::spawn({
        let proxy = proxy.clone();
        move || {
            let emit = {
                let proxy = proxy.clone();
                move |event| {
                    let _ = proxy.send_event(UserEvent::Mpv(event));
                }
            };
            let _ = proxy.send_event(UserEvent::Player(Player::start(
                &library_path(),
                &initial,
                emit,
            )));
        }
    });

    let mut app = App::new(proxy, file, device, settings);
    events.run_app(&mut app)?;
    app.error.map_or(Ok(()), |e| Err(e.into()))
}

type DeviceThread = std::thread::JoinHandle<windows::core::Result<Device>>;

struct App {
    proxy: EventLoopProxy<UserEvent>,
    pending: Option<PathBuf>,
    model: Model,
    settings: Settings,
    current: Option<PathBuf>,
    files: Vec<PathBuf>,
    picking: bool,
    subtitle_position: u32,
    // Orden de destrucción: primero el contexto de dibujo y después mpv.
    video: Option<Video>,
    player: Option<Player>,
    device: Option<DeviceThread>,
    gpu: Option<Gpu>,
    overlay: Overlay,
    window: Option<Arc<Window>>,
    frame_queued: Arc<AtomicBool>,
    frame_due: bool,
    overlay_dirty: bool,
    visible: bool,
    last_activity: Instant,
    cursor: Option<Point>,
    modifiers: ModifiersState,
    last_click: Option<Instant>,
    /// Cuándo buscar una versión nueva sin que nadie lo pida.
    check_at: Option<Instant>,
    found: Option<Update>,
    minimized_at: Option<Instant>,
    suspended: bool,
    has_audio: bool,
    first_frame: bool,
    error: Option<String>,
}

impl App {
    fn new(
        proxy: EventLoopProxy<UserEvent>,
        file: Option<PathBuf>,
        device: DeviceThread,
        settings: Settings,
    ) -> Self {
        Self {
            proxy,
            pending: file,
            model: Model {
                volume: settings.volume,
                muted: settings.muted,
                updates: Updates::new(settings.check_updates),
                ..Model::default()
            },
            check_at: settings.check_updates.then(|| Instant::now() + CHECK_AFTER),
            found: None,
            settings,
            current: None,
            files: Vec::new(),
            picking: false,
            subtitle_position: 100,
            video: None,
            player: None,
            device: Some(device),
            gpu: None,
            overlay: Overlay::default(),
            window: None,
            frame_queued: Arc::default(),
            frame_due: false,
            overlay_dirty: true,
            visible: true,
            last_activity: Instant::now(),
            cursor: None,
            modifiers: ModifiersState::empty(),
            last_click: None,
            minimized_at: None,
            suspended: false,
            has_audio: false,
            first_frame: false,
            error: None,
        }
    }

    fn redraw(&self) {
        if let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    fn redraw_overlay(&mut self) {
        self.overlay_dirty = true;
        self.fit();
        if self.visible {
            self.redraw();
        }
    }

    fn fit(&mut self) {
        if let Some(window) = &self.window {
            if self.minimized_at.is_none() {
                let scale = window.scale_factor() as f32;
                self.overlay_dirty |=
                    self.overlay
                        .resize(window.inner_size().into(), scale, &self.model);
            }
        }
    }

    fn set(&self, name: &'static str, value: impl ToString) {
        if let Some(player) = &self.player {
            player.set(name, value);
        }
    }

    fn command(&self, args: &[&str]) {
        if let Some(player) = &self.player {
            player.run(args);
        }
    }

    fn open(&mut self, path: &Path) {
        if self.video.is_none() {
            self.pending = Some(path.to_owned());
            return;
        }
        // Ruta absoluta: un nombre como `--opcion` o `http:` no se interpreta.
        let path = std::path::absolute(path).unwrap_or_else(|_| path.to_owned());
        if let (Some(window), Some(name)) = (&self.window, path.file_name()) {
            window.set_title(&format!("{} — Lume Player", clean(&name.to_string_lossy())));
        }
        self.command(&["loadfile", &path.to_string_lossy()]);
        self.set("pause", "no");
        self.model.menu = None;
        self.files.clear();
        self.update_neighbours();
        // En otro hilo: una carpeta de red puede tardar.
        if let Some(dir) = path.parent().map(Path::to_owned) {
            let proxy = self.proxy.clone();
            std::thread::spawn(move || {
                let files = folder::scan(&dir).unwrap_or_default();
                let _ = proxy.send_event(UserEvent::Folder(dir, files));
            });
        }
        self.current = Some(path);
    }

    /// Sube los subtítulos mientras la barra está a la vista, para no taparlos.
    fn place_subtitles(&mut self) {
        let Some(window) = &self.window else { return };
        let height = window.inner_size().height as f32 / window.scale_factor() as f32;
        let shown = self
            .model
            .tracks
            .iter()
            .any(|t| t.kind == Kind::Sub && t.selected);
        let position = if shown && self.visible && height > 0.0 {
            (100.0 - ui::BAR / height * 100.0).max(50.0) as u32
        } else {
            100
        };
        if position != self.subtitle_position {
            self.subtitle_position = position;
            self.set("sub-pos", position);
        }
    }

    fn neighbour(&self, step: isize) -> Option<&Path> {
        folder::neighbour(&self.files, self.current.as_ref()?, step)
    }

    fn update_neighbours(&mut self) {
        self.model.has_previous = self.neighbour(-1).is_some();
        self.model.has_next = self.neighbour(1).is_some();
    }

    fn open_neighbour(&mut self, step: isize) {
        if let Some(path) = self.neighbour(step).map(Path::to_owned) {
            self.open(&path);
        }
    }

    /// Abre el diálogo del sistema en otro hilo: el video sigue mientras tanto.
    fn pick(&mut self) {
        let Some(window) = self.window.as_ref().filter(|_| !self.picking) else {
            return;
        };
        self.picking = true;
        let mut dialog = rfd::FileDialog::new()
            .set_title("Abrir video")
            .add_filter("Videos", &folder::EXTENSIONS)
            .add_filter("Todos los archivos", &["*"])
            .set_parent(window.as_ref());
        if let Some(dir) = self.current.as_ref().and_then(|c| c.parent()) {
            dialog = dialog.set_directory(dir);
        }
        let proxy = self.proxy.clone();
        std::thread::spawn(move || {
            let _ = proxy.send_event(UserEvent::Picked(dialog.pick_file()));
        });
    }

    fn save_settings(&mut self) {
        if let Some(window) = &self.window {
            self.settings.screen = if window.fullscreen().is_some() {
                Screen::Fullscreen
            } else if window.is_maximized() {
                Screen::Maximized
            } else {
                Screen::Window
            };
        }
        self.settings.volume = self.model.volume;
        self.settings.muted = self.model.muted;
        // Sin permiso de escritura, la app funciona igual con los valores iniciales.
        let _ = self.settings.save(&Settings::path());
    }

    /// La ventana y mpv se preparan en paralelo; lo llama el último en terminar.
    fn connect(&mut self) {
        let (Some(player), Some(gpu), None) = (&self.player, &self.gpu, &self.video) else {
            return;
        };
        let (queued, proxy) = (self.frame_queued.clone(), self.proxy.clone());
        let wake = Box::new(move || {
            if !queued.swap(true, Ordering::AcqRel) {
                let _ = proxy.send_event(UserEvent::Frame);
            }
        });
        match Video::new(player, gpu.device_ptr(), wake) {
            Ok(video) => {
                self.video = Some(video);
                if let Some(path) = self.pending.take() {
                    self.open(&path);
                }
            }
            Err(error) => self.fail(error.into()),
        }
    }

    fn fail(&mut self, error: String) {
        self.model.has_file = false;
        self.model.error = Some(error);
        self.show();
        self.redraw_overlay();
    }

    fn act(&mut self, message: Message) {
        match message {
            Message::TogglePause => {
                if self.model.paused && self.ended() {
                    self.command(&["seek", "0", "absolute"]);
                }
                self.set("pause", if self.model.paused { "no" } else { "yes" });
            }
            Message::Skip(seconds) => self.command(&["seek", &seconds.to_string(), "relative"]),
            Message::Seek(to) => {
                self.model.dragging = Some(to);
                self.command(&["seek", &to.to_string(), "absolute+keyframes"]);
            }
            Message::SeekDone => {
                if let Some(to) = self.model.dragging.take() {
                    self.model.position = to;
                    self.command(&["seek", &to.to_string(), "absolute+exact"]);
                }
            }
            Message::ToggleMute => self.set("mute", if self.model.muted { "no" } else { "yes" }),
            Message::Volume(volume) => {
                self.model.volume = volume;
                self.set("volume", volume);
            }
            Message::Open => self.pick(),
            Message::Previous => self.open_neighbour(-1),
            Message::Next => self.open_neighbour(1),
            Message::ToggleMenu(menu) => {
                self.model.menu = if self.model.menu == Some(menu) {
                    None
                } else {
                    Some(menu)
                };
                if self.model.menu == Some(Menu::Updates) && self.found.is_none() {
                    self.check_updates(false);
                }
            }
            Message::CheckUpdates => self.check_updates(false),
            Message::InstallUpdate => self.download_update(),
            Message::OpenReleases => self.open_releases(),
            Message::CheckOnStartup(on) => {
                self.model.updates.on_startup = on;
                self.settings.check_updates = on;
                self.check_at = self.check_at.filter(|_| on);
                self.save_settings();
            }
            Message::Audio(id) => self.set("aid", id),
            Message::Subtitle(id) => self.set("sid", id.map_or("no".into(), |id| id.to_string())),
            Message::Speed(speed) => {
                self.set("speed", speed);
                self.model.menu = None;
            }
            Message::ToggleFullscreen => {
                if let Some(window) = &self.window {
                    let next = window
                        .fullscreen()
                        .is_none()
                        .then_some(Fullscreen::Borderless(None));
                    window.set_fullscreen(next);
                }
            }
        }
        self.redraw_overlay();
    }

    fn ended(&self) -> bool {
        self.model.duration > 0.0 && self.model.position + 0.5 >= self.model.duration
    }

    fn key(&mut self, code: KeyCode, repeat: bool) {
        let message = match code {
            KeyCode::Space if !repeat => Message::TogglePause,
            KeyCode::ArrowLeft => Message::Skip(-5),
            KeyCode::ArrowRight => Message::Skip(5),
            KeyCode::ArrowUp => Message::Volume((self.model.volume + 5.0).min(100.0)),
            KeyCode::ArrowDown => Message::Volume((self.model.volume - 5.0).max(0.0)),
            KeyCode::KeyM if !repeat => Message::ToggleMute,
            KeyCode::KeyF if !repeat => Message::ToggleFullscreen,
            KeyCode::KeyU if !repeat => Message::ToggleMenu(Menu::Updates),
            KeyCode::PageUp if !repeat => Message::Previous,
            KeyCode::PageDown if !repeat => Message::Next,
            KeyCode::Escape if self.model.menu.is_some() => {
                self.model.menu = None;
                return self.redraw_overlay();
            }
            KeyCode::Escape
                if self
                    .window
                    .as_ref()
                    .is_some_and(|w| w.fullscreen().is_some()) =>
            {
                Message::ToggleFullscreen
            }
            _ => return,
        };
        self.show();
        self.act(message);
    }

    /// El cursor, en las coordenadas de la franja de controles.
    fn overlay_cursor(&self) -> Option<Point> {
        let window = self.window.as_ref()?;
        let scale = window.scale_factor() as f32;
        let top = (window.inner_size().height as f32 - self.overlay.size().1 as f32) / scale;
        self.cursor
            .filter(|_| self.visible)
            .map(|p| Point::new(p.x, p.y - top))
    }

    fn over_controls(&self) -> bool {
        self.overlay.interaction != mouse::Interaction::None
    }

    fn show(&mut self) {
        self.last_activity = Instant::now();
        if !self.visible {
            self.visible = true;
            if let Some(window) = &self.window {
                window.set_cursor_visible(true);
            }
            self.place_subtitles();
            self.redraw_overlay();
        }
    }

    fn hide(&mut self) {
        self.visible = false;
        self.overlay.interaction = mouse::Interaction::None;
        if let Some(window) = &self.window {
            window.set_cursor_visible(false);
        }
        self.place_subtitles();
        self.redraw();
    }

    fn can_hide(&self) -> bool {
        self.visible
            && self.model.has_file
            && !self.model.paused
            && self.model.dragging.is_none()
            && self.model.menu.is_none()
            && !self.picking
            && !self.over_controls()
    }

    fn feed(&mut self, event: Event) {
        let mut messages = Vec::new();
        let cursor = self.overlay_cursor();
        let changed = self
            .overlay
            .update(&self.model, &[event], cursor, &mut messages);
        if let Some(window) = &self.window {
            if let Some(icon) = conversion::mouse_interaction(self.overlay.interaction) {
                window.set_cursor(icon);
            }
        }
        if changed {
            self.redraw_overlay();
        }
        for message in messages {
            self.act(message);
        }
    }

    fn set_minimized(&mut self, minimized: bool) {
        match (minimized, self.minimized_at) {
            (true, None) => {
                self.minimized_at = Some(Instant::now());
            }
            (false, Some(_)) => {
                self.minimized_at = None;
                if std::mem::take(&mut self.suspended) {
                    self.set("vid", "auto");
                }
                self.redraw();
            }
            _ => {}
        }
    }

    fn draw(&mut self) {
        if self.minimized_at.is_some() {
            if std::mem::take(&mut self.frame_due) {
                if let Some(video) = &mut self.video {
                    video.skip();
                }
            }
            return;
        }
        // Puede fallar al cambiar de tarjeta gráfica; se repite en el siguiente fotograma.
        let _ = self.try_draw();
    }

    fn try_draw(&mut self) -> Result<(), Box<dyn std::error::Error>> {
        let cursor = self.overlay_cursor();
        let Some(gpu) = &mut self.gpu else {
            return Ok(());
        };
        let mut new_frame = false;
        if let Some(video) = &mut self.video {
            new_frame = !self.first_frame && self.frame_due && video.has_new_frame();
            if !(self.model.has_file && (self.first_frame || new_frame)) && self.frame_due {
                video.skip();
            }
        }
        match &mut self.video {
            // Antes del primer fotograma no hay nada que dibujar, y prepararlo cuesta tiempo.
            Some(video) if self.model.has_file && (self.first_frame || new_frame) => {
                video.render(gpu.target_ptr()?)
            }
            _ => gpu.clear([theme::BG.r, theme::BG.g, theme::BG.b, 1.0])?,
        }
        self.frame_due = false;
        if self.visible {
            if std::mem::take(&mut self.overlay_dirty) {
                let size = self.overlay.size();
                if let Some(pixels) = self.overlay.draw(&self.model, cursor) {
                    gpu.upload(pixels, size)?;
                }
            }
            gpu.draw_layer()?;
        }
        gpu.present()?;
        self.first_frame |= new_frame;
        Ok(())
    }

    fn create_window(
        &mut self,
        events: &ActiveEventLoop,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let attributes = Window::default_attributes()
            .with_title("Lume Player")
            .with_inner_size(LogicalSize::new(1100.0, 660.0))
            .with_min_inner_size(LogicalSize::new(560.0, 320.0))
            .with_theme(Some(winit::window::Theme::Dark))
            .with_maximized(self.settings.screen == Screen::Maximized)
            .with_fullscreen(
                (self.settings.screen == Screen::Fullscreen)
                    .then_some(Fullscreen::Borderless(None)),
            )
            .with_visible(false);
        #[cfg(windows)]
        let attributes = {
            use winit::platform::windows::{IconExtWindows, WindowAttributesExtWindows};
            // El icono del ejecutable; ver build.rs.
            let icon = winit::window::Icon::from_resource(1, None).ok();
            attributes
                .with_window_icon(icon.clone())
                .with_taskbar_icon(icon)
        };
        let window = Arc::new(events.create_window(attributes)?);
        let RawWindowHandle::Win32(handle) = window.window_handle()?.as_raw() else {
            return Err("ventana no compatible".into());
        };
        let size = window.inner_size().into();
        let device = self
            .device
            .take()
            .ok_or("sin dispositivo")?
            .join()
            .map_err(|_| "Direct3D falló")??;
        self.gpu = Some(Gpu::new(device, handle.hwnd.get(), size)?);
        self.window = Some(window.clone());
        self.fit();
        // El primer dibujo va antes de mostrarla: así no parpadea en blanco.
        self.draw();
        window.set_visible(true);
        Ok(())
    }
}

impl ApplicationHandler<UserEvent> for App {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.window.is_none() {
            if let Err(error) = self.create_window(events) {
                self.error = Some(error.to_string());
                events.exit();
                return;
            }
            self.connect();
        }
    }

    fn user_event(&mut self, events: &ActiveEventLoop, event: UserEvent) {
        match event {
            UserEvent::Player(Ok(player)) => {
                self.player = Some(player);
                self.connect();
            }
            UserEvent::Player(Err(error)) => {
                self.fail(format!("No se pudo cargar el motor de video: {error}"))
            }
            UserEvent::Frame => {
                self.frame_queued.store(false, Ordering::Release);
                if self.video.as_mut().is_some_and(Video::update) {
                    self.frame_due = true;
                    // Una ventana minimizada no recibe RedrawRequested.
                    if self.minimized_at.is_some() {
                        self.draw();
                    } else {
                        self.redraw();
                    }
                }
            }
            // Una carpeta lenta puede responder cuando ya se abrió otra.
            UserEvent::Folder(dir, _)
                if self.current.as_deref().and_then(Path::parent) != Some(dir.as_path()) => {}
            UserEvent::Folder(_, files) => {
                self.files = files;
                self.update_neighbours();
                self.redraw_overlay();
            }
            UserEvent::Picked(path) => {
                self.picking = false;
                self.show();
                if let Some(path) = path {
                    self.open(&path);
                }
            }
            UserEvent::Update(event) => self.update_event(events, event),
            UserEvent::Mpv(event) => {
                match event {
                    mpv::Event::Loaded => {
                        self.model.has_file = true;
                        self.model.error = None;
                        self.first_frame = false;
                        self.last_activity = Instant::now();
                    }
                    mpv::Event::FileError(_) => {
                        let name = self
                            .current
                            .as_ref()
                            .and_then(|c| c.file_name())
                            .unwrap_or_default();
                        let name = clean(&name.to_string_lossy());
                        return self.fail(format!(
                            "No se pudo abrir «{name}». Puede estar dañado o no ser un video."
                        ));
                    }
                    mpv::Event::Pause(paused) => {
                        self.model.paused = paused;
                        self.show();
                    }
                    mpv::Event::Position(position) => self.model.position = position,
                    mpv::Event::Duration(duration) => self.model.duration = duration,
                    mpv::Event::Volume(volume) => self.model.volume = volume,
                    mpv::Event::Mute(muted) => self.model.muted = muted,
                    mpv::Event::HasAudio(has_audio) => self.has_audio = has_audio,
                    mpv::Event::Speed(speed) => self.model.speed = speed,
                    mpv::Event::Tracks(tracks) => {
                        self.model.tracks = tracks;
                        self.place_subtitles();
                    }
                }
                self.redraw_overlay();
            }
        }
    }

    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(window) = self.window.clone() else {
            return;
        };
        let scale = window.scale_factor() as f32;
        match &event {
            WindowEvent::CloseRequested => {
                self.save_settings();
                return events.exit();
            }
            WindowEvent::RedrawRequested => return self.draw(),
            WindowEvent::Resized(size) => {
                self.set_minimized(size.width == 0 || size.height == 0);
                if self.minimized_at.is_none() {
                    let size = (*size).into();
                    if let Some(gpu) = &mut self.gpu {
                        let _ = gpu.resize(size);
                    }
                    self.place_subtitles();
                    self.redraw_overlay();
                    self.redraw();
                }
                return;
            }
            WindowEvent::DroppedFile(path) => return self.open(path),
            WindowEvent::ModifiersChanged(modifiers) => self.modifiers = modifiers.state(),
            WindowEvent::KeyboardInput { event, .. } => {
                if let (ElementState::Pressed, PhysicalKey::Code(code)) =
                    (event.state, event.physical_key)
                {
                    if self.modifiers.is_empty() {
                        self.key(code, event.repeat);
                    } else if self.modifiers == ModifiersState::CONTROL
                        && code == KeyCode::KeyO
                        && !event.repeat
                    {
                        self.act(Message::Open);
                    }
                }
                return;
            }
            WindowEvent::CursorMoved { position, .. } => {
                let position = conversion::cursor_position(*position, scale);
                // Windows repite el aviso aunque el ratón no se mueva.
                if self.cursor == Some(position) {
                    return;
                }
                self.cursor = Some(position);
                self.show();
            }
            WindowEvent::CursorLeft { .. } => self.cursor = None,
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => {
                self.show();
                if !self.over_controls() {
                    // Un clic fuera cierra el menú y nada más.
                    if self.model.menu.take().is_some() {
                        return self.redraw_overlay();
                    }
                    let now = Instant::now();
                    if self
                        .last_click
                        .take()
                        .is_some_and(|last| now - last < DOUBLE_CLICK)
                    {
                        self.act(Message::ToggleFullscreen);
                    } else {
                        self.last_click = Some(now);
                    }
                }
            }
            _ => {}
        }
        if self.visible {
            if let Some(event) = conversion::window_event(event, scale, self.modifiers) {
                self.feed(event);
            }
        }
    }

    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        let now = Instant::now();
        let hide_at = self.can_hide().then(|| self.last_activity + HIDE_AFTER);
        if hide_at.is_some_and(|at| at <= now) {
            self.hide();
        }
        // Sin audio, quitar el video terminaría la reproducción.
        let suspend_at = self
            .minimized_at
            .filter(|_| !self.suspended && self.has_audio && self.model.has_file)
            .map(|at| at + SUSPEND_AFTER);
        if suspend_at.is_some_and(|at| at <= now) {
            self.suspended = true;
            self.set("vid", "no");
        }
        if self.check_at.is_some_and(|at| at <= now) {
            self.check_at = None;
            self.check_updates(true);
        }
        let next = [hide_at, suspend_at, self.check_at]
            .into_iter()
            .flatten()
            .filter(|at| *at > now)
            .min();
        events.set_control_flow(next.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }
}
