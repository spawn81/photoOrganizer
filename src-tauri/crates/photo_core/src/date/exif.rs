//! Data da metadati interni: EXIF (JPEG, PNG) e contenitore (MP4, MOV).
//!
//! - Immagini: `DateTimeOriginal`, poi `CreateDate` (DateTimeDigitized). L'ora è
//!   quella scritta nel file, senza conversioni di fuso (R2.7).
//! - Video: data di creazione della traccia. Se porta un fuso diverso da UTC
//!   (es. `com.apple.quicktime.creationdate`) si usa la data scritta. Se è UTC
//!   (`mvhd`) si converte nel fuso locale del sistema, perché un video girato
//!   alle 23:30 locali sarebbe altrimenti nel giorno sbagliato.
//!
//! La lettura non deve mai far cadere l'app: ogni errore e ogni panic della
//! libreria di parsing diventano `None` e si passa alla fonte successiva.

use crate::model::{CivilDate, DateSource};
use chrono::{Datelike, Local, NaiveDate, TimeZone};
use nom_exif::{
    Exif, ExifDateTime, ExifTag, MediaKind as NomKind, MediaParser, MediaSource, TrackInfoTag,
};
use std::fs::File;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;

/// Lettore di metadati riutilizzabile: conserva il buffer di parsing tra un file
/// e l'altro (si crea un lettore per thread).
pub struct MetaReader {
    parser: MediaParser,
}

impl Default for MetaReader {
    fn default() -> Self {
        Self::new()
    }
}

impl MetaReader {
    pub fn new() -> Self {
        MetaReader {
            parser: MediaParser::new(),
        }
    }

    /// Legge la data dai metadati, usando il fuso locale del sistema per i video in UTC.
    pub fn read(
        &mut self,
        path: &Path,
        min_year: i32,
        max_year: i32,
    ) -> Option<(CivilDate, DateSource)> {
        self.read_with_tz(path, min_year, max_year, &Local)
    }

    /// Come `read`, con un fuso esplicito (per i test).
    pub fn read_with_tz<Tz: TimeZone>(
        &mut self,
        path: &Path,
        min_year: i32,
        max_year: i32,
        tz: &Tz,
    ) -> Option<(CivilDate, DateSource)> {
        let outcome = catch_unwind(AssertUnwindSafe(|| {
            self.read_inner(path, min_year, max_year, tz)
        }));
        outcome.unwrap_or(None)
    }

    fn read_inner<Tz: TimeZone>(
        &mut self,
        path: &Path,
        min_year: i32,
        max_year: i32,
        tz: &Tz,
    ) -> Option<(CivilDate, DateSource)> {
        let file = File::open(path).ok()?;
        let source = MediaSource::seekable(file).ok()?;
        // Si usa il tipo rilevato dal contenuto, non l'estensione.
        match source.kind() {
            NomKind::Image => {
                let exif: Exif = self.parser.parse_exif(source).ok()?.into();
                let date = image_date(&exif, min_year, max_year)?;
                Some((date, DateSource::Exif))
            }
            NomKind::Track => {
                let info = self.parser.parse_track(source).ok()?;
                let value = info.get(TrackInfoTag::CreateDate)?.as_datetime()?;
                let date = civil(track_date(value, tz));
                in_range(date, min_year, max_year).then_some((date, DateSource::VideoMeta))
            }
        }
    }
}

fn image_date(exif: &Exif, min_year: i32, max_year: i32) -> Option<CivilDate> {
    [ExifTag::DateTimeOriginal, ExifTag::CreateDate]
        .into_iter()
        .filter_map(|tag| exif.get(tag)?.as_datetime())
        .map(|v| civil(v.into_naive().date()))
        .find(|d| in_range(*d, min_year, max_year))
}

/// Data di calendario di una data di traccia (vedi la documentazione del modulo).
pub(crate) fn track_date<Tz: TimeZone>(value: ExifDateTime, tz: &Tz) -> NaiveDate {
    match value {
        ExifDateTime::Aware(dt) if dt.offset().local_minus_utc() == 0 => {
            dt.with_timezone(tz).date_naive()
        }
        ExifDateTime::Aware(dt) => dt.naive_local().date(),
        ExifDateTime::Naive(n) => n.date(),
    }
}

