//! Test end-to-end del dominio: scansione → anteprima → esecuzione → undo, su cartelle
//! temporanee, usando solo l'API pubblica di `photo_core` (come fa l'app Tauri).

#[path = "../src/date/fixtures.rs"]
mod fixtures;

use photo_core::cancel::CancelToken;
use photo_core::conflict::resolve;
use photo_core::exec::{ExecOptions, ProgressSink};
use photo_core::fsops::FsOptions;
use photo_core::manifest::{execute_and_record, ManifestStore};
use photo_core::model::{
    ConflictPolicy, ExecProgress, FolderLang, Layout, Mode, PlanOptions, PlanQuery, PlanStatus,
};
use photo_core::plan::{build_rows, scan_exclusions, PlanData};
use photo_core::scan::{scan, ScanOptions};
use photo_core::undo::undo_last;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

fn write(p: &Path, bytes: &[u8]) {
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, bytes).unwrap();
}

/// Ogni percorso relativo con l'hash del contenuto (`None` per le cartelle).
fn snapshot(root: &Path) -> BTreeMap<PathBuf, Option<[u8; 32]>> {
    let mut map = BTreeMap::new();
    for e in walkdir_files(root) {
        let rel = e.strip_prefix(root).unwrap().to_path_buf();
        let hash = e
            .is_file()
            .then(|| *blake3::hash(&fs::read(&e).unwrap()).as_bytes());
        map.insert(rel, hash);
    }
    map
}

fn walkdir_files(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir).unwrap() {
            let p = entry.unwrap().path();
            out.push(p.clone());
            if p.is_dir() {
                stack.push(p);
            }
        }
    }
    out
}

fn preview(root: &Path, options: &PlanOptions) -> PlanData {
    let scan_opts = ScanOptions {
        recursive: options.recursive,
        filters: options.filters.clone(),
        exclude_dirs: scan_exclusions(root, root),
    };
    let found = scan(root, &scan_opts, &CancelToken::new(), |_| {}).unwrap();
    let mut plan = build_rows(
        found.entries,
        root,
        root,
        options,
        &CancelToken::new(),
        |_, _| {},
    )
    .unwrap();
    resolve(&mut plan, &CancelToken::new()).unwrap();
    plan
}

fn options(mode: Mode) -> PlanOptions {
    PlanOptions {
        mtime_fallback: false,
        recursive: true,
        mode,
        conflict: ConflictPolicy::Rename,
        ..PlanOptions::default()
    }
}

/// Una cartella realistica: data da EXIF, da nome, senza data, duplicati e conflitti.
fn build_library(root: &Path) {
    let exif = fixtures::tiff_with_dates(&[(0x9003, "2022:07:04 18:30:00")]);
    write(&root.join("photo_exif.jpg"), &fixtures::jpeg(&exif));
    // Il nome dice 2024, l'EXIF dice 2022: deve vincere l'EXIF.
    write(
        &root.join("IMG_20240101_000000.jpg"),
        &fixtures::jpeg(&exif),
    );
    write(&root.join("IMG_20240315_101500.jpg"), b"contenuto-A");
    // Stesso nome in due cartelle, e in 2024/03 c'è già un file diverso: due conflitti.
    write(&root.join("sub/IMG_20240315_101500.jpg"), b"contenuto-A");
    write(
        &root.join("2024/03/IMG_20240315_101500.jpg"),
        b"gia-presente-diverso",
    );
    // Un file identico a uno già in 2024/03: duplicato.
    write(&root.join("sub/IMG_20240316_000001.jpg"), b"contenuto-B");
    write(
        &root.join("2024/03/IMG_20240316_000001.jpg"),
        b"contenuto-B",
    );
    write(&root.join("VID_20240102_080000.mp4"), b"video-finto");
    write(&root.join("PXL_20231231_235959.png"), b"png-finto");
    write(&root.join("senza_data.jpg"), b"nessuna data");
    write(&root.join("note.txt"), b"non e' un file multimediale");
}

struct Env {
    root: tempfile::TempDir,
    data: tempfile::TempDir,
}

fn env() -> Env {
    Env {
        root: tempfile::tempdir().unwrap(),
        data: tempfile::tempdir().unwrap(),
    }
}

