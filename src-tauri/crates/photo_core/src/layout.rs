//! Struttura delle cartelle di destinazione e nomi dei mesi.
//!
//! I nomi dei mesi sono un dato del dominio (non una stringa di interfaccia):
//! determinano il nome reale delle cartelle sul disco. Sono in forma NFC, così
//! macOS e Windows non creano due cartelle diverse con lo stesso nome visibile.

use crate::model::{CivilDate, FolderLang, Layout};
use unicode_normalization::UnicodeNormalization;

const MONTHS_IT: [&str; 12] = [
    "gennaio",
    "febbraio",
    "marzo",
    "aprile",
    "maggio",
    "giugno",
    "luglio",
    "agosto",
    "settembre",
    "ottobre",
    "novembre",
    "dicembre",
];

/// Nominativo singolare, come si scrive il mese da solo.
const MONTHS_CS: [&str; 12] = [
    "leden",
    "únor",
    "březen",
    "duben",
    "květen",
    "červen",
    "červenec",
    "srpen",
    "září",
    "říjen",
    "listopad",
    "prosinec",
];

/// Nome del mese (1..=12) nella lingua indicata.
pub fn month_name(month: u8, lang: FolderLang) -> &'static str {
    let idx = (month.clamp(1, 12) - 1) as usize;
    match lang {
        FolderLang::It => MONTHS_IT[idx],
        FolderLang::Cs => MONTHS_CS[idx],
    }
}

/// Percorso relativo della cartella di destinazione, con `/` come separatore.
/// Esempio: `2024/03 - marzo`.
pub fn dest_rel(date: CivilDate, layout: Layout, lang: FolderLang) -> String {
    let y = date.year;
    let m = date.month;
    let d = date.day;
    let raw = match layout {
        Layout::YearMonth => format!("{y:04}/{m:02}"),
        Layout::YearMonthNamed => format!("{y:04}/{m:02} - {}", month_name(m, lang)),
        Layout::YearYm => format!("{y:04}/{y:04}-{m:02}"),
        Layout::YearYmd => format!("{y:04}/{y:04}-{m:02}-{d:02}"),
    };
    raw.split('/')
        .map(sanitize_segment)
        .collect::<Vec<_>>()
        .join("/")
}

/// Rende un nome di cartella valido su Windows e macOS e lo porta in forma NFC.
pub fn sanitize_segment(name: &str) -> String {
    let mut s: String = name
        .nfc()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    // Windows rifiuta nomi che finiscono con punto o spazio.
    while s.ends_with('.') || s.ends_with(' ') {
        s.pop();
    }
    if s.is_empty() {
        s.push('_');
    }
    if is_reserved_windows_name(&s) {
        s.insert(0, '_');
    }
    s
}

/// `CON`, `PRN`, `AUX`, `NUL`, `COM1..9`, `LPT1..9`, anche con estensione.
fn is_reserved_windows_name(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name).to_uppercase();
    matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ["COM", "LPT"].iter().any(|p| {
            stem.strip_prefix(p)
                .is_some_and(|n| n.len() == 1 && matches!(n.as_bytes()[0], b'1'..=b'9'))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(y: i32, m: u8, d: u8) -> CivilDate {
        CivilDate {
            year: y,
            month: m,
            day: d,
        }
    }

    #[test]
    fn i_quattro_layout() {
        let d = date(2024, 3, 5);
        let it = FolderLang::It;
        assert_eq!(dest_rel(d, Layout::YearMonth, it), "2024/03");
        assert_eq!(dest_rel(d, Layout::YearMonthNamed, it), "2024/03 - marzo");
        assert_eq!(dest_rel(d, Layout::YearYm, it), "2024/2024-03");
        assert_eq!(dest_rel(d, Layout::YearYmd, it), "2024/2024-03-05");
    }

    #[test]
    fn nomi_dei_mesi_in_italiano() {
        let attesi = [
            "gennaio",
            "febbraio",
            "marzo",
            "aprile",
            "maggio",
            "giugno",
            "luglio",
            "agosto",
            "settembre",
            "ottobre",
            "novembre",
            "dicembre",
        ];
        for (i, nome) in attesi.iter().enumerate() {
            assert_eq!(month_name(i as u8 + 1, FolderLang::It), *nome);
            let r = dest_rel(
                date(2024, i as u8 + 1, 1),
                Layout::YearMonthNamed,
                FolderLang::It,
            );
            assert_eq!(r, format!("2024/{:02} - {nome}", i + 1));
        }
    }

    #[test]
    fn nomi_dei_mesi_in_ceco() {
        let attesi = [
            "leden",
            "únor",
            "březen",
            "duben",
            "květen",
            "červen",
            "červenec",
            "srpen",
            "září",
            "říjen",
            "listopad",
            "prosinec",
        ];
        for (i, nome) in attesi.iter().enumerate() {
            assert_eq!(month_name(i as u8 + 1, FolderLang::Cs), *nome);
            let r = dest_rel(
                date(2024, i as u8 + 1, 1),
                Layout::YearMonthNamed,
                FolderLang::Cs,
            );
            assert_eq!(r, format!("2024/{:02} - {nome}", i + 1));
        }
    }

    #[test]
    fn la_lingua_non_cambia_i_layout_numerici() {
        let d = date(2024, 3, 5);
        for layout in [Layout::YearMonth, Layout::YearYm, Layout::YearYmd] {
            assert_eq!(
                dest_rel(d, layout, FolderLang::It),
                dest_rel(d, layout, FolderLang::Cs)
            );
        }
    }

    #[test]
    fn i_nomi_dei_mesi_sono_gia_in_forma_nfc() {
        for lang in [FolderLang::It, FolderLang::Cs] {
            for m in 1..=12 {
                let n = month_name(m, lang);
                assert_eq!(n, n.nfc().collect::<String>(), "{n}");
            }
        }
    }

    #[test]
    fn una_forma_scomposta_diventa_nfc() {
        // "r" + caron combinante (NFD) → "ř" (NFC).
        assert_eq!(sanitize_segment("bre\u{0301}zen"), "br\u{00e9}zen");
        assert_eq!(
            sanitize_segment("r\u{030c}i\u{0301}jen"),
            "\u{0159}\u{00ed}jen"
        );
    }

    #[test]
    fn anni_a_meno_di_quattro_cifre_sono_riempiti() {
        assert_eq!(
            dest_rel(date(999, 1, 1), Layout::YearMonth, FolderLang::It),
            "0999/01"
        );
    }

    #[test]
    fn sanificazione_per_windows() {
        assert_eq!(
            sanitize_segment("a<b>c:d\"e/f\\g|h?i*j"),
            "a_b_c_d_e_f_g_h_i_j"
        );
        assert_eq!(sanitize_segment("fine."), "fine");
        assert_eq!(sanitize_segment("fine  "), "fine");
        assert_eq!(sanitize_segment("..."), "_");
        assert_eq!(sanitize_segment(""), "_");
        assert_eq!(sanitize_segment("tab\there"), "tab_here");
    }

    #[test]
    fn nomi_riservati_di_windows() {
        for n in ["CON", "con", "NUL", "aux", "PRN", "COM1", "lpt9", "CON.txt"] {
            assert!(sanitize_segment(n).starts_with('_'), "{n}");
        }
        for n in ["COM0", "COM10", "CONSOLE", "LPT", "2024"] {
            assert_eq!(sanitize_segment(n), n);
        }
    }

    #[test]
    fn mese_fuori_intervallo_non_va_in_panico() {
        assert_eq!(month_name(0, FolderLang::It), "gennaio");
        assert_eq!(month_name(99, FolderLang::It), "dicembre");
    }
}
