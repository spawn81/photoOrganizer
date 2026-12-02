//! Scansione di una cartella: elenca i file multimediali da considerare.
//!
//! Regole di sicurezza (R11.3): non si seguono mai symlink né, su Windows,
//! junction e altri reparse point. Un link che punta fuori dalla cartella scelta
//! non viene quindi mai attraversato. I file nascosti (nome che inizia con `.`,
//! compresi i `._*` di macOS e i temporanei dell'app) sono ignorati.

use crate::cancel::CancelToken;
use crate::error::{Error, Result};
use crate::model::{FileEntry, Filters, KindFilter, MediaKind, PathRepr};
use std::fs::Metadata;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;
use walkdir::WalkDir;

#[derive(Debug, Clone)]
pub struct ScanOptions {
    pub recursive: bool,
    pub filters: Filters,
    /// Cartelle da non attraversare (es. la destinazione annidata nella sorgente).
    pub exclude_dirs: Vec<PathBuf>,
}

#[derive(Debug, Default)]
pub struct ScanResult {
    pub entries: Vec<FileEntry>,
    /// Elementi che non si sono potuti leggere (permessi, file spariti).
    pub unreadable: u32,
}

/// Elenca i file di `root`. `on_progress` riceve il numero di file trovati finora.
pub fn scan(
    root: &Path,
    opts: &ScanOptions,
    cancel: &CancelToken,
    mut on_progress: impl FnMut(u32),
) -> Result<ScanResult> {
    let mut result = ScanResult::default();
    let max_depth = if opts.recursive { usize::MAX } else { 1 };
    let walker = WalkDir::new(root)
        .follow_links(false)
        .max_depth(max_depth)
        .sort_by_file_name()
        .into_iter()
        .filter_entry(|e| {
            // La radice passa sempre; le cartelle escluse non si attraversano.
            e.depth() == 0
                || !(e.file_type().is_dir() && opts.exclude_dirs.iter().any(|x| e.path() == x))
        });

    for item in walker {
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        let entry = match item {
            Ok(e) => e,
            Err(_) => {
                result.unreadable += 1;
                continue;
            }
        };
        if entry.depth() == 0 || !entry.file_type().is_file() {
            // Cartelle, symlink (file_type non segue i link) e altro: mai file da elaborare.
            continue;
        }
        let name = entry.file_name().to_string_lossy();
        if name.starts_with('.') {
            continue;
        }
        let Some(kind) = classify(entry.path(), &opts.filters) else {
            continue;
        };
        let md = match entry.metadata() {
            Ok(m) => m,
            Err(_) => {
                result.unreadable += 1;
                continue;
            }
        };
        if is_reparse_point(&md) {
            continue;
        }
        let id = result.entries.len() as u32;
        result.entries.push(FileEntry {
            id,
            path: PathRepr::from_path(entry.path()),
            kind,
            size: md.len(),
            modified: unix_secs(&md),
        });
        if result.entries.len() % 256 == 0 {
            on_progress(result.entries.len() as u32);
        }
    }
    on_progress(result.entries.len() as u32);
    Ok(result)
}

/// Tipo del file in base all'estensione e al filtro per tipo; `None` se va ignorato.
fn classify(path: &Path, filters: &Filters) -> Option<MediaKind> {
    let ext = path.extension()?.to_string_lossy().to_lowercase();
    let has = |list: &[String]| {
        list.iter()
            .any(|e| e.trim_start_matches('.').to_lowercase() == ext)
    };
    let is_image = has(&filters.image_exts);
    let is_video = has(&filters.video_exts);
    match filters.kind {
        KindFilter::All if is_image => Some(MediaKind::Image),
        KindFilter::All if is_video => Some(MediaKind::Video),
        KindFilter::Images if is_image => Some(MediaKind::Image),
        KindFilter::Videos if is_video => Some(MediaKind::Video),
        _ => None,
    }
}

fn unix_secs(md: &Metadata) -> i64 {
    match md.modified() {
        Ok(t) => match t.duration_since(UNIX_EPOCH) {
            Ok(d) => d.as_secs() as i64,
            Err(e) => -(e.duration().as_secs() as i64),
        },
        Err(_) => 0,
    }
}