fn run(env: &Env, plan: &PlanData) -> photo_core::manifest::RecordedOutcome {
    let store = ManifestStore::new(env.data.path());
    execute_and_record(
        plan,
        &store,
        &CancelToken::new(),
        &mut (),
        &ExecOptions::default(),
    )
    .unwrap()
}

#[test]
fn anteprima_esecuzione_undo_su_una_cartella_realistica() {
    let env = env();
    build_library(env.root.path());
    let initial = snapshot(env.root.path());

    // --- Anteprima: nessuna modifica al disco.
    let mut plan = preview(env.root.path(), &options(Mode::Move));
    assert_eq!(
        snapshot(env.root.path()),
        initial,
        "l'anteprima non deve toccare il disco"
    );
    let c = plan.counts();
    assert_eq!(c.total, 10, "note.txt non è un file multimediale: {c:?}");
    assert_eq!((c.no_date, c.duplicate, c.conflict), (1, 1, 2), "{c:?}");
    assert_eq!((c.ok, c.already_in_place), (4, 2), "{c:?}");

    // La fonte della data è indicata riga per riga.
    let page = plan.query(&PlanQuery::default(), 0, 100);
    let exif_row = page
        .items
        .iter()
        .find(|i| i.name == "IMG_20240101_000000.jpg")
        .unwrap();
    assert_eq!(
        exif_row.dest_rel.as_deref(),
        Some("2022/07/IMG_20240101_000000.jpg")
    );
    assert_eq!(
        exif_row.date.unwrap().source,
        photo_core::model::DateSource::Exif,
        "l'EXIF vince sul nome del file"
    );

    // --- Esecuzione.
    let rec = run(&env, &plan);
    let r = &rec.outcome.report;
    assert_eq!((r.moved, r.duplicates, r.skipped), (6, 1, 0), "{r:?}");
    assert!(r.errors.is_empty() && !r.cancelled);
    assert!(rec.save_error.is_none());
    let root = env.root.path();
    assert!(root.join("2022/07/photo_exif.jpg").is_file());
    assert!(root.join("2022/07/IMG_20240101_000000.jpg").is_file());
    assert!(root.join("2023/12/PXL_20231231_235959.png").is_file());
    assert!(root.join("2024/01/VID_20240102_080000.mp4").is_file());
    // Il conflitto con un file diverso è stato rinominato, il preesistente è intatto.
    assert_eq!(
        fs::read(root.join("2024/03/IMG_20240315_101500.jpg")).unwrap(),
        b"gia-presente-diverso"
    );
    assert_eq!(
        fs::read(root.join("2024/03/IMG_20240315_101500 (1).jpg")).unwrap(),
        b"contenuto-A"
    );
    assert_eq!(
        fs::read(root.join("2024/03/IMG_20240315_101500 (2).jpg")).unwrap(),
        b"contenuto-A"
    );
    // Il duplicato non è stato toccato, il file senza data e il .txt restano dove erano.
    assert!(root.join("sub/IMG_20240316_000001.jpg").is_file());
    assert!(root.join("senza_data.jpg").is_file());
    assert!(root.join("note.txt").is_file());

    // --- Undo, con un nuovo ManifestStore come dopo la chiusura dell'app.
    let reopened = ManifestStore::new(env.data.path());
    assert_eq!(reopened.list().len(), 1, "il manifest è su disco");
    let u = undo_last(
        &reopened,
        &CancelToken::new(),
        &mut (),
        &FsOptions::default(),
    )
    .unwrap();
    assert_eq!(u.restored, 6);
    assert!(u.errors.is_empty(), "{:?}", u.errors);
    assert_eq!(
        snapshot(root),
        initial,
        "lo stato iniziale deve tornare identico"
    );
    assert_eq!(
        undo_last(
            &reopened,
            &CancelToken::new(),
            &mut (),
            &FsOptions::default()
        )
        .unwrap_err()
        .code(),
        "nothing_to_undo"
    );
}

