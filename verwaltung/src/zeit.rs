//! Unix-Zeit in Sekunden.
pub fn jetzt() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// Datum und Uhrzeit (UTC) als `2026-12-03 18:04`.
pub fn datum(t: i64) -> String {
    let tage = t.div_euclid(86_400);
    let sek = t.rem_euclid(86_400);
    let (j, m, d) = zivil(tage);
    format!("{j:04}-{m:02}-{d:02} {:02}:{:02} UTC", sek / 3600, sek % 3600 / 60)
}

/// Tage seit 1970 → (Jahr, Monat, Tag) nach H. Hinnant.
fn zivil(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

#[cfg(test)]
mod tests {
    #[test]
    fn datum() {
        assert_eq!(super::datum(0), "1970-01-01 00:00 UTC");
        assert_eq!(super::datum(1_796_342_400), "2026-12-04 00:00 UTC");
    }
}
