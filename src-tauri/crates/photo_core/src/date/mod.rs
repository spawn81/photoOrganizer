//! Determinazione della data di un file.
//!
//! Priorità (R2.1): metadati interni (EXIF o contenitore video), poi nome file,
//! poi data di modifica (disattivabile). La fonte usata viene sempre registrata.

pub mod exif;
pub mod filename;
pub mod mtime;

use crate::model::{DateSource, DetectedDate, FileEntry};
use chrono::{Local, TimeZone};
pub use exif::MetaReader;

/// Parametri della ricerca della data.
#[derive(Debug, Clone, Copy)]
pub struct DateContext {
    pub min_year: i32,
    pub max_year: i32,
    /// Se falso, la data di modifica non è mai usata (R2.5).
    pub mtime_fallback: bool,
}

impl DateContext {
    pub fn new(mtime_fallback: bool) -> Self {
        DateContext {
            min_year: filename::MIN_YEAR,
            max_year: filename::default_max_year(),
            mtime_fallback,
        }
    }
}

impl Default for DateContext {
    fn default() -> Self {
        DateContext::new(true)
    }
}

/// Determina la data di un file con il fuso locale del sistema.
pub fn detect_date(
    reader: &mut MetaReader,
    entry: &FileEntry,
    ctx: &DateContext,
) -> Option<DetectedDate> {
    detect_date_with_tz(reader, entry, ctx, &Local)
}

/// Come `detect_date`, con un fuso esplicito (per i test).
pub fn detect_date_with_tz<Tz: TimeZone>(
    reader: &mut MetaReader,
    entry: &FileEntry,
    ctx: &DateContext,
    tz: &Tz,
) -> Option<DetectedDate> {
    let path = entry.path.to_path_buf();

    // 1. Metadati interni.
    if let Some((date, source)) = reader.read_with_tz(&path, ctx.min_year, ctx.max_year, tz) {
        return Some(DetectedDate { date, source });
    }

    // 2. Nome del file.
    if let Some(name) = path.file_name() {
        let name = name.to_string_lossy();
        if let Some(date) = filename::parse_with_range(&name, ctx.min_year, ctx.max_year) {
            return Some(DetectedDate {
                date,
                source: DateSource::FileName,
            });
        }
    }

    // 3. Data di modifica.
    if ctx.mtime_fallback {
        if let Some(date) = mtime::from_unix(entry.modified, tz, ctx.min_year, ctx.max_year) {
            return Some(DetectedDate {
                date,
                source: DateSource::Modified,
            });
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::exif::fixtures::*;
    use super::*;
    use crate::model::{CivilDate, MediaKind, PathRepr};
    use chrono::FixedOffset;
    use std::path::Path;

    const MTIME: i64 = 1_710_545_400; // 2024-03-15 23:30 UTC

    fn utc() -> FixedOffset {
        FixedOffset::east_opt(0).unwrap()
    }

    fn entry(path: &Path, kind: MediaKind) -> FileEntry {
        FileEntry {
            id: 0,
            path: PathRepr::from_path(path),
            kind,
            size: 0,
            modified: MTIME,
        }
    }

    fn write(dir: &Path, name: &str, bytes: &[u8]) -> std::path::PathBuf {
        let p = dir.join(name);
        std::fs::write(&p, bytes).unwrap();
        p
    }

    fn detect(path: &Path, kind: MediaKind, fallback: bool) -> Option<DetectedDate> {
        let ctx = DateContext {
            min_year: 1990,
            max_year: 2100,
            mtime_fallback: fallback,
        };
        detect_date_with_tz(&mut MetaReader::new(), &entry(path, kind), &ctx, &utc())
    }

    fn day(y: i32, m: u8, d: u8, source: DateSource) -> Option<DetectedDate> {
        Some(DetectedDate {
            date: CivilDate {
                year: y,
                month: m,
                day: d,
            },
            source,
        })
    }

    #[test]
    fn exif_vince_sul_nome_file() {
        let dir = tempfile::tempdir().unwrap();
        let tiff = tiff_with_dates(&[(0x9003, "2020:05:06 10:00:00")]);
        let p = write(dir.path(), "IMG_20240315_101500.jpg", &jpeg(&tiff));
        assert_eq!(
            detect(&p, MediaKind::Image, true),
            day(2020, 5, 6, DateSource::Exif)
        );
    }

    #[test]
    fn senza_metadati_vince_il_nome_file_sulla_data_di_modifica() {
        let dir = tempfile::tempdir().unwrap();
        let p = write(dir.path(), "IMG_20240102_101500.jpg", b"non un jpeg");
        assert_eq!(
            detect(&p, MediaKind::Image, true),
            day(2024, 1, 2, DateSource::FileName)
        );
    }

    #[test]
    fn senza_altro_si_usa_la_data_di_modifica() {
        let dir = tempfile::tempdir().unwrap();
        let p = write(dir.path(), "foto.jpg", b"non un jpeg");
        assert_eq!(
            detect(&p, MediaKind::Image, true),
            day(2024, 3, 15, DateSource::Modified)
        );
    }

    #[test]
    fn con_fallback_disattivato_il_file_resta_senza_data() {
        let dir = tempfile::tempdir().unwrap();
        let p = write(dir.path(), "foto.jpg", b"non un jpeg");
        assert_eq!(detect(&p, MediaKind::Image, false), None);
    }

    #[test]
    fn il_fallback_disattivato_non_blocca_le_altre_fonti() {
        let dir = tempfile::tempdir().unwrap();
        let p = write(dir.path(), "PXL_20231231_235959.mp4", b"x");
        assert_eq!(
            detect(&p, MediaKind::Video, false),
            day(2023, 12, 31, DateSource::FileName)
        );
    }

    #[test]
    fn video_usa_i_metadati_del_contenitore() {
        let dir = tempfile::tempdir().unwrap();
        let p = write(dir.path(), "clip.mp4", &mp4(b"isom", MTIME - 86_400));
        assert_eq!(
            detect(&p, MediaKind::Video, true),
            day(2024, 3, 14, DateSource::VideoMeta)
        );
    }

    #[test]
    fn la_data_di_modifica_fuori_intervallo_non_e_una_data() {
        let dir = tempfile::tempdir().unwrap();
        let p = write(dir.path(), "foto.jpg", b"x");
        let mut e = entry(&p, MediaKind::Image);
        e.modified = 0;
        let ctx = DateContext {
            min_year: 1990,
            max_year: 2100,
            mtime_fallback: true,
        };
        assert_eq!(
            detect_date_with_tz(&mut MetaReader::new(), &e, &ctx, &utc()),
            None
        );
    }

    #[test]
    fn file_inesistente_ripiega_sul_nome_senza_panico() {
        let e = entry(
            Path::new("/non/esiste/IMG_20240102_1.jpg"),
            MediaKind::Image,
        );
        let r = detect_date_with_tz(&mut MetaReader::new(), &e, &DateContext::default(), &utc());
        assert_eq!(r.map(|d| d.source), Some(DateSource::FileName));
    }
}
