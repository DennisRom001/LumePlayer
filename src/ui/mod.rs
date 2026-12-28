pub mod fonts;
pub mod icons;
pub mod theme;
pub mod updates;

use crate::core::{
    time,
    tracks::{Kind, Track},
};
use iced::{
    border,
    widget::{button, column, container, opaque, row, scrollable, slider, space, stack, text},
    Background, Border, Center, Color, Element as IcedElement, Fill, Right, Size, Theme,
};
use iced_tiny_skia::Renderer;
use icons::{icon, Icon};
use updates::Updates;

type Element<'a> = IcedElement<'a, Message, Theme, Renderer>;

/// Alto de la barra con su margen.
pub const BAR: f32 = 92.0;
const MARGIN: f32 = 20.0;
const TRACKS_HEIGHT: f32 = 220.0;
const SPEED_HEIGHT: f32 = 60.0;
const GAP: f32 = 8.0;
pub const SPEEDS: [f64; 7] = [0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Menu {
    Tracks,
    Speed,
    Updates,
}

#[derive(Debug, Clone)]
pub struct Model {
    pub has_file: bool,
    pub paused: bool,
    pub muted: bool,
    pub position: f64,
    pub duration: f64,
    pub volume: f64,
    pub speed: f64,
    pub tracks: Vec<Track>,
    pub menu: Option<Menu>,
    pub has_previous: bool,
    pub has_next: bool,
    /// Posición mientras se arrastra la barra de progreso.
    pub dragging: Option<f64>,
    pub error: Option<String>,
    pub updates: Updates,
}

impl Default for Model {
    fn default() -> Self {
        Self {
            has_file: false,
            paused: false,
            muted: false,
            position: 0.0,
            duration: 0.0,
            volume: 100.0,
            speed: 1.0,
            tracks: Vec::new(),
            menu: None,
            has_previous: false,
            has_next: false,
            dragging: None,
            error: None,
            updates: Updates::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Message {
    Open,
    Previous,
    Next,
    TogglePause,
    Skip(i32),
    Seek(f64),
    SeekDone,
    ToggleMute,
    Volume(f64),
    ToggleMenu(Menu),
    Audio(i64),
    Subtitle(Option<i64>),
    Speed(f64),
    ToggleFullscreen,
    CheckUpdates,
    InstallUpdate,
    OpenReleases,
    CheckOnStartup(bool),
}

/// Alto que necesita la interfaz. Sin video ocupa toda la ventana.
pub fn height(model: &Model) -> f32 {
    match model.menu {
        _ if !model.has_file => f32::INFINITY,
        None => BAR,
        Some(Menu::Tracks) => BAR + TRACKS_HEIGHT + GAP,
        Some(Menu::Speed) => BAR + SPEED_HEIGHT + GAP,
        Some(Menu::Updates) => BAR + updates::HEIGHT + GAP,
    }
}

pub fn view(model: &Model, size: Size) -> Element<'_> {
    if !model.has_file {
        return welcome(model);
    }
    let bar = opaque(
        container(bar(model, size.width))
            .max_width(900)
            .padding([10, 14])
            .style(card),
    );
    let mut layers = column![].spacing(GAP).max_width(900).align_x(Right);
    match model.menu {
        Some(Menu::Tracks) => layers = layers.push(tracks_menu(model)),
        Some(Menu::Speed) => layers = layers.push(speed_menu(model)),
        Some(Menu::Updates) => layers = layers.push(updates::card(&model.updates)),
        None => {}
    }
    container(layers.push(bar))
        .center_x(Fill)
        .align_bottom(Fill)
        .padding(MARGIN)
        .into()
}

fn welcome(model: &Model) -> Element<'_> {
    let open = button(
        row![
            icon(Icon::Open, 18.0, theme::PILL_FG),
            text("Abrir archivo").size(15).font(fonts::UI_MEDIUM)
        ]
        .spacing(10)
        .align_y(Center),
    )
    .padding([11, 20])
    .on_press(Message::Open)
    .style(|_, status| button::Style {
        background: Some(Background::Color(match status {
            button::Status::Active | button::Status::Disabled => theme::ACCENT,
            _ => theme::ACCENT.scale_alpha(0.85),
        })),
        text_color: theme::PILL_FG,
        border: border::rounded(12),
        ..Default::default()
    });
    let mut content = column![
        open,
        text("o arrastra un video a la ventana")
            .size(14)
            .color(theme::MUTED)
    ]
    .spacing(14)
    .align_x(Center);
    if let Some(error) = &model.error {
        content = content.push(text(error).size(14).color(theme::DANGER).center());
    }
    let mut corner = column![].spacing(GAP).align_x(Right);
    if model.menu == Some(Menu::Updates) {
        corner = corner.push(updates::card(&model.updates));
    }
    stack![
        container(content).center(Fill).padding(MARGIN),
        container(corner.push(updates::button(model)))
            .align_right(Fill)
            .align_bottom(Fill)
            .padding(MARGIN)
    ]
    .into()
}

fn bar(model: &Model, width: f32) -> Element<'_> {
    // En ventanas estrechas se quita primero lo que también tiene atajo.
    let (roomy, medium) = (width >= 780.0, width >= 660.0);
    let position = model.dragging.unwrap_or(model.position);
    let speed = (model.speed * 100.0).round() / 100.0;

    let mut left = row![
        control(Icon::Open, theme::FG, Some(Message::Open)),
        control(
            Icon::Previous,
            theme::FG,
            model.has_previous.then_some(Message::Previous)
        ),
        control(
            if model.paused {
                Icon::Play
            } else {
                Icon::Pause
            },
            theme::FG,
            Some(Message::TogglePause)
        ),
        control(
            Icon::Next,
            theme::FG,
            model.has_next.then_some(Message::Next)
        ),
    ]
    .spacing(2)
    .align_y(Center);
    if medium {
        left = left
            .push(control(Icon::Back, theme::FG, Some(Message::Skip(-10))))
            .push(control(Icon::Forward, theme::FG, Some(Message::Skip(10))));
    }

    let on = |menu| {
        if model.menu == Some(menu) {
            theme::ACCENT
        } else {
            theme::FG
        }
    };
    let mut right = row![
        control(
            Icon::Tracks,
            on(Menu::Tracks),
            Some(Message::ToggleMenu(Menu::Tracks))
        ),
        button(
            text(format!("{speed}x"))
                .size(13)
                .font(fonts::UI_MEDIUM)
                .color(on(Menu::Speed))
        )
        .padding([8, 7])
        .on_press(Message::ToggleMenu(Menu::Speed))
        .style(flat),
        control(
            if model.muted {
                Icon::Mute
            } else {
                Icon::Volume
            },
            theme::FG,
            Some(Message::ToggleMute)
        ),
    ]
    .spacing(2)
    .align_y(Center);
    if roomy {
        right = right.push(
            slider(0.0..=100.0, model.volume, Message::Volume)
                .width(80)
                .style(track),
        );
    }
    if medium || model.updates.found.is_some() {
        right = right.push(updates::button(model));
    }
    right = right.push(control(
        Icon::Fullscreen,
        theme::FG,
        Some(Message::ToggleFullscreen),
    ));

    row![
        left,
        text(time::format(position)).size(13).color(theme::FG),
        slider(0.0..=model.duration.max(0.1), position, Message::Seek)
            .on_release(Message::SeekDone)
            .step(0.1)
            .width(Fill)
            .style(track),
        text(time::format(model.duration))
            .size(13)
            .color(theme::MUTED),
        right,
    ]
    .spacing(10)
    .align_y(Center)
    .into()
}

fn tracks_menu(model: &Model) -> Element<'_> {
    let of = |kind| model.tracks.iter().filter(move |t| t.kind == kind);
    let audio = of(Kind::Audio).map(|t| choice(t.label(), t.selected, Message::Audio(t.id)));
    let no_subtitles = !of(Kind::Sub).any(|t| t.selected);
    let subtitles = std::iter::once(choice(
        "Ninguno".into(),
        no_subtitles,
        Message::Subtitle(None),
    ))
    .chain(of(Kind::Sub).map(|t| choice(t.label(), t.selected, Message::Subtitle(Some(t.id)))));
    let empty = of(Kind::Audio).next().is_none();
    let list = |title: &'static str,
                items: iced::widget::Column<'static, Message, Theme, Renderer>| {
        column![
            container(
                text(title)
                    .size(12)
                    .font(fonts::UI_MEDIUM)
                    .color(theme::MUTED)
            )
            .padding([4, 10]),
            scrollable(items.spacing(2).width(Fill)).height(Fill),
        ]
        .spacing(4)
        .width(Fill)
    };
    let mut audio = column(audio);
    if empty {
        audio =
            audio.push(container(text("Sin audio").size(13).color(theme::MUTED)).padding([7, 10]));
    }
    opaque(
        container(row![list("Audio", audio), list("Subtítulos", column(subtitles))].spacing(10))
            .width(480)
            .height(TRACKS_HEIGHT)
            .padding(10)
            .style(card),
    )
}

