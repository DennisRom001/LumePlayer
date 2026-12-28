use std::{
    cmp::Ordering,
    fs, io,
    path::{Path, PathBuf},
};

pub const EXTENSIONS: [&str; 14] = [
    "mp4", "mkv", "webm", "mov", "avi", "m4v", "mpg", "mpeg", "ts", "m2ts", "wmv", "flv", "ogv",
    "3gp",
];

pub fn is_video(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| EXTENSIONS.iter().any(|known| e.eq_ignore_ascii_case(known)))
}

/// `video2` va antes que `video10`, sin distinguir mayúsculas.
pub fn natural(a: &str, b: &str) -> Ordering {
    let (x, y): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let (mut i, mut j) = (0, 0);
    while i < x.len() && j < y.len() {
        let order = if x[i].is_ascii_digit() && y[j].is_ascii_digit() {
            let (n, m) = (digits(&x, &mut i), digits(&y, &mut j));
            // Sin ceros a la izquierda, el número más largo es el mayor.
            n.len().cmp(&m.len()).then_with(|| n.cmp(m))
        } else {
            let order = x[i].to_lowercase().cmp(y[j].to_lowercase());
            i += 1;
            j += 1;
            order
        };
        if order != Ordering::Equal {
            return order;
        }
    }
    // Lo que aún empata ("a1" y "a01", "A" y "a") necesita un orden estable.
    (x.len() - i).cmp(&(y.len() - j)).then_with(|| a.cmp(b))
}

fn digits<'a>(text: &'a [char], at: &mut usize) -> &'a [char] {
    let rest = &text[*at..];
    let end = rest.iter().take_while(|c| c.is_ascii_digit()).count();
    *at += end;
    let zeros = rest[..end].iter().take_while(|c| **c == '0').count();
    &rest[zeros..end]
}

pub fn scan(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let mut found: Vec<(String, PathBuf)> = fs::read_dir(dir)?
        .filter_map(Result::ok)
        // `is_file` sigue los enlaces simbólicos.
        .filter(|e| is_video(&e.path()) && e.path().is_file())
        .map(|e| (e.file_name().to_string_lossy().into_owned(), e.path()))
        .collect();
    found.sort_by(|a, b| natural(&a.0, &b.0));
    Ok(found.into_iter().map(|(_, path)| path).collect())
}

pub fn neighbour<'a>(files: &'a [PathBuf], current: &Path, step: isize) -> Option<&'a Path> {
    let name = current.file_name()?;
    let at = files.iter().position(|f| f.file_name() == Some(name))?;
    files
        .get(at.checked_add_signed(step)?)
        .map(PathBuf::as_path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sorts_like_a_person() {
        let mut names = [
            "foto10.png",
            "Foto2.png",
            "foto1.png",
            "foto02.png",
            "álbum.png",
            "IMG_20240102.jpg",
            "IMG_20240101.jpg",
        ];
        names.sort_by(|a, b| natural(a, b));
        assert_eq!(
            names,
            [
                "foto1.png",
                "Foto2.png",
                "foto02.png",
                "foto10.png",
                "IMG_20240101.jpg",
                "IMG_20240102.jpg",
                "álbum.png"
            ]
        );
        let huge = "9".repeat(60);
        assert_eq!(natural(&huge, &format!("1{huge}")), Ordering::Less);
        assert_eq!(natural("a", "a"), Ordering::Equal);
    }

    #[test]
    fn scans_only_videos() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["b.MKV", "a.mp4", "notas.srt", "sin_extension"] {
            fs::write(dir.path().join(name), b"").unwrap();
        }
        fs::create_dir(dir.path().join("carpeta.mp4")).unwrap();
        let names: Vec<_> = scan(dir.path())
            .unwrap()
            .iter()
            .map(|p| p.file_name().unwrap().to_owned())
            .collect();
        assert_eq!(names, ["a.mp4", "b.MKV"]);
    }

    #[test]
    fn finds_neighbours() {
        let files = ["a.mp4", "b.mp4", "c.mp4"].map(PathBuf::from);
        let step = |name: &str, by| neighbour(&files, Path::new(name), by).and_then(Path::to_str);
        assert_eq!(step("b.mp4", 1), Some("c.mp4"));
        assert_eq!(step("b.mp4", -1), Some("a.mp4"));
        assert_eq!(step("a.mp4", -1), None);
        assert_eq!(step("c.mp4", 1), None);
        assert_eq!(step("otro.mp4", 1), None);
    }
}