fn civil(d: NaiveDate) -> CivilDate {
    CivilDate {
        year: d.year(),
        month: d.month() as u8,
        day: d.day() as u8,
    }
}

fn in_range(d: CivilDate, min_year: i32, max_year: i32) -> bool {
    d.year >= min_year && d.year <= max_year
}

#[cfg(test)]
pub(crate) mod fixtures {
    //! Costruttori di file minimi ma conformi alle specifiche, per i test.

    /// Blocco TIFF/EXIF big endian con i tag di data indicati (ordinati per tag).
    pub fn tiff_with_dates(entries: &[(u16, &str)]) -> Vec<u8> {
        let mut entries = entries.to_vec();
        entries.sort_by_key(|(tag, _)| *tag);
        let n = entries.len();
        let mut t = Vec::new();
        t.extend_from_slice(b"MM\x00\x2a\x00\x00\x00\x08");
        // IFD0: un solo puntatore all'IFD Exif, che parte a 26.
        t.extend_from_slice(&1u16.to_be_bytes());
        t.extend_from_slice(&0x8769u16.to_be_bytes());
        t.extend_from_slice(&4u16.to_be_bytes());
        t.extend_from_slice(&1u32.to_be_bytes());
        t.extend_from_slice(&26u32.to_be_bytes());
        t.extend_from_slice(&0u32.to_be_bytes());
        // IFD Exif.
        let data_start = 26 + 2 + 12 * n + 4;
        t.extend_from_slice(&(n as u16).to_be_bytes());
        for (i, (tag, _)) in entries.iter().enumerate() {
            t.extend_from_slice(&tag.to_be_bytes());
            t.extend_from_slice(&2u16.to_be_bytes());
            t.extend_from_slice(&20u32.to_be_bytes());
            t.extend_from_slice(&((data_start + 20 * i) as u32).to_be_bytes());
        }
        t.extend_from_slice(&0u32.to_be_bytes());
        for (_, s) in &entries {
            assert_eq!(s.len(), 19, "formato AAAA:MM:GG HH:MM:SS");
            t.extend_from_slice(s.as_bytes());
            t.push(0);
        }
        t
    }

    pub fn jpeg(tiff: &[u8]) -> Vec<u8> {
        let mut j = vec![0xFF, 0xD8, 0xFF, 0xE1];
        j.extend_from_slice(&((2 + 6 + tiff.len()) as u16).to_be_bytes());
        j.extend_from_slice(b"Exif\0\0");
        j.extend_from_slice(tiff);
        // Un JPEG reale ha sempre un segmento SOS prima dei dati e di EOI.
        // I file reali sono molto più grandi di qualche byte: il lettore da file
        // si aspetta dati dopo l'intestazione, quindi si riempie la scansione.
        j.extend_from_slice(&[0xFF, 0xDA, 0x00, 0x02]);
        j.extend(std::iter::repeat_n(0x11u8, 1024));
        j.extend_from_slice(&[0xFF, 0xD9]);
        j
    }

