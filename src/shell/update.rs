//! Búsqueda e instalación de versiones nuevas. Solo la consulta al abrir ocurre sin pedirla.

use super::{App, UserEvent};
use crate::{
    platform::update::{self, Update},
    ui::{updates::Phase, Menu},
};
use winit::event_loop::ActiveEventLoop;

pub enum Event {
    Checked {
        silent: bool,
        result: Result<Option<Update>, String>,
    },
    Progress(u8),
    Downloaded(Result<Vec<u8>, String>),
    Installed(Result<(), String>),
}

impl App {
    fn background(&self, work: impl FnOnce(&dyn Fn(Event)) + Send + 'static) {
        let proxy = self.proxy.clone();
        std::thread::spawn(move || {
            work(&|event| {
                let _ = proxy.send_event(UserEvent::Update(event));
            });
        });
    }

    pub(super) fn check_updates(&mut self, silent: bool) {
        if self.model.updates.busy() {
            return;
        }
        self.check_at = None;
        self.model.updates.phase = Phase::Checking;
        self.background(move |send| {
            let result = update::check();
            send(Event::Checked { silent, result });
        });
        self.redraw_overlay();
    }

    pub(super) fn download_update(&mut self) {
        let Some(found) = self.found.clone().filter(|_| !self.model.updates.busy()) else {
            return;
        };
        self.model.updates.phase = Phase::Downloading(None);
        self.background(move |send| {
            let bytes = update::download(&found, |percent| send(Event::Progress(percent)));
            send(Event::Downloaded(bytes));
        });
    }

    pub(super) fn open_releases(&mut self) {
        if let Err(error) = update::open_releases() {
            self.model.updates.phase = Phase::Failed(format!("No se abrió la página: {error}"));
        }
    }

    pub(super) fn update_event(&mut self, events: &ActiveEventLoop, event: Event) {
        match event {
            Event::Checked { silent, result } => {
                // Con la tarjeta abierta, la consulta silenciosa también tiene quien la mire.
                let quiet = silent && self.model.menu != Some(Menu::Updates);
                self.model.updates.phase = match result {
                    Ok(Some(found)) => {
                        self.model.updates.found = Some(found.version.clone());
                        self.found = Some(found);
                        Phase::Idle
                    }
                    _ if quiet => Phase::Idle,
                    Ok(None) => Phase::Latest,
                    Err(error) => Phase::Failed(error),
                };
            }
            Event::Progress(percent) => {
                self.model.updates.phase = Phase::Downloading(Some(percent));
            }
            Event::Downloaded(Ok(bytes)) => {
                let Some(found) = self.found.clone() else {
                    return;
                };
                // Antes de lanzar el instalador, que puede cerrar la app.
                self.save_settings();
                self.model.updates.phase = Phase::Installing;
                self.background(move |send| {
                    send(Event::Installed(update::install(&found, bytes)));
                });
            }
            Event::Downloaded(Err(error)) | Event::Installed(Err(error)) => {
                self.model.updates.phase = Phase::Failed(error);
                self.model.menu = Some(Menu::Updates);
                self.show();
            }
            Event::Installed(Ok(())) => {
                // El instalador abre la versión nueva al terminar.
                return events.exit();
            }
        }
        self.redraw_overlay();
    }
}
