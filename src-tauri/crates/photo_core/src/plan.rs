//! Pianificazione: da elenco di file a elenco di azioni, senza toccare il disco.
//!
//! Questa fase calcola data, filtri, destinazione e stato. Conflitti e duplicati
//! si risolvono dopo, in `conflict.rs`, perché richiedono di guardare il disco.

use crate::cancel::CancelToken;
use crate::date::{detect_date, DateContext, MetaReader};
use crate::error::{Error, Result};
use crate::layout;
use crate::model::{
    DetectedDate, FileEntry, Mode, PlanAction, PlanCounts, PlanItem, PlanOptions, PlanStatus,
};
use rayon::prelude::*;
use std::path::{Component, Path, PathBuf};
use unicode_normalization::UnicodeNormalization;

/// Riga interna del piano. Resta in Rust: al frontend arrivano solo finestre di `PlanItem`.
#[derive(Debug, Clone)]
pub struct PlanRow {
    pub entry: FileEntry,
    pub date: Option<DetectedDate>,
    /// Cartella di destinazione relativa alla radice, con `/` (es. `2024/03`).
    pub dest_dir_rel: Option<String>,
    /// Nome del file di destinazione (cambia se si rinomina per un conflitto).
    pub dest_name: String,
    pub status: PlanStatus,
    pub action: PlanAction,
    pub excluded: bool,
}

impl PlanRow {
    pub fn source_path(&self) -> PathBuf {
        self.entry.path.to_path_buf()
    }

    /// Percorso di destinazione relativo (`2024/03/IMG.jpg`), se la riga ne ha uno.
    pub fn dest_rel(&self) -> Option<String> {
        self.dest_dir_rel
            .as_ref()
            .map(|d| format!("{d}/{}", self.dest_name))
    }

    pub fn to_item(&self) -> PlanItem {
        PlanItem {
            id: self.entry.id,
            name: file_name_lossy(&self.entry.path.to_path_buf()),
            date: self.date,
            dest_rel: self.dest_rel(),
            status: self.status,
            action: self.action,
            excluded: self.excluded,
        }
    }
}

/// Risultato della pianificazione.
#[derive(Debug, Clone)]
pub struct PlanData {
    pub source: PathBuf,
    pub dest: PathBuf,
    pub options: PlanOptions,
    pub rows: Vec<PlanRow>,
    /// Ordine delle righe per l'ultima richiesta (vedi `view.rs`).
    pub(crate) view: Option<(crate::model::PlanQuery, Vec<u32>)>,
}

impl PlanData {
    pub fn new(source: PathBuf, dest: PathBuf, options: PlanOptions, rows: Vec<PlanRow>) -> Self {
        PlanData {
            source,
            dest,
            options,
            rows,
            view: None,
        }
    }

    pub fn counts(&self) -> PlanCounts {
        let mut c = PlanCounts {
            total: self.rows.len() as u32,
            ..PlanCounts::default()
        };
        for r in &self.rows {
            match r.status {
                PlanStatus::Ok => c.ok += 1,
                PlanStatus::Conflict => c.conflict += 1,
                PlanStatus::Duplicate => c.duplicate += 1,
                PlanStatus::NoDate => c.no_date += 1,
                PlanStatus::Ignored => c.ignored += 1,
                PlanStatus::AlreadyInPlace => c.already_in_place += 1,
            }
            if r.excluded {
                c.excluded += 1;
            }
            if matches!(r.status, PlanStatus::Ok | PlanStatus::Conflict)
                && !r.excluded
                && r.action != PlanAction::Skip
            {
                c.will_run += 1;
            }
        }
        c
    }
}

/// Cartelle da non attraversare nella scansione: se la destinazione è diversa dalla
/// sorgente ed è annidata dentro di essa, non va riletta come sorgente (R5.5).
pub fn scan_exclusions(source: &Path, dest: &Path) -> Vec<PathBuf> {
    if dest != source && dest.starts_with(source) {
        vec![dest.to_path_buf()]
    } else {
        vec![]
    }
}

