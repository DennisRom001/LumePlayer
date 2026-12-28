//! iced dibuja por CPU solo la franja de los controles; la GPU la mezcla con el video.

use crate::ui::{self, Message, Model};
use iced::{
    advanced::{clipboard, mouse, renderer::Style},
    window::{self, RedrawRequest},
    Color, Event, Pixels, Point, Rectangle, Size, Theme,
};
use iced_runtime::user_interface::{Cache, State, UserInterface};
use iced_tiny_skia::{graphics::Viewport, Renderer};
use std::time::Instant;

pub struct Overlay {
    renderer: Renderer,
    cache: Cache,
    pixels: Vec<u8>,
    mask: Option<tiny_skia::Mask>,
    size: (u32, u32),
    scale: f32,
    pub interaction: mouse::Interaction,
}

impl Overlay {
    pub fn new() -> Self {
        Self {
            renderer: Renderer::new(ui::fonts::UI, Pixels(13.0)),
            cache: Cache::new(),
            pixels: Vec::new(),
            mask: None,
            size: (0, 0),
            scale: 1.0,
            interaction: mouse::Interaction::default(),
        }
    }

    /// Devuelve si cambió de tamaño.
    pub fn resize(&mut self, window: (u32, u32), scale: f32, model: &Model) -> bool {
        let height =
            ((ui::height(model) * scale).min(window.1 as f32).round() as u32).min(window.1);
        let size = (window.0, height);
        let changed = size != self.size || scale != self.scale;
        if size != self.size {
            self.size = size;
            self.pixels = vec![0; size.0 as usize * size.1 as usize * 4];
            self.mask = tiny_skia::Mask::new(size.0, size.1);
        }
        self.scale = scale;
        changed
    }

    pub fn size(&self) -> (u32, u32) {
        self.size
    }

    fn logical(&self) -> Size {
        Size::new(
            self.size.0 as f32 / self.scale,
            self.size.1 as f32 / self.scale,
        )
    }

    /// Devuelve si hay que volver a dibujar.
    pub fn update(
        &mut self,
        model: &Model,
        events: &[Event],
        cursor: Option<Point>,
        messages: &mut Vec<Message>,
    ) -> bool {
        let bounds = self.logical();
        let mut ui = UserInterface::build(
            ui::view(model, bounds),
            bounds,
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        );
        let (state, _) = ui.update(
            events,
            to_cursor(cursor),
            &mut self.renderer,
            &mut clipboard::Null,
            messages,
        );
        self.cache = ui.into_cache();
        match state {
            State::Outdated => true,
            State::Updated {
                mouse_interaction,
                redraw_request,
                ..
            } => {
                self.interaction = mouse_interaction;
                redraw_request != RedrawRequest::Wait
            }
        }
    }

    /// Píxeles en BGRA.
    pub fn draw(&mut self, model: &Model, cursor: Option<Point>) -> Option<&[u8]> {
        let (width, height) = self.size;
        ui::fonts::load();
        let mask = self.mask.as_mut()?;
        let bounds = Size::new(width as f32 / self.scale, height as f32 / self.scale);
        let theme = Theme::Dark;
        let mut ui = UserInterface::build(
            ui::view(model, bounds),
            bounds,
            std::mem::take(&mut self.cache),
            &mut self.renderer,
        );
        let _ = ui.update(
            &[Event::Window(
                window::Event::RedrawRequested(Instant::now()),
            )],
            to_cursor(cursor),
            &mut self.renderer,
            &mut clipboard::Null,
            &mut Vec::new(),
        );
        ui.draw(
            &mut self.renderer,
            &theme,
            &Style {
                text_color: ui::theme::FG,
            },
            to_cursor(cursor),
        );
        self.cache = ui.into_cache();

        let mut target = tiny_skia::PixmapMut::from_bytes(&mut self.pixels, width, height)?;
        self.renderer.draw(
            &mut target,
            mask,
            &Viewport::with_physical_size(Size::new(width, height), self.scale),
            &[Rectangle::with_size(bounds)],
            Color::TRANSPARENT,
        );
        Some(&self.pixels)
    }
}

impl Default for Overlay {
    fn default() -> Self {
        Self::new()
    }
}

fn to_cursor(position: Option<Point>) -> mouse::Cursor {
    position.map_or(mouse::Cursor::Unavailable, mouse::Cursor::Available)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        core::tracks::{Kind, Track},
        ui::Menu,
    };

    #[test]
    fn draws_extreme_files() {
        let track = |id| Track {
            id,
            kind: Kind::Sub,
            title: Some("x\u{202e}".repeat(50_000)),
            lang: None,
            selected: false,
        };
        for size in [(1100, 660), (560, 320)] {
            let model = Model {
                has_file: true,
                duration: 1e9,
                dragging: Some(8e8),
                menu: Some(Menu::Tracks),
                tracks: (1..400).map(track).collect(),
                ..Model::default()
            };
            let mut overlay = Overlay::new();
            overlay.resize(size, 1.0, &model);
            assert!(overlay.draw(&model, None).is_some());
        }
    }

    /// Un clic en la tarjeta tiene que llegar a sus botones, no cerrarla como si fuera fuera.
    #[test]
    fn the_updates_card_takes_its_clicks() {
        for has_file in [false, true] {
            let mut model = Model {
                has_file,
                menu: Some(Menu::Updates),
                ..Model::default()
            };
            model.updates.found = Some("9.0.0".into());
            model.updates.installs_itself = true;
            let mut overlay = Overlay::new();
            overlay.resize((1100, 660), 1.0, &model);
            overlay.draw(&model, None);
            let height = overlay.size().1 as f32;
            let (x, y) = if has_file {
                (740.0, 134.0)
            } else {
                (850.0, 116.0)
            };
            let cursor = Point::new(x, height - y);
            let mut messages = Vec::new();
            for event in [
                mouse::Event::CursorMoved { position: cursor },
                mouse::Event::ButtonPressed(mouse::Button::Left),
                mouse::Event::ButtonReleased(mouse::Button::Left),
            ] {
                overlay.update(&model, &[Event::Mouse(event)], Some(cursor), &mut messages);
                assert_eq!(
                    overlay.interaction,
                    mouse::Interaction::Pointer,
                    "{has_file}"
                );
            }
            assert_eq!(messages, [Message::InstallUpdate]);
        }
    }
}
