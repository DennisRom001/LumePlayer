use iced::{
    advanced::graphics::text::{cosmic_text::fontdb::Source, font_system},
    font::{Family, Weight},
    Font,
};
use std::sync::{Arc, Once};

const fn font(weight: Weight) -> Font {
    Font {
        family: Family::Name("Inter"),
        weight,
        ..Font::DEFAULT
    }
}

pub const UI: Font = font(Weight::Normal);
pub const UI_MEDIUM: Font = font(Weight::Medium);

static FILES: [&[u8]; 2] = [
    include_bytes!("../../assets/fonts/Inter-Regular.ttf"),
    include_bytes!("../../assets/fonts/Inter-Medium.ttf"),
];

/// Las fuentes se leen directamente del ejecutable, sin copiarlas a la memoria.
pub fn load() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let mut fonts = font_system().write().expect("fuentes");
        let db = fonts.raw().db_mut();
        for file in FILES {
            db.load_font_source(Source::Binary(Arc::new(file)));
        }
        db.set_sans_serif_family("Inter");
    });
}