fn speed_menu(model: &Model) -> Element<'_> {
    let pills = SPEEDS.map(|speed| {
        let current = (model.speed - speed).abs() < 0.01;
        button(text(format!("{speed}x")).size(13).font(fonts::UI_MEDIUM))
            .padding([8, 10])
            .on_press(Message::Speed(speed))
            .style(move |theme, status| {
                if current {
                    button::Style {
                        background: Some(Background::Color(theme::ACCENT)),
                        text_color: theme::PILL_FG,
                        border: border::rounded(9),
                        ..Default::default()
                    }
                } else {
                    flat(theme, status)
                }
            })
            .into()
    });
    opaque(
        container(row(pills).spacing(4).align_y(Center))
            .center_y(SPEED_HEIGHT)
            .padding([0, 12])
            .style(card),
    )
}

fn choice(label: String, selected: bool, message: Message) -> Element<'static> {
    let mark: Element<'static> = if selected {
        icon(Icon::Check, 14.0, theme::ACCENT).into()
    } else {
        space().width(14).into()
    };
    button(
        row![
            mark,
            text(label)
                .size(13)
                .color(if selected { theme::ACCENT } else { theme::FG })
        ]
        .spacing(8)
        .align_y(Center),
    )
    .width(Fill)
    .padding([7, 10])
    .on_press(message)
    .style(flat)
    .into()
}

