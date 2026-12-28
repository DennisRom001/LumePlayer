/// `65.0` → `1:05`; a partir de una hora, `1:01:05`.
pub fn format(seconds: f64) -> String {
    let total = if seconds.is_finite() {
        seconds.max(0.0) as u64
    } else {
        0
    };
    let (h, m, s) = (total / 3600, total / 60 % 60, total % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

#[cfg(test)]
mod tests {
    use super::format;

    #[test]
    fn formats_times() {
        assert_eq!(format(0.0), "0:00");
        assert_eq!(format(65.9), "1:05");
        assert_eq!(format(3665.0), "1:01:05");
        assert_eq!(format(-3.0), "0:00");
        assert_eq!(format(f64::NAN), "0:00");
    }
}
