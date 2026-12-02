//! Data di modifica del file, ultimo ripiego.

use crate::model::CivilDate;
use chrono::{Datelike, TimeZone};

/// Data di calendario di un timestamp Unix nel fuso indicato.
/// Restituisce `None` se è fuori dall'intervallo di anni plausibile
/// (es. file con data 1970 perché copiati senza metadati).
pub fn from_unix<Tz: TimeZone>(
    secs: i64,
    tz: &Tz,
    min_year: i32,
    max_year: i32,
) -> Option<CivilDate> {
    let dt = tz.timestamp_opt(secs, 0).single()?;
    let date = CivilDate {
        year: dt.year(),
        month: dt.month() as u8,
        day: dt.day() as u8,
    };
    (date.year >= min_year && date.year <= max_year).then_some(date)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::FixedOffset;

    #[test]
    fn usa_il_fuso_indicato() {
        // 2024-03-15 23:30 UTC
        let secs = 1_710_545_400;
        let utc = FixedOffset::east_opt(0).unwrap();
        let plus2 = FixedOffset::east_opt(2 * 3600).unwrap();
        assert_eq!(from_unix(secs, &utc, 1990, 2100).unwrap().day, 15);
        assert_eq!(from_unix(secs, &plus2, 1990, 2100).unwrap().day, 16);
    }

    #[test]
    fn data_epoca_e_scartata() {
        let utc = FixedOffset::east_opt(0).unwrap();
        assert_eq!(from_unix(0, &utc, 1990, 2100), None);
    }
}