#[cfg(windows)]
fn is_reparse_point(md: &Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x400;
    md.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

#[cfg(not(windows))]
fn is_reparse_point(_md: &Metadata) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn opts(recursive: bool) -> ScanOptions {
        ScanOptions {
            recursive,
            filters: Filters::default(),
            exclude_dirs: vec![],
        }
    }

    fn touch(p: &Path) {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, b"x").unwrap();
    }

    fn names(r: &ScanResult) -> Vec<String> {
        r.entries
            .iter()
            .map(|e| {
                e.path
                    .to_path_buf()
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect()
    }

    fn run(root: &Path, o: &ScanOptions) -> ScanResult {
        scan(root, o, &CancelToken::new(), |_| {}).unwrap()
    }

    #[test]
    fn non_ricorsiva_ignora_le_sottocartelle() {
        let d = tempfile::tempdir().unwrap();
        touch(&d.path().join("a.jpg"));
        touch(&d.path().join("sub/b.jpg"));
        assert_eq!(names(&run(d.path(), &opts(false))), ["a.jpg"]);
    }

    #[test]
    fn ricorsiva_include_le_sottocartelle_in_ordine_stabile() {
        let d = tempfile::tempdir().unwrap();
        touch(&d.path().join("b.jpg"));
        touch(&d.path().join("a.jpg"));
        touch(&d.path().join("sub/c.png"));
        let r = run(d.path(), &opts(true));
        assert_eq!(names(&r), ["a.jpg", "b.jpg", "c.png"]);
        let ids: Vec<u32> = r.entries.iter().map(|e| e.id).collect();
        assert_eq!(ids, [0, 1, 2]);
        assert_eq!(names(&run(d.path(), &opts(true))), names(&r));
    }

    #[test]
    fn estensioni_senza_distinzione_di_maiuscole_e_tipo_corretto() {
        let d = tempfile::tempdir().unwrap();
        for n in [
            "A.JPG",
            "b.Jpeg",
            "c.PNG",
            "d.MOV",
            "e.mp4",
            "f.txt",
            "g.heic",
            "senza_estensione",
        ] {
            touch(&d.path().join(n));
        }
        let r = run(d.path(), &opts(false));
        assert_eq!(names(&r), ["A.JPG", "b.Jpeg", "c.PNG", "d.MOV", "e.mp4"]);
        let kinds: Vec<MediaKind> = r.entries.iter().map(|e| e.kind).collect();
        assert_eq!(
            kinds,
            [
                MediaKind::Image,
                MediaKind::Image,
                MediaKind::Image,
                MediaKind::Video,
                MediaKind::Video
            ]
        );
    }

    #[test]
    fn filtro_per_tipo() {
        let d = tempfile::tempdir().unwrap();
        touch(&d.path().join("a.jpg"));
        touch(&d.path().join("b.mp4"));
        let mut o = opts(false);
        o.filters.kind = KindFilter::Images;
        assert_eq!(names(&run(d.path(), &o)), ["a.jpg"]);
        o.filters.kind = KindFilter::Videos;
        assert_eq!(names(&run(d.path(), &o)), ["b.mp4"]);
    }

    #[test]
    fn estensioni_personalizzate_anche_con_il_punto() {
        let d = tempfile::tempdir().unwrap();
        touch(&d.path().join("a.webp"));
        touch(&d.path().join("b.jpg"));
        let mut o = opts(false);
        o.filters.image_exts = vec![".WEBP".into()];
        assert_eq!(names(&run(d.path(), &o)), ["a.webp"]);
    }

    #[test]
    fn i_file_nascosti_sono_ignorati() {
        let d = tempfile::tempdir().unwrap();
        touch(&d.path().join("._a.jpg"));
        touch(&d.path().join(".b.jpg.photoorganizer-tmp"));
        touch(&d.path().join("a.jpg"));
        assert_eq!(names(&run(d.path(), &opts(false))), ["a.jpg"]);
    }

    #[test]
    fn le_cartelle_escluse_non_si_attraversano() {
        let d = tempfile::tempdir().unwrap();
        touch(&d.path().join("a.jpg"));
        touch(&d.path().join("2024/03/b.jpg"));
        let mut o = opts(true);
        o.exclude_dirs = vec![d.path().join("2024")];
        assert_eq!(names(&run(d.path(), &o)), ["a.jpg"]);
    }

    #[test]
    fn l_annullamento_interrompe_la_scansione() {
        let d = tempfile::tempdir().unwrap();
        touch(&d.path().join("a.jpg"));
        let c = CancelToken::new();
        c.cancel();
        let e = scan(d.path(), &opts(false), &c, |_| {}).unwrap_err();
        assert_eq!(e.code(), "cancelled");
    }

    #[test]
    fn l_avanzamento_riporta_il_totale_finale() {
        let d = tempfile::tempdir().unwrap();
        for i in 0..3 {
            touch(&d.path().join(format!("{i}.jpg")));
        }
        let mut last = 0;
        scan(d.path(), &opts(false), &CancelToken::new(), |n| last = n).unwrap();
        assert_eq!(last, 3);
    }

    #[test]
    fn dimensione_e_data_di_modifica_sono_registrate() {
        let d = tempfile::tempdir().unwrap();
        touch(&d.path().join("a.jpg"));
        let r = run(d.path(), &opts(false));
        assert_eq!(r.entries[0].size, 1);
        assert!(r.entries[0].modified > 1_600_000_000);
    }

    #[cfg(unix)]
    #[test]
    fn i_symlink_a_cartelle_esterne_non_si_seguono() {
        let fuori = tempfile::tempdir().unwrap();
        touch(&fuori.path().join("segreto.jpg"));
        let d = tempfile::tempdir().unwrap();
        touch(&d.path().join("a.jpg"));
        std::os::unix::fs::symlink(fuori.path(), d.path().join("link_cartella")).unwrap();
        let r = run(d.path(), &opts(true));
        assert_eq!(names(&r), ["a.jpg"]);
    }

    #[cfg(unix)]
    #[test]
    fn i_symlink_a_file_non_sono_elaborati() {
        let fuori = tempfile::tempdir().unwrap();
        touch(&fuori.path().join("esterno.jpg"));
        let d = tempfile::tempdir().unwrap();
        touch(&d.path().join("a.jpg"));
        std::os::unix::fs::symlink(fuori.path().join("esterno.jpg"), d.path().join("link.jpg"))
            .unwrap();
        assert_eq!(names(&run(d.path(), &opts(false))), ["a.jpg"]);
    }

    #[cfg(windows)]
    #[test]
    fn le_junction_non_si_attraversano() {
        let fuori = tempfile::tempdir().unwrap();
        touch(&fuori.path().join("segreto.jpg"));
        let d = tempfile::tempdir().unwrap();
        touch(&d.path().join("a.jpg"));
        let status = std::process::Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(d.path().join("giunzione"))
            .arg(fuori.path())
            .status()
            .unwrap();
        assert!(status.success());
        assert_eq!(names(&run(d.path(), &opts(true))), ["a.jpg"]);
    }
}
