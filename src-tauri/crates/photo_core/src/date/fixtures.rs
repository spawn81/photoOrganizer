//! Costruttori di file minimi ma conformi alle specifiche, per i test.
//!
//! Il file non dipende dal resto del crate: i test di integrazione lo includono
//! con `#[path]`.

#![allow(dead_code)]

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
