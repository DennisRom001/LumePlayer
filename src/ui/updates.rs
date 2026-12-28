use super::{
    card as surface, control, flat, fonts,
    icons::{icon, Icon},
    theme, Element, Menu, Message, Model,
};
use crate::platform::update::VERSION;
use iced::{
    border,
    widget::{button as press, column, container, opaque, row, space, text, toggler},
    Background, Center, Color, Fill,
};

pub const HEIGHT: f32 = 172.0;

#[derive(Debug, Clone, Default, PartialEq)]
pub enum Phase {
    #[default]
    Idle,
    Checking,
    Latest,
    /// Sin porcentaje mientras el servidor no informe del tamaño.
    Downloading(Option<u8>),
    Installing,
    Failed(String),
}

#[derive(Debug, Clone, Default)]
pub struct Updates {
    pub phase: Phase,
    /// Se conserva tras un fallo al instalar para poder reintentar.
    pub found: Option<String>,
    pub on_startup: bool,
    /// Si no, solo se puede avisar y abrir la página de descarga.
    pub installs_itself: bool,
}

impl Updates {
    pub fn new(on_startup: bool) -> Self {
        Self {
            on_startup,
            installs_itself: crate::platform::update::installs_itself(),
            ..Self::default()
        }
    }

    pub fn busy(&self) -> bool {
        matches!(
            self.phase,
            Phase::Checking | Phase::Downloading(_) | Phase::Installing
        )
    }

    fn status(&self) -> String {
        match (&self.phase, &self.found) {
            (Phase::Failed(error), _) => error.clone(),
            (Phase::Checking, _) => "Buscando actualizaciones…".into(),
            (Phase::Downloading(None), _) => "Descargando…".into(),
            (Phase::Downloading(Some(percent)), _) => format!("Descargando… {percent} %"),
            (Phase::Installing, _) => "Instalando…".into(),
            (_, Some(version)) => format!("Nueva versión v{version} disponible"),
            (Phase::Latest, None) => "Tienes la última versión".into(),
            (Phase::Idle, None) => "Aún no se han buscado actualizaciones".into(),
        }
    }
}

/// El botón se rellena cuando hay una versión nueva.
pub fn button(model: &Model) -> Element<'_> {
    let toggle = Message::ToggleMenu(Menu::Updates);
    if model.updates.found.is_none() {
        let color = if model.menu == Some(Menu::Updates) {
            theme::ACCENT
        } else {
            theme::FG
        };
        return control(Icon::Update, color, Some(toggle));
    }
    press(icon(Icon::Update, 18.0, theme::PILL_FG))
        .padding(7)
        .on_press(toggle)
        .style(filled)
        .into()
}

pub fn card(updates: &Updates) -> Element<'_> {
    let failed = matches!(updates.phase, Phase::Failed(_));
    let action = match &updates.found {
        _ if updates.busy() => None,
        Some(_) if updates.installs_itself => {
            Some(("Descargar e instalar", Message::InstallUpdate))
        }
        Some(_) => Some(("Abrir la página de descarga", Message::OpenReleases)),
        None if failed => Some(("Reintentar", Message::CheckUpdates)),
        None => None,
    };
    let on = updates.on_startup;
    let lines = column![
        row![
            text(format!("Lume Player v{VERSION}"))
                .size(14)
                .font(fonts::UI_MEDIUM),
            space::horizontal(),
            press(icon(Icon::Close, 14.0, theme::MUTED))
                .padding(6)
                .on_press(Message::ToggleMenu(Menu::Updates))
                .style(flat),
        ]
        .align_y(Center),
        text(updates.status())
            .size(13)
            .color(if failed { theme::DANGER } else { theme::MUTED }),
        space::vertical(),
        action.map(|(label, message)| {
            press(text(label).size(13).font(fonts::UI_MEDIUM))
                .padding([8, 12])
                .on_press(message)
                .style(filled)
        }),
        toggler(on)
            .label("Buscar al abrir")
            .text_size(13)
            .size(16)
            .on_toggle(Message::CheckOnStartup)
            .style(move |_, _| toggler::Style {
                background: if on { theme::ACCENT } else { theme::LINE }.into(),
                background_border_width: 0.0,
                background_border_color: Color::TRANSPARENT,
                foreground: if on { theme::PILL_FG } else { theme::MUTED }.into(),
                foreground_border_width: 0.0,
                foreground_border_color: Color::TRANSPARENT,
                text_color: Some(theme::MUTED),
                border_radius: Some(border::radius(8)),
                padding_ratio: 0.15,
            }),
    ];
    opaque(
        container(lines.spacing(8).width(Fill))
            .width(320)
            .height(HEIGHT)
            .padding(14)
            .style(surface),
    )
}

fn filled(_: &iced::Theme, status: press::Status) -> press::Style {
    press::Style {
        background: Some(Background::Color(match status {
            press::Status::Active | press::Status::Disabled => theme::ACCENT,
            _ => theme::ACCENT.scale_alpha(0.85),
        })),
        text_color: theme::PILL_FG,
        border: border::rounded(9),
        ..Default::default()
    }
}