/// Costruisce il piano. `on_progress(fatti, totale)` è chiamata a intervalli regolari.
pub fn build_rows(
    entries: Vec<FileEntry>,
    source: &Path,
    dest: &Path,
    options: &PlanOptions,
    cancel: &CancelToken,
    on_progress: impl Fn(u32, u32) + Sync,
) -> Result<PlanData> {
    let total = entries.len() as u32;
    let ctx = DateContext::new(options.mtime_fallback);
    let done = std::sync::atomic::AtomicU32::new(0);

    // Pool limitato: lascia reattivo il resto del sistema (design 1.3).
    let threads = std::thread::available_parallelism()
        .map(|n| n.get() / 2)
        .unwrap_or(2)
        .max(2);
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .build()
        .map_err(|e| Error::Io(std::io::Error::other(e.to_string())))?;

    let rows: Vec<Option<PlanRow>> = pool.install(|| {
        entries
            .into_par_iter()
            .map_init(MetaReader::new, |reader, entry| {
                if cancel.is_cancelled() {
                    return None;
                }
                let row = plan_entry(reader, entry, dest, options, &ctx);
                let n = done.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
                if n % 256 == 0 || n == total {
                    on_progress(n, total);
                }
                Some(row)
            })
            .collect()
    });

    if cancel.is_cancelled() {
        return Err(Error::Cancelled);
    }
    Ok(PlanData {
        source: source.to_path_buf(),
        dest: dest.to_path_buf(),
        options: options.clone(),
        rows: rows.into_iter().flatten().collect(),
        view: None,
    })
}

fn plan_entry(
    reader: &mut MetaReader,
    entry: FileEntry,
    dest: &Path,
    options: &PlanOptions,
    ctx: &DateContext,
) -> PlanRow {
    let path = entry.path.to_path_buf();
    let dest_name = file_name_lossy(&path);
    let mut row = PlanRow {
        entry,
        date: None,
        dest_dir_rel: None,
        dest_name,
        status: PlanStatus::NoDate,
        action: PlanAction::Skip,
        excluded: false,
    };

    let Some(found) = detect_date(reader, &row.entry, ctx) else {
        return row;
    };
    row.date = Some(found);

    let filters = &options.filters;
    let year_ok = filters.year.is_none_or(|y| y == found.date.year);
    let month_ok = filters.month.is_none_or(|m| m == found.date.month);
    if !(year_ok && month_ok) {
        row.status = PlanStatus::Ignored;
        return row;
    }

    let rel = layout::dest_rel(found.date, options.layout, options.folder_lang);
    if same_dir(path.parent(), &dest.join(rel_to_path(&rel))) {
        row.dest_dir_rel = Some(rel);
        row.status = PlanStatus::AlreadyInPlace;
        return row;
    }
    row.dest_dir_rel = Some(rel);
    row.status = PlanStatus::Ok;
    row.action = match options.mode {
        Mode::Move => PlanAction::Move,
        Mode::Copy => PlanAction::Copy,
    };
    row
}

/// Percorso relativo con `/` → `PathBuf` con i separatori del sistema.
pub fn rel_to_path(rel: &str) -> PathBuf {
    rel.split('/').collect()
}

