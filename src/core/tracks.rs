//! Pistas de audio y subtítulos, tal como las describe mpv en JSON.

use super::text::clean;
use serde::Deserialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Video,
    Audio,
    Sub,
    #[serde(other)]
    Other,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Track {
    pub id: i64,
    #[serde(rename = "type")]
    pub kind: Kind,
    pub title: Option<String>,
    pub lang: Option<String>,
    #[serde(default)]
    pub selected: bool,
}

pub fn parse(json: &str) -> Vec<Track> {
    serde_json::from_str(json).unwrap_or_default()
}

impl Track {
    /// «Español · Comentarios», o «Pista 2» si el archivo no dice nada.
    pub fn label(&self) -> String {
        let title = self
            .title
            .as_deref()
            .map(str::trim)
            .filter(|t| !t.is_empty());
        let language = self
            .lang
            .as_deref()
            .filter(|l| !matches!(*l, "" | "und"))
            .map(language);
        let label = match (language, title) {
            (Some(language), Some(title)) if !language.eq_ignore_ascii_case(title) => {
                format!("{language} · {title}")
            }
            (Some(language), _) => language,
            (None, Some(title)) => title.into(),
            (None, None) => format!("Pista {}", self.id),
        };
        clean(&label)
    }
}

fn language(code: &str) -> String {
    let name = match code
        .split(['-', '_'])
        .next()
        .unwrap_or(code)
        .to_ascii_lowercase()
        .as_str()
    {
        "es" | "spa" => "Español",
        "en" | "eng" => "Inglés",
        "fr" | "fra" | "fre" => "Francés",
        "de" | "deu" | "ger" => "Alemán",
        "it" | "ita" => "Italiano",
        "pt" | "por" => "Portugués",
        "ja" | "jpn" => "Japonés",
        "ko" | "kor" => "Coreano",
        "zh" | "zho" | "chi" => "Chino",
        "ru" | "rus" => "Ruso",
        "ar" | "ara" => "Árabe",
        _ => return code.to_uppercase(),
    };
    if code.contains(['-', '_']) {
        format!("{name} ({code})")
    } else {
        name.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_and_names_tracks() {
        let tracks = parse(
            r#"[{"id":1,"type":"video","selected":true},
                {"id":1,"type":"audio","lang":"spa","selected":true,"codec":"aac"},
                {"id":2,"type":"audio","lang":"eng","title":"Comentarios"},
                {"id":3,"type":"audio","lang":"und"},
                {"id":1,"type":"sub","lang":"es-419"},
                {"id":2,"type":"sub","lang":"fin"}]"#,
        );
        let labels: Vec<_> = tracks[1..].iter().map(Track::label).collect();
        assert_eq!(
            labels,
            [
                "Español",
                "Inglés · Comentarios",
                "Pista 3",
                "Español (es-419)",
                "FIN"
            ]
        );
        assert!(tracks[1].selected && !tracks[2].selected);
        assert!(parse("roto").is_empty());
    }
}