    fn png_chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
        let mut c = (data.len() as u32).to_be_bytes().to_vec();
        c.extend_from_slice(kind);
        c.extend_from_slice(data);
        c.extend_from_slice(&[0, 0, 0, 0]); // CRC non verificato dal parser
        c
    }

    pub fn png(tiff: Option<&[u8]>) -> Vec<u8> {
        let mut p = b"\x89PNG\r\n\x1a\n".to_vec();
        p.extend(png_chunk(b"IHDR", &[0, 0, 0, 1, 0, 0, 0, 1, 8, 0, 0, 0, 0]));
        if let Some(t) = tiff {
            p.extend(png_chunk(b"eXIf", t));
        }
        p.extend(png_chunk(
            b"IDAT",
            &[0x78, 0x9c, 0x62, 0x00, 0x00, 0x00, 0x00, 0x05, 0x00, 0x01],
        ));
        p.extend(png_chunk(b"IEND", &[]));
        p
    }

    fn bmff_box(kind: &[u8; 4], body: &[u8]) -> Vec<u8> {
        let mut b = ((8 + body.len()) as u32).to_be_bytes().to_vec();
        b.extend_from_slice(kind);
        b.extend_from_slice(body);
        b
    }

    /// MP4/MOV minimo con `mvhd` versione 0; `creation_unix` in secondi Unix (UTC).
    pub fn mp4(brand: &[u8; 4], creation_unix: i64) -> Vec<u8> {
        let mac_epoch_offset = 2_082_844_800i64;
        let creation = (creation_unix + mac_epoch_offset) as u32;
        let mut ftyp = brand.to_vec();
        ftyp.extend_from_slice(&[0, 0, 0, 0]);
        ftyp.extend_from_slice(brand);
        let mut mvhd = vec![0, 0, 0, 0]; // versione + flag
        mvhd.extend_from_slice(&creation.to_be_bytes());
        mvhd.extend_from_slice(&creation.to_be_bytes()); // modifica
        mvhd.extend_from_slice(&1000u32.to_be_bytes()); // timescale
        mvhd.extend_from_slice(&1000u32.to_be_bytes()); // durata
        mvhd.extend_from_slice(&[0; 76]); // velocità, volume, matrice, ecc.
        mvhd.extend_from_slice(&2u32.to_be_bytes()); // next_track_id
        let moov = bmff_box(b"moov", &bmff_box(b"mvhd", &mvhd));
        let mut f = bmff_box(b"ftyp", &ftyp);
        f.extend(moov);
        f
    }
}

#[cfg(test)]
mod tests {
    use super::fixtures::*;
    use super::*;
    use chrono::FixedOffset;
    use std::fs;

    const MIN: i32 = 1990;
    const MAX: i32 = 2100;

    fn d(year: i32, month: u8, day: u8) -> CivilDate {
        CivilDate { year, month, day }
    }

    fn read_bytes(name: &str, bytes: &[u8], tz_hours: i32) -> Option<(CivilDate, DateSource)> {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(name);
        fs::write(&path, bytes).unwrap();
        MetaReader::new().read_with_tz(
            &path,
            MIN,
            MAX,
            &FixedOffset::east_opt(tz_hours * 3600).unwrap(),
        )
    }

    fn unix(y: i32, m: u32, day: u32, h: u32, min: u32) -> i64 {
        chrono::NaiveDate::from_ymd_opt(y, m, day)
            .unwrap()
            .and_hms_opt(h, min, 0)
            .unwrap()
            .and_utc()
            .timestamp()
    }

    #[test]
    fn jpeg_usa_date_time_original() {
        let tiff = tiff_with_dates(&[(0x9003, "2024:03:15 10:15:00")]);
        let r = read_bytes("a.jpg", &jpeg(&tiff), 0);
        assert_eq!(r, Some((d(2024, 3, 15), DateSource::Exif)));
    }

    #[test]
    fn jpeg_preferisce_original_a_create_date() {
        let tiff = tiff_with_dates(&[
            (0x9003, "2024:03:15 10:15:00"),
            (0x9004, "2023:01:02 00:00:00"),
        ]);
        let r = read_bytes("a.jpg", &jpeg(&tiff), 0);
        assert_eq!(r.map(|x| x.0), Some(d(2024, 3, 15)));
    }

    #[test]
    fn jpeg_senza_original_ripiega_su_create_date() {
        let tiff = tiff_with_dates(&[(0x9004, "2023:01:02 08:00:00")]);
        let r = read_bytes("a.jpg", &jpeg(&tiff), 0);
        assert_eq!(r.map(|x| x.0), Some(d(2023, 1, 2)));
    }

    #[test]
    fn l_ora_exif_non_viene_convertita_con_il_fuso() {
        let tiff = tiff_with_dates(&[(0x9003, "2024:03:15 23:59:59")]);
        let r = read_bytes("a.jpg", &jpeg(&tiff), 5);
        assert_eq!(r.map(|x| x.0), Some(d(2024, 3, 15)));
    }

