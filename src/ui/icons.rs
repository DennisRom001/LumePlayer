//! Iconos de Lucide (licencia ISC).

use iced::{
    widget::{svg, Svg},
    Color, Theme,
};

macro_rules! icons {
    ($($name:ident = $file:literal),* $(,)?) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum Icon { $($name),* }

        impl Icon {
            fn bytes(self) -> &'static [u8] {
                match self {
                    $(Icon::$name => include_bytes!(concat!("../../assets/icons/ui/", $file, ".svg"))),*
                }
            }
        }
    };
}

icons! {
    Back = "back",
    Check = "check",
    Close = "close",
    Forward = "forward",
    Fullscreen = "fullscreen",
    Mute = "mute",
    Next = "next",
    Open = "open",
    Pause = "pause",
    Play = "play",
    Previous = "previous",
    Tracks = "tracks",
    Update = "update",
    Volume = "volume",
}

pub fn icon<'a>(icon: Icon, size: f32, color: Color) -> Svg<'a, Theme> {
    svg(svg::Handle::from_memory(icon.bytes()))
        .width(size)
        .height(size)
        .style(move |_, _| svg::Style { color: Some(color) })
}
