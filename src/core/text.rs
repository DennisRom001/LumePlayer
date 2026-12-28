const MAX: usize = 120;

/// Nombres y títulos vienen de archivos ajenos: sin caracteres de control ni de los que
/// invierten la dirección del texto, y con un largo máximo.
pub fn clean(text: &str) -> String {
    let mut chars = text.chars().filter(|c| {
        !c.is_control()
            && !matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
    });
    let mut short: String = chars.by_ref().take(MAX).collect();
    if chars.next().is_some() {
        short.push('…');
    }
    short
}

#[cfg(test)]
mod tests {
    use super::clean;

    #[test]
    fn cleans_untrusted_text() {
        assert_eq!(clean("Día 1: niño 日本.mp4"), "Día 1: niño 日本.mp4");
        assert_eq!(clean("a\u{202e}4pm\n\0.exe"), "a4pm.exe");
        assert_eq!(clean(&"x".repeat(200_000)).chars().count(), 121);
    }
}
