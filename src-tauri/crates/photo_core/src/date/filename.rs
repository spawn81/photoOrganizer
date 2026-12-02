//! Estrazione della data dal nome del file.
//!
//! Riconosce date separate (`2024-03-15`, `2024_03_15`, `2024.03.15`) e compatte
//! (`20240315`, anche seguite da un'ora: `20240315101500`). I numeri più lunghi
//! (timestamp in millisecondi, contatori) non sono date.
//!
//! La libreria `regex` non ha lookaround, quindi i confini di cifra si
//! controllano a mano dopo ogni corrispondenza.

use crate::model::CivilDate;
use chrono::{Datelike, NaiveDate};
use regex::Regex;
use std::sync::LazyLock;

/// Primo anno plausibile per una foto digitale.
pub const MIN_YEAR: i32 = 1990;

static SEPARATED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"([0-9]{4})([-_.])([0-9]{2})([-_.])([0-9]{2})").expect("regex data separata")
});

/// Anno massimo accettato: l'anno corrente più uno (orologi sbagliati di poco).
pub fn default_max_year() -> i32 {
    chrono::Local::now().year() + 1
}

/// Cerca una data nel nome file con l'intervallo di anni predefinito.
pub fn parse(name: &str) -> Option<CivilDate> {
    parse_with_range(name, MIN_YEAR, default_max_year())
}

/// Cerca una data nel nome file; scarta i candidati non validi o fuori intervallo.
pub fn parse_with_range(name: &str, min_year: i32, max_year: i32) -> Option<CivilDate> {
    let bytes = name.as_bytes();
    let mut candidates: Vec<(usize, CivilDate)> = Vec::new();

    for caps in SEPARATED.captures_iter(name) {
        let whole = caps.get(0).expect("gruppo 0");
        if !digit_boundary_ok(bytes, whole.start(), whole.end()) || caps[2] != caps[4] {
            continue;
        }
        if let Some(d) = build(&caps[1], &caps[3], &caps[5], min_year, max_year) {
            candidates.push((whole.start(), d));
        }
    }

    for (start, run) in digit_runs(name) {
        // 8 = AAAAMMGG, 14 = AAAAMMGGHHMMSS, 17 = con millisecondi.
        if matches!(run.len(), 8 | 14 | 17) {
            if let Some(d) = build(&run[0..4], &run[4..6], &run[6..8], min_year, max_year) {
                candidates.push((start, d));
            }
        }
    }

    // A parità di formato vince il candidato più a sinistra.
    candidates.sort_by_key(|(pos, _)| *pos);
    candidates.first().map(|(_, d)| *d)
}

fn build(y: &str, m: &str, d: &str, min_year: i32, max_year: i32) -> Option<CivilDate> {
    let year: i32 = y.parse().ok()?;
    let month: u32 = m.parse().ok()?;
    let day: u32 = d.parse().ok()?;
    if year < min_year || year > max_year {
        return None;
    }
    NaiveDate::from_ymd_opt(year, month, day)?;
    Some(CivilDate {
        year,
        month: month as u8,
        day: day as u8,
    })
}

fn digit_boundary_ok(bytes: &[u8], start: usize, end: usize) -> bool {
    let before = start.checked_sub(1).map(|i| bytes[i]);
    let after = bytes.get(end).copied();
    !before.is_some_and(|b| b.is_ascii_digit()) && !after.is_some_and(|b| b.is_ascii_digit())
}

/// Sequenze massimali di cifre ASCII con la loro posizione.
fn digit_runs(name: &str) -> Vec<(usize, &str)> {
    let bytes = name.as_bytes();
    let mut runs = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let start = i;
            while i < bytes.len() && bytes[i].is_ascii_digit() {
                i += 1;
            }
            runs.push((start, &name[start..i]));
        } else {
            i += 1;
        }
    }
    runs
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAX: i32 = 2027;

    fn d(year: i32, month: u8, day: u8) -> Option<CivilDate> {
        Some(CivilDate { year, month, day })
    }

    fn p(name: &str) -> Option<CivilDate> {
        parse_with_range(name, MIN_YEAR, MAX)
    }

    #[test]
    fn pattern_comuni_dei_telefoni() {
        let casi = [
            ("IMG_20240315_101500.jpg", d(2024, 3, 15)),
            ("IMG-20240315-WA0001.jpg", d(2024, 3, 15)),
            ("PXL_20231231_235959.mp4", d(2023, 12, 31)),
            ("VID_20240102_080000.mp4", d(2024, 1, 2)),
            ("WhatsApp Image 2024-03-15 at 10.00.01.jpeg", d(2024, 3, 15)),
            ("Screenshot_20240315-101500.png", d(2024, 3, 15)),
            ("2024-03-15 vacanza.jpg", d(2024, 3, 15)),
            ("foto_2024_03_15.jpg", d(2024, 3, 15)),
            ("foto.2024.03.15.jpg", d(2024, 3, 15)),
            ("20240315123456.jpg", d(2024, 3, 15)),
            ("20240315123456789.jpg", d(2024, 3, 15)),
        ];
        for (nome, atteso) in casi {
            assert_eq!(p(nome), atteso, "nome: {nome}");
        }
    }

    #[test]
    fn candidati_non_validi_sono_scartati() {
        let casi = [
            "20241301_x.jpg", // mese 13
            "20240132_x.jpg", // giorno 32
            "2024-02-30.jpg", // 30 febbraio
            "2023-02-29.jpg", // 2023 non è bisestile
            "20240000_x.jpg", // mese e giorno zero
            "2024-03_15.jpg", // separatori misti
            "18990315_x.jpg", // prima del 1990
            "20991231_x.jpg", // oltre l'anno massimo
        ];
        for nome in casi {
            assert_eq!(p(nome), None, "nome: {nome}");
        }
    }

    #[test]
    fn il_29_febbraio_bisestile_e_valido() {
        assert_eq!(p("2024-02-29.jpg"), d(2024, 2, 29));
    }

    #[test]
    fn numeri_lunghi_o_contatori_non_sono_date() {
        let casi = [
            "IMG_1234567890123.jpg", // timestamp in millisecondi
            "IMG_0001.jpg",          // contatore
            "DSC00123.jpg",
            "123456789.jpg",   // 9 cifre
            "202403151.jpg",   // 9 cifre
            "12024-03-15.jpg", // cifra attaccata prima
            "2024-03-151.jpg", // cifra attaccata dopo
            "foto.jpg",
            "",
        ];
        for nome in casi {
            assert_eq!(p(nome), None, "nome: {nome}");
        }
    }

    #[test]
    fn vince_il_candidato_piu_a_sinistra() {
        assert_eq!(p("20240315_poi_2023-01-02.jpg"), d(2024, 3, 15));
        assert_eq!(p("2023-01-02_poi_20240315.jpg"), d(2023, 1, 2));
    }

    #[test]
    fn nomi_con_caratteri_non_ascii_non_vanno_in_panico() {
        assert_eq!(p("Přehled_20240315_ř.jpg"), d(2024, 3, 15));
        assert_eq!(p("è_é_ü.jpg"), None);
    }

    #[test]
    fn parse_usa_l_anno_corrente_come_limite() {
        let anno = chrono::Local::now().year();
        assert!(parse(&format!("{anno}0101_x.jpg")).is_some());
        assert!(parse(&format!("{}0101_x.jpg", anno + 1)).is_some());
        assert!(parse(&format!("{}0101_x.jpg", anno + 2)).is_none());
    }
}