#[test]
fn copia_e_undo_lasciano_gli_originali_intatti() {
    let env = env();
    build_library(env.root.path());
    let initial = snapshot(env.root.path());
    let plan = preview(env.root.path(), &options(Mode::Copy));
    let rec = run(&env, &plan);
    assert_eq!(rec.outcome.report.copied, 6);
    // Gli originali ci sono ancora tutti.
    for (path, _) in initial.iter().filter(|(p, _)| p.extension().is_some()) {
        assert!(env.root.path().join(path).exists(), "{path:?}");
    }
    let store = ManifestStore::new(env.data.path());
    let u = undo_last(&store, &CancelToken::new(), &mut (), &FsOptions::default()).unwrap();
    assert_eq!(u.removed_copies, 6);
    assert_eq!(snapshot(env.root.path()), initial);
}

#[test]
fn esecuzione_annullata_a_meta_e_poi_ripristinata() {
    let env = env();
    build_library(env.root.path());
    let initial = snapshot(env.root.path());
    let plan = preview(env.root.path(), &options(Mode::Move));

    struct CancelAfter(CancelToken, u32);
    impl ProgressSink for CancelAfter {
        fn on_progress(&mut self, p: &ExecProgress) {
            if p.done == self.1 {
                self.0.cancel();
            }
        }
    }
    let store = ManifestStore::new(env.data.path());
    let cancel = CancelToken::new();
    let rec = execute_and_record(
        &plan,
        &store,
        &cancel,
        &mut CancelAfter(cancel.clone(), 3),
        &ExecOptions::default(),
    )
    .unwrap();
    assert!(rec.outcome.report.cancelled);
    let done = rec.outcome.manifest.ops.len();
    assert!((1..6).contains(&done), "fatti: {done}");
    assert_ne!(snapshot(env.root.path()), initial);
    // Nessun file temporaneo residuo.
    assert!(walkdir_files(env.root.path())
        .iter()
        .all(|p| !p.to_string_lossy().ends_with(".photoorganizer-tmp")));

    let u = undo_last(&store, &CancelToken::new(), &mut (), &FsOptions::default()).unwrap();
    assert_eq!(u.restored as usize, done);
    assert_eq!(snapshot(env.root.path()), initial);
}

#[test]
fn righe_escluse_nell_anteprima_non_vengono_eseguite() {
    let env = env();
    build_library(env.root.path());
    let mut plan = preview(env.root.path(), &options(Mode::Move));
    let q = PlanQuery {
        status: Some(PlanStatus::Ok),
        text: Some("PXL_".into()),
        ..PlanQuery::default()
    };
    plan.set_excluded(&photo_core::model::ExcludeTarget::Matching(q), true);
    let rec = run(&env, &plan);
    assert_eq!(rec.outcome.report.skipped, 1);
    assert!(env.root.path().join("PXL_20231231_235959.png").is_file());
    assert!(!env.root.path().join("2023").exists());
}

#[test]
fn struttura_ceca_con_nomi_dei_mesi() {
    let env = env();
    write(&env.root.path().join("IMG_20240315_101500.jpg"), b"x");
    let mut o = options(Mode::Move);
    o.layout = Layout::YearMonthNamed;
    o.folder_lang = FolderLang::Cs;
    let plan = preview(env.root.path(), &o);
    run(&env, &plan);
    assert!(env
        .root
        .path()
        .join("2024/03 - březen/IMG_20240315_101500.jpg")
        .is_file());
}

#[test]
fn riorganizzare_una_cartella_gia_organizzata_non_cambia_nulla() {
    let env = env();
    build_library(env.root.path());
    let first = preview(env.root.path(), &options(Mode::Move));
    run(&env, &first);
    let after_first = snapshot(env.root.path());

    let second = preview(env.root.path(), &options(Mode::Move));
    let c = second.counts();
    // Restano solo il file senza data, il duplicato rimasto in sub/ (che ora collide
    // con un file identico) e quelli già a posto.
    assert_eq!(c.ok, 0, "{c:?}");
    let rec = run(&env, &second);
    assert_eq!(rec.outcome.report.moved, 0);
    assert!(
        rec.manifest_path.is_none(),
        "nessuna modifica, nessun manifest"
    );
    assert_eq!(snapshot(env.root.path()), after_first);
}