pub fn file_name_lossy(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Confronta due cartelle ignorando maiuscole (Windows e macOS sono di norma
/// insensibili) e differenze di normalizzazione Unicode (NFC/NFD).
fn same_dir(a: Option<&Path>, b: &Path) -> bool {
    match a {
        Some(a) => dir_key(a) == dir_key(b),
        None => false,
    }
}

fn dir_key(p: &Path) -> Vec<String> {
    p.components()
        .filter_map(|c| match c {
            Component::Normal(s) => {
                Some(s.to_string_lossy().nfc().collect::<String>().to_lowercase())
            }
            Component::Prefix(s) => Some(s.as_os_str().to_string_lossy().to_lowercase()),
            Component::RootDir | Component::CurDir => None,
            Component::ParentDir => Some("..".to_string()),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{ConflictPolicy, Layout, PathRepr};
    use crate::scan::{scan, ScanOptions};
    use std::fs;

    fn options() -> PlanOptions {
        PlanOptions {
            mtime_fallback: false,
            ..PlanOptions::default()
        }
    }

    fn touch(p: &Path) {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, b"x").unwrap();
    }

    fn plan(root: &Path, dest: &Path, o: &PlanOptions) -> PlanData {
        let so = ScanOptions {
            recursive: o.recursive,
            filters: o.filters.clone(),
            exclude_dirs: scan_exclusions(root, dest),
        };
        let found = scan(root, &so, &CancelToken::new(), |_| {}).unwrap();
        build_rows(found.entries, root, dest, o, &CancelToken::new(), |_, _| {}).unwrap()
    }

    fn by_name(p: &PlanData) -> Vec<(String, PlanStatus, Option<String>)> {
        p.rows
            .iter()
            .map(|r| (r.to_item().name, r.status, r.dest_rel()))
            .collect()
    }

    fn sample() -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        for n in [
            "IMG_20240315_1.jpg",
            "IMG_20240401_2.jpg",
            "IMG_20230315_3.jpg",
            "senza_data.jpg",
        ] {
            touch(&d.path().join(n));
        }
        d
    }

    #[test]
    fn senza_filtri_organizza_tutto_cio_che_ha_una_data() {
        let d = sample();
        let p = plan(d.path(), d.path(), &options());
        let r = by_name(&p);
        assert_eq!(
            r,
            vec![
                (
                    "IMG_20230315_3.jpg".into(),
                    PlanStatus::Ok,
                    Some("2023/03/IMG_20230315_3.jpg".into())
                ),
                (
                    "IMG_20240315_1.jpg".into(),
                    PlanStatus::Ok,
                    Some("2024/03/IMG_20240315_1.jpg".into())
                ),
                (
                    "IMG_20240401_2.jpg".into(),
                    PlanStatus::Ok,
                    Some("2024/04/IMG_20240401_2.jpg".into())
                ),
                ("senza_data.jpg".into(), PlanStatus::NoDate, None),
            ]
        );
        let c = p.counts();
        assert_eq!((c.total, c.ok, c.no_date), (4, 3, 1));
    }

    #[test]
    fn azione_segue_la_modalita() {
        let d = sample();
        let mut o = options();
        assert!(plan(d.path(), d.path(), &o)
            .rows
            .iter()
            .filter(|r| r.status == PlanStatus::Ok)
            .all(|r| r.action == PlanAction::Move));
        o.mode = Mode::Copy;
        assert!(plan(d.path(), d.path(), &o)
            .rows
            .iter()
            .filter(|r| r.status == PlanStatus::Ok)
            .all(|r| r.action == PlanAction::Copy));
    }

    #[test]
    fn filtro_per_anno() {
        let d = sample();
        let mut o = options();
        o.filters.year = Some(2024);
        let p = plan(d.path(), d.path(), &o);
        let c = p.counts();
        assert_eq!((c.ok, c.ignored, c.no_date), (2, 1, 1));
    }

    #[test]
    fn filtro_per_mese_usa_la_data_e_non_il_testo_del_nome() {
        let d = tempfile::tempdir().unwrap();
        // "03" compare nel nome ma la data è aprile: il vecchio match per sottostringa sbagliava.
        touch(&d.path().join("IMG_20240401_03.jpg"));
        touch(&d.path().join("IMG_20240315_01.jpg"));
        let mut o = options();
        o.filters.month = Some(3);
        let p = plan(d.path(), d.path(), &o);
        let r = by_name(&p);
        assert_eq!(r[0].1, PlanStatus::Ok); // 20240315
        assert_eq!(r[1].1, PlanStatus::Ignored); // 20240401
    }

    #[test]
    fn filtro_anno_e_mese_insieme() {
        let d = sample();
        let mut o = options();
        o.filters.year = Some(2024);
        o.filters.month = Some(4);
        let c = plan(d.path(), d.path(), &o).counts();
        assert_eq!((c.ok, c.ignored), (1, 2));
    }

    #[test]
    fn i_file_ignorati_conservano_la_data_per_la_visualizzazione() {
        let d = sample();
        let mut o = options();
        o.filters.year = Some(1999);
        let p = plan(d.path(), d.path(), &o);
        let ignorato = p
            .rows
            .iter()
            .find(|r| r.status == PlanStatus::Ignored)
            .unwrap();
        assert!(ignorato.date.is_some());
        assert_eq!(ignorato.action, PlanAction::Skip);
        assert_eq!(ignorato.dest_dir_rel, None);
    }

    #[test]
    fn la_struttura_scelta_si_riflette_nella_destinazione() {
        let d = sample();
        let mut o = options();
        o.layout = Layout::YearMonthNamed;
        let p = plan(d.path(), d.path(), &o);
        assert_eq!(
            p.rows[1].dest_rel().as_deref(),
            Some("2024/03 - marzo/IMG_20240315_1.jpg")
        );
        o.folder_lang = crate::model::FolderLang::Cs;
        let p = plan(d.path(), d.path(), &o);
        assert_eq!(
            p.rows[1].dest_rel().as_deref(),
            Some("2024/03 - březen/IMG_20240315_1.jpg")
        );
    }

    #[test]
    fn un_file_gia_nella_cartella_giusta_e_gia_a_posto() {
        let d = tempfile::tempdir().unwrap();
        touch(&d.path().join("2024/03/IMG_20240315_1.jpg"));
        touch(&d.path().join("2024/05/IMG_20240315_2.jpg")); // posto sbagliato
        let mut o = options();
        o.recursive = true;
        let p = plan(d.path(), d.path(), &o);
        let r = by_name(&p);
        assert_eq!(r[0].1, PlanStatus::AlreadyInPlace);
        assert_eq!(r[1].1, PlanStatus::Ok);
        assert_eq!(p.rows[0].action, PlanAction::Skip);
    }

    #[test]
    fn gia_a_posto_ignora_maiuscole_e_normalizzazione() {
        assert!(same_dir(Some(Path::new("/x/Marzo")), Path::new("/X/marzo")));
        // "ř" scomposto (r + caron) deve coincidere con "ř" composto.
        let composto = Path::new("/x/\u{0159}\u{00ed}jen");
        let scomposto = Path::new("/X/r\u{030c}i\u{0301}jen");
        assert!(same_dir(Some(composto), scomposto));
        assert!(!same_dir(Some(Path::new("/x/a")), Path::new("/x/b")));
        assert!(!same_dir(None, Path::new("/x")));
    }

    #[test]
    fn destinazione_annidata_diversa_dalla_sorgente_e_esclusa_dalla_scansione() {
        let s = Path::new("/foto");
        assert_eq!(
            scan_exclusions(s, Path::new("/foto/ordinate")),
            vec![PathBuf::from("/foto/ordinate")]
        );
        assert!(scan_exclusions(s, s).is_empty());
        assert!(scan_exclusions(s, Path::new("/altro")).is_empty());
    }

    #[test]
    fn con_destinazione_annidata_i_suoi_file_non_sono_riletti() {
        let d = tempfile::tempdir().unwrap();
        touch(&d.path().join("IMG_20240315_1.jpg"));
        touch(&d.path().join("ordinate/2024/03/IMG_20240315_9.jpg"));
        let mut o = options();
        o.recursive = true;
        let p = plan(d.path(), &d.path().join("ordinate"), &o);
        assert_eq!(by_name(&p).len(), 1);
    }

    #[test]
    fn l_annullamento_restituisce_errore() {
        let d = sample();
        let so = ScanOptions {
            recursive: false,
            filters: Default::default(),
            exclude_dirs: vec![],
        };
        let found = scan(d.path(), &so, &CancelToken::new(), |_| {}).unwrap();
        let c = CancelToken::new();
        c.cancel();
        let e =
            build_rows(found.entries, d.path(), d.path(), &options(), &c, |_, _| {}).unwrap_err();
        assert_eq!(e.code(), "cancelled");
    }

    #[test]
    fn will_run_conta_solo_cio_che_verra_eseguito() {
        let d = sample();
        let mut p = plan(d.path(), d.path(), &options());
        assert_eq!(p.counts().will_run, 3); // 3 con data; 1 senza data non conta
        p.rows[0].excluded = true;
        assert_eq!(p.counts().will_run, 2);
        p.rows[1].action = PlanAction::Skip;
        assert_eq!(p.counts().will_run, 1);
    }

    #[test]
    fn la_somma_dei_conteggi_per_stato_e_il_totale() {
        let d = sample();
        let mut o = options();
        o.filters.year = Some(2024);
        let c = plan(d.path(), d.path(), &o).counts();
        assert_eq!(
            c.ok + c.conflict + c.duplicate + c.no_date + c.ignored + c.already_in_place,
            c.total
        );
    }

    /// Misura (non asserisce) il tempo per pianificare 100.000 file sintetici.
    /// Si lancia con: `cargo test -p photo_core --release misura_100k -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn misura_100k_file() {
        let entries: Vec<FileEntry> = (0..100_000u32)
            .map(|i| FileEntry {
                id: i,
                path: PathRepr::from_path(Path::new(&format!(
                    "/sintetico/IMG_{}{:02}{:02}_{i}.jpg",
                    2000 + i % 25,
                    1 + i % 12,
                    1 + i % 28
                ))),
                kind: crate::model::MediaKind::Image,
                size: 1000,
                modified: 1_700_000_000,
            })
            .collect();
        let t = std::time::Instant::now();
        let p = build_rows(
            entries,
            Path::new("/sintetico"),
            Path::new("/sintetico"),
            &PlanOptions {
                conflict: ConflictPolicy::Rename,
                ..options()
            },
            &CancelToken::new(),
            |_, _| {},
        )
        .unwrap();
        eprintln!("100000 righe pianificate in {:?}", t.elapsed());
        assert_eq!(p.rows.len(), 100_000);
    }
}