fn card(_: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(theme::BG.scale_alpha(0.9))),
        border: Border {
            color: theme::LINE,
            width: 1.0,
            radius: 16.0.into(),
        },
        ..Default::default()
    }
}

fn flat(_: &Theme, status: button::Status) -> button::Style {
    button::Style {
        background: match status {
            button::Status::Hovered => Some(Background::Color(theme::SURFACE)),
            button::Status::Pressed => Some(Background::Color(theme::LINE)),
            _ => None,
        },
        text_color: theme::FG,
        border: border::rounded(9),
        ..Default::default()
    }
}

/// Sin `message`, el botón se ve apagado.
fn control<'a>(name: Icon, color: Color, message: Option<Message>) -> Element<'a> {
    let color = if message.is_some() {
        color
    } else {
        theme::DISABLED
    };
    button(icon(name, 18.0, color))
        .padding(7)
        .on_press_maybe(message)
        .style(flat)
        .into()
}

fn track(_: &Theme, status: slider::Status) -> slider::Style {
    slider::Style {
        rail: slider::Rail {
            backgrounds: (
                Background::Color(theme::ACCENT),
                Background::Color(theme::LINE),
            ),
            width: 4.0,
            border: border::rounded(2),
        },
        handle: slider::Handle {
            shape: slider::HandleShape::Circle {
                radius: if status == slider::Status::Active {
                    6.0
                } else {
                    7.0
                },
            },
            background: Background::Color(theme::ACCENT),
            border_width: 0.0,
            border_color: Color::TRANSPARENT,
        },
    }
}