    #[test]
    fn png_con_chunk_exif() {
        let tiff = tiff_with_dates(&[(0x9003, "2022:11:02 18:00:00")]);
        let r = read_bytes("a.png", &png(Some(&tiff)), 0);
        assert_eq!(r, Some((d(2022, 11, 2), DateSource::Exif)));
    }

    #[test]
    fn png_senza_exif_non_ha_data() {
        assert_eq!(read_bytes("a.png", &png(None), 0), None);
    }

    #[test]
    fn data_exif_fuori_intervallo_e_scartata() {
        let tiff = tiff_with_dates(&[(0x9003, "1970:01:01 00:00:00")]);
        assert_eq!(read_bytes("a.jpg", &jpeg(&tiff), 0), None);
    }

    #[test]
    fn mp4_in_utc_viene_convertito_nel_fuso_locale() {
        let creation = unix(2024, 3, 15, 23, 30);
        let bytes = mp4(b"isom", creation);
        assert_eq!(
            read_bytes("v.mp4", &bytes, 0),
            Some((d(2024, 3, 15), DateSource::VideoMeta))
        );
        // Alle 23:30 UTC, in un fuso +02:00 è già il giorno dopo.
        assert_eq!(
            read_bytes("v.mp4", &bytes, 2).map(|x| x.0),
            Some(d(2024, 3, 16))
        );
        // In un fuso -05:00 è ancora il 15.
        assert_eq!(
            read_bytes("v.mp4", &bytes, -5).map(|x| x.0),
            Some(d(2024, 3, 15))
        );
    }

    #[test]
    fn mov_si_legge_come_mp4() {
        let bytes = mp4(b"qt  ", unix(2021, 7, 4, 12, 0));
        assert_eq!(
            read_bytes("v.mov", &bytes, 0).map(|x| x.0),
            Some(d(2021, 7, 4))
        );
    }

    #[test]
    fn video_con_data_zero_del_contenitore_e_scartato() {
        // Molti dispositivi scrivono 0 (= 1904-01-01) quando non hanno data.
        let bytes = mp4(b"isom", -2_082_844_800);
        assert_eq!(read_bytes("v.mp4", &bytes, 0), None);
    }

    #[test]
    fn il_tipo_si_riconosce_dal_contenuto_non_dall_estensione() {
        let tiff = tiff_with_dates(&[(0x9003, "2024:03:15 10:15:00")]);
        assert_eq!(
            read_bytes("sbagliato.mp4", &jpeg(&tiff), 0).map(|x| x.0),
            Some(d(2024, 3, 15))
        );
    }

    #[test]
    fn file_corrotti_o_inesistenti_non_vanno_in_panico() {
        let tiff = tiff_with_dates(&[(0x9003, "2024:03:15 10:15:00")]);
        let j = jpeg(&tiff);
        let m = mp4(b"isom", unix(2024, 3, 15, 10, 0));
        let mut garbage = Vec::new();
        let mut x: u32 = 12345;
        for _ in 0..4096 {
            x = x.wrapping_mul(1664525).wrapping_add(1013904223);
            garbage.push((x >> 24) as u8);
        }
        assert_eq!(read_bytes("vuoto.jpg", &[], 0), None);
        assert_eq!(read_bytes("rumore.jpg", &garbage, 0), None);
        // Troncamenti a ogni lunghezza: non deve mai andare in panico.
        for len in 0..j.len() {
            let _ = read_bytes("t.jpg", &j[..len], 0);
        }
        for len in 0..m.len() {
            let _ = read_bytes("t.mp4", &m[..len], 0);
        }
        let mut r = MetaReader::new();
        assert_eq!(
            r.read(Path::new("/percorso/che/non/esiste.jpg"), MIN, MAX),
            None
        );
    }

    #[test]
    fn track_date_con_fuso_esplicito_usa_la_data_scritta() {
        let dt = chrono::DateTime::parse_from_rfc3339("2024-03-15T23:30:00+09:00").unwrap();
        let utc = FixedOffset::east_opt(0).unwrap();
        assert_eq!(
            track_date(ExifDateTime::Aware(dt), &utc),
            NaiveDate::from_ymd_opt(2024, 3, 15).unwrap()
        );
    }
}
