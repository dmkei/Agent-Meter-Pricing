//! Text helpers for the native parts (tray and widget menus, notifications).

/// "2h 13m" countdown for notifications.
pub fn fmt_left(ms: i64) -> String {
    let m = (ms.max(0) + 59_999) / 60_000;
    let (d, h, mm) = (m / 1440, (m % 1440) / 60, m % 60);
    match (d > 0, h > 0) {
        (true, _) => format!("{d}d {h}h"),
        (false, true) => format!("{h}h {mm}m"),
        (false, false) => format!("{mm}m"),
    }
}

#[cfg(test)]
mod tests {
    use super::fmt_left;

    #[test]
    fn countdowns() {
        assert_eq!(fmt_left(2 * 3_600_000 + 13 * 60_000), "2h 13m");
        assert_eq!(fmt_left(26 * 3_600_000), "1d 2h");
        assert_eq!(fmt_left(30_000), "1m");
    }
}
