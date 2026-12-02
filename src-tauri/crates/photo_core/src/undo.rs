//! Annullamento di un'operazione a partire dal suo manifest.
//!
//! Per ogni operazione, in ordine inverso, si verifica che il file di destinazione
//! sia ancora quello creato (dimensione e data di modifica); poi si riporta al posto
//! originale (spostamenti) o si rimuove (copie). Non si sovrascrive mai nulla.
//! Alla fine si tolgono solo le cartelle create dall'operazione e rimaste vuote.
//! L'operazione è ripetibile: i file già tornati al loro posto non danno errore.

use crate::cancel::CancelToken;
use crate::error::{Error, Result};
use crate::exec::ProgressSink;
use crate::fsops::{map_io, move_file, FsOptions};
use crate::manifest::ManifestStore;
use crate::model::{ExecProgress, ItemError, ManifestOp, ManifestOpKind, UndoManifest, UndoReport};
use std::fs;
use std::path::Path;
use std::time::UNIX_EPOCH;

/// File che il sistema operativo crea da solo nelle cartelle; non contano come "contenuto".
const OS_JUNK: [&str; 3] = [".DS_Store", "Thumbs.db", "desktop.ini"];

/// Annulla l'operazione più recente e la segna come annullata.
pub fn undo_last(
    store: &ManifestStore,
    cancel: &CancelToken,
    sink: &mut dyn ProgressSink,
    opts: &FsOptions,
) -> Result<UndoReport> {
    let manifest = store.latest_undoable()?;
    let report = undo(&manifest, cancel, sink, opts)?;
    // Un undo interrotto resta ripetibile; uno completo (anche con errori) no.
    if !report.cancelled {
        store.mark_undone(&manifest.op_id)?;
    }
    Ok(report)
}

/// Annulla un'operazione descritta da `manifest`.
pub fn undo(
    manifest: &UndoManifest,
    cancel: &CancelToken,
    sink: &mut dyn ProgressSink,
    opts: &FsOptions,
) -> Result<UndoReport> {
    let mut report = UndoReport {
        op_id: manifest.op_id.clone(),
        ..UndoReport::default()
    };
    let mut progress = ExecProgress {
        total: manifest.ops.len() as u32,
        ..ExecProgress::default()
    };
    sink.on_progress(&progress);

    for (index, op) in manifest.ops.iter().enumerate().rev() {
        if cancel.is_cancelled() {
            report.cancelled = true;
            break;
        }
        let dst = op.dst.to_path_buf();
        progress.current = dst.file_name().map(|n| n.to_string_lossy().into_owned());
        match undo_op(op, cancel, opts) {
            Ok(Outcome::Restored) => {
                report.restored += 1;
                progress.moved += 1;
            }
            Ok(Outcome::CopyRemoved) => {
                report.removed_copies += 1;
                progress.copied += 1;
            }
            Ok(Outcome::AlreadyRestored) => {
                report.already_restored += 1;
                progress.skipped += 1;
            }
            Err(Error::Cancelled) => {
                report.cancelled = true;
                break;
            }
            Err(e) => {
                let item = ItemError {
                    id: index as u32,
                    name: progress.current.clone().unwrap_or_default(),
                    code: e.code().to_string(),
                    detail: Some(e.to_string()),
                };
                sink.on_item_error(&item);
                report.errors.push(item);
                progress.errors += 1;
            }
        }
        progress.done += 1;
        sink.on_progress(&progress);
    }

    if !report.cancelled {
        report.removed_dirs = remove_created_dirs(manifest);
    }
    Ok(report)
}

enum Outcome {
    Restored,
    CopyRemoved,
    AlreadyRestored,
}

fn undo_op(op: &ManifestOp, cancel: &CancelToken, opts: &FsOptions) -> Result<Outcome> {
    let (src, dst) = (op.src.to_path_buf(), op.dst.to_path_buf());

    let dst_meta = match fs::symlink_metadata(&dst) {
        Ok(m) => m,
        Err(_) => {
            // Un file già tornato al suo posto (undo ripreso) non è un errore.
            if op.kind == ManifestOpKind::Moved && matches_op(&src, op) {
                return Ok(Outcome::AlreadyRestored);
            }
            return Err(Error::UndoMissing);
        }
    };
    if !dst_meta.is_file() || !matches_op(&dst, op) {
        return Err(Error::UndoModified);
    }

    match op.kind {
        ManifestOpKind::Copied => {
            fs::remove_file(&dst).map_err(map_io)?;
            Ok(Outcome::CopyRemoved)
        }
        ManifestOpKind::Moved => {
            if fs::symlink_metadata(&src).is_ok() {
                return Err(Error::UndoSourceOccupied);
            }
            if let Some(parent) = src.parent() {
                fs::create_dir_all(parent).map_err(map_io)?;
            }
            move_file(&dst, &src, cancel, opts)?;
            Ok(Outcome::Restored)
        }
    }
}

/// Vero se `path` è un file regolare con dimensione e data di modifica del manifest.
fn matches_op(path: &Path, op: &ManifestOp) -> bool {
    let Ok(md) = fs::symlink_metadata(path) else {
        return false;
    };
    if !md.is_file() || md.len() != op.size {
        return false;
    }
    let secs = match md.modified().map(|t| t.duration_since(UNIX_EPOCH)) {
        Ok(Ok(d)) => d.as_secs() as i64,
        Ok(Err(e)) => -(e.duration().as_secs() as i64),
        Err(_) => return false,
    };
    secs == op.modified
}

/// Rimuove, dalla più interna alla più esterna, le cartelle create dall'operazione
/// che sono rimaste vuote (a parte i file di servizio del sistema). Restituisce
/// quante ne ha rimosse.
fn remove_created_dirs(manifest: &UndoManifest) -> u32 {
    let mut removed = 0;
    for dir in manifest.created_dirs.iter().rev() {
        let dir = dir.to_path_buf();
        if !dir.is_dir() || !only_os_junk(&dir) {
            continue;
        }
        remove_junk(&dir);
        if fs::remove_dir(&dir).is_ok() {
            removed += 1;
        }
    }
    removed
}

fn only_os_junk(dir: &Path) -> bool {
    match fs::read_dir(dir) {
        Ok(rd) => rd
            .filter_map(|e| e.ok())
            .all(|e| OS_JUNK.contains(&e.file_name().to_string_lossy().as_ref())),
        Err(_) => false,
    }
}

fn remove_junk(dir: &Path) {
    if let Ok(rd) = fs::read_dir(dir) {
        for e in rd.filter_map(|e| e.ok()) {
            if OS_JUNK.contains(&e.file_name().to_string_lossy().as_ref()) {
                let _ = fs::remove_file(e.path());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conflict::resolve;
    use crate::exec::ExecOptions;
    use crate::manifest::execute_and_record;
    use crate::model::{ConflictPolicy, Mode, PlanOptions};
    use crate::plan::{build_rows, scan_exclusions, PlanData};
    use crate::scan::{scan, ScanOptions};
    use std::collections::BTreeMap;
    use std::path::PathBuf;

    fn write(p: &Path, bytes: &[u8]) {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, bytes).unwrap();
    }

    fn plan_of(root: &Path, mode: Mode, policy: ConflictPolicy) -> PlanData {
        let o = PlanOptions {
            mtime_fallback: false,
            recursive: true,
            mode,
            conflict: policy,
            ..PlanOptions::default()
        };
        let so = ScanOptions {
            recursive: true,
            filters: o.filters.clone(),
            exclude_dirs: scan_exclusions(root, root),
        };
        let found = scan(root, &so, &CancelToken::new(), |_| {}).unwrap();
        let mut p = build_rows(
            found.entries,
            root,
            root,
            &o,
            &CancelToken::new(),
            |_, _| {},
        )
        .unwrap();
        resolve(&mut p, &CancelToken::new()).unwrap();
        p
    }

    /// Fotografia di una cartella: ogni percorso relativo con l'hash del contenuto
    /// (le cartelle hanno `None`).
    fn snapshot(root: &Path) -> BTreeMap<PathBuf, Option<[u8; 32]>> {
        let mut map = BTreeMap::new();
        for e in walkdir::WalkDir::new(root).min_depth(1) {
            let e = e.unwrap();
            let rel = e.path().strip_prefix(root).unwrap().to_path_buf();
            let hash = e
                .file_type()
                .is_file()
                .then(|| *blake3::hash(&fs::read(e.path()).unwrap()).as_bytes());
            map.insert(rel, hash);
        }
        map
    }

    struct Setup {
        root: tempfile::TempDir,
        _data: tempfile::TempDir,
        store: ManifestStore,
    }

    fn setup() -> Setup {
        let data = tempfile::tempdir().unwrap();
        Setup {
            root: tempfile::tempdir().unwrap(),
            store: ManifestStore::new(data.path()),
            _data: data,
        }
    }

    fn organize(s: &Setup, mode: Mode, policy: ConflictPolicy) -> crate::exec::ExecOutcome {
        let p = plan_of(s.root.path(), mode, policy);
        execute_and_record(
            &p,
            &s.store,
            &CancelToken::new(),
            &mut (),
            &ExecOptions::default(),
        )
        .unwrap()
        .outcome
    }

    fn undo_it(s: &Setup) -> UndoReport {
        undo_last(
            &s.store,
            &CancelToken::new(),
            &mut (),
            &FsOptions::default(),
        )
        .unwrap()
    }

    #[test]
    fn organizza_e_annulla_riporta_lo_stato_identico() {
        let s = setup();
        write(&s.root.path().join("IMG_20240315_1.jpg"), b"uno");
        write(&s.root.path().join("IMG_20230102_2.jpg"), b"due");
        write(&s.root.path().join("sub/IMG_20240316_3.jpg"), b"tre");
        write(&s.root.path().join("note.txt"), b"non toccare");
        let prima = snapshot(s.root.path());

        let out = organize(&s, Mode::Move, ConflictPolicy::Rename);
        assert_eq!(out.report.moved, 3);
        assert_ne!(snapshot(s.root.path()), prima);

        let r = undo_it(&s);
        assert_eq!((r.restored, r.removed_copies), (3, 0));
        assert!(r.errors.is_empty() && !r.cancelled);
        assert!(r.removed_dirs >= 3);
        assert_eq!(snapshot(s.root.path()), prima);
    }

    #[test]
    fn annullare_due_volte_non_ripete_l_operazione() {
        let s = setup();
        write(&s.root.path().join("IMG_20240315_1.jpg"), b"uno");
        organize(&s, Mode::Move, ConflictPolicy::Rename);
        undo_it(&s);
        let e = undo_last(
            &s.store,
            &CancelToken::new(),
            &mut (),
            &FsOptions::default(),
        )
        .unwrap_err();
        assert_eq!(e.code(), "nothing_to_undo");
    }

    #[test]
    fn annulla_una_copia_rimuovendo_solo_la_copia() {
        let s = setup();
        write(&s.root.path().join("IMG_20240315_1.jpg"), b"uno");
        let prima = snapshot(s.root.path());
        organize(&s, Mode::Copy, ConflictPolicy::Rename);
        let r = undo_it(&s);
        assert_eq!((r.restored, r.removed_copies), (0, 1));
        assert_eq!(snapshot(s.root.path()), prima);
    }

    #[test]
    fn i_file_rinominati_per_un_conflitto_tornano_al_nome_originale() {
        let s = setup();
        write(&s.root.path().join("IMG_20240315_1.jpg"), b"nuovo!");
        write(
            &s.root.path().join("2024/03/IMG_20240315_1.jpg"),
            b"vecchio",
        );
        let prima = snapshot(s.root.path());
        organize(&s, Mode::Move, ConflictPolicy::Rename);
        assert!(s
            .root
            .path()
            .join("2024/03/IMG_20240315_1 (1).jpg")
            .exists());
        undo_it(&s);
        assert_eq!(snapshot(s.root.path()), prima);
    }

    #[test]
    fn un_file_modificato_dopo_l_operazione_non_si_tocca() {
        let s = setup();
        write(&s.root.path().join("IMG_20240315_1.jpg"), b"uno");
        write(&s.root.path().join("IMG_20240316_2.jpg"), b"due");
        organize(&s, Mode::Move, ConflictPolicy::Rename);
        // L'utente modifica un file già organizzato (cambia la dimensione).
        fs::write(
            s.root.path().join("2024/03/IMG_20240315_1.jpg"),
            b"modificato dall'utente",
        )
        .unwrap();
        let r = undo_it(&s);
        assert_eq!(r.restored, 1);
        assert_eq!(r.errors.len(), 1);
        assert_eq!(r.errors[0].code, "undo_modified");
        assert_eq!(
            fs::read(s.root.path().join("2024/03/IMG_20240315_1.jpg")).unwrap(),
            b"modificato dall'utente"
        );
        // La cartella contiene ancora un file: non si rimuove.
        assert!(s.root.path().join("2024/03").is_dir());
    }

    #[test]
    fn se_la_posizione_originale_e_occupata_non_si_sovrascrive() {
        let s = setup();
        write(&s.root.path().join("IMG_20240315_1.jpg"), b"originale");
        organize(&s, Mode::Move, ConflictPolicy::Rename);
        write(
            &s.root.path().join("IMG_20240315_1.jpg"),
            b"arrivato nel frattempo",
        );
        let r = undo_it(&s);
        assert_eq!(r.restored, 0);
        assert_eq!(r.errors[0].code, "undo_source_occupied");
        assert_eq!(
            fs::read(s.root.path().join("IMG_20240315_1.jpg")).unwrap(),
            b"arrivato nel frattempo"
        );
        assert_eq!(
            fs::read(s.root.path().join("2024/03/IMG_20240315_1.jpg")).unwrap(),
            b"originale"
        );
    }

    #[test]
    fn un_file_cancellato_dall_utente_e_segnalato() {
        let s = setup();
        write(&s.root.path().join("IMG_20240315_1.jpg"), b"uno");
        organize(&s, Mode::Move, ConflictPolicy::Rename);
        fs::remove_file(s.root.path().join("2024/03/IMG_20240315_1.jpg")).unwrap();
        let r = undo_it(&s);
        assert_eq!(r.errors[0].code, "undo_missing");
    }

    #[test]
    fn la_cartella_originale_rimossa_viene_ricreata() {
        let s = setup();
        write(&s.root.path().join("sub/IMG_20240315_1.jpg"), b"uno");
        organize(&s, Mode::Move, ConflictPolicy::Rename);
        fs::remove_dir(s.root.path().join("sub")).unwrap();
        let r = undo_it(&s);
        assert_eq!(r.restored, 1);
        assert!(s.root.path().join("sub/IMG_20240315_1.jpg").exists());
    }

    #[test]
    fn le_cartelle_preesistenti_non_si_rimuovono() {
        let s = setup();
        fs::create_dir_all(s.root.path().join("2024")).unwrap();
        write(&s.root.path().join("IMG_20240315_1.jpg"), b"uno");
        organize(&s, Mode::Move, ConflictPolicy::Rename);
        let r = undo_it(&s);
        assert!(
            s.root.path().join("2024").is_dir(),
            "la cartella 2024 esisteva prima"
        );
        assert!(!s.root.path().join("2024/03").exists());
        assert_eq!(r.removed_dirs, 1);
    }

    #[test]
    fn un_file_aggiunto_dall_utente_nella_cartella_creata_la_conserva() {
        let s = setup();
        write(&s.root.path().join("IMG_20240315_1.jpg"), b"uno");
        organize(&s, Mode::Move, ConflictPolicy::Rename);
        write(&s.root.path().join("2024/03/mio.txt"), b"mio");
        undo_it(&s);
        assert!(s.root.path().join("2024/03/mio.txt").exists());
        assert!(s.root.path().join("IMG_20240315_1.jpg").exists());
    }

    #[test]
    fn i_file_di_servizio_del_sistema_non_impediscono_di_rimuovere_la_cartella() {
        let s = setup();
        write(&s.root.path().join("IMG_20240315_1.jpg"), b"uno");
        organize(&s, Mode::Move, ConflictPolicy::Rename);
        write(&s.root.path().join("2024/03/.DS_Store"), b"x");
        undo_it(&s);
        assert!(!s.root.path().join("2024").exists());
    }

    #[test]
    fn l_undo_interrotto_si_puo_riprendere() {
        let s = setup();
        for n in 1..=4 {
            write(&s.root.path().join(format!("IMG_2024031{n}_{n}.jpg")), b"x");
        }
        let prima = snapshot(s.root.path());
        organize(&s, Mode::Move, ConflictPolicy::Rename);

        struct CancelAfter(CancelToken, u32);
        impl ProgressSink for CancelAfter {
            fn on_progress(&mut self, p: &ExecProgress) {
                if p.done == self.1 {
                    self.0.cancel();
                }
            }
        }
        let c = CancelToken::new();
        let r1 = undo_last(
            &s.store,
            &c,
            &mut CancelAfter(c.clone(), 2),
            &FsOptions::default(),
        )
        .unwrap();
        assert!(r1.cancelled);
        assert_eq!(r1.restored, 2);
        // Non è stato marcato come annullato: si può riprendere.
        let r2 = undo_it(&s);
        assert_eq!(r2.restored, 2);
        assert_eq!(r2.already_restored, 2);
        assert!(r2.errors.is_empty());
        assert_eq!(snapshot(s.root.path()), prima);
    }

    #[test]
    fn il_fallback_per_volumi_diversi_ripristina_come_l_hard_link() {
        let s = setup();
        write(&s.root.path().join("IMG_20240315_1.jpg"), b"uno");
        let prima = snapshot(s.root.path());
        organize(&s, Mode::Move, ConflictPolicy::Rename);
        let opts = FsOptions {
            force_copy_fallback: true,
        };
        let r = undo_last(&s.store, &CancelToken::new(), &mut (), &opts).unwrap();
        assert_eq!(r.restored, 1);
        assert_eq!(snapshot(s.root.path()), prima);
    }

    #[test]
    fn senza_nulla_da_annullare_da_errore_chiaro() {
        let s = setup();
        let e = undo_last(
            &s.store,
            &CancelToken::new(),
            &mut (),
            &FsOptions::default(),
        )
        .unwrap_err();
        assert_eq!(e.code(), "nothing_to_undo");
    }

    #[test]
    fn l_avanzamento_dell_undo_arriva_al_totale() {
        let s = setup();
        for n in 1..=3 {
            write(&s.root.path().join(format!("IMG_2024031{n}_{n}.jpg")), b"x");
        }
        organize(&s, Mode::Move, ConflictPolicy::Rename);
        struct Last(Option<ExecProgress>);
        impl ProgressSink for Last {
            fn on_progress(&mut self, p: &ExecProgress) {
                self.0 = Some(p.clone());
            }
        }
        let mut last = Last(None);
        undo_last(
            &s.store,
            &CancelToken::new(),
            &mut last,
            &FsOptions::default(),
        )
        .unwrap();
        let p = last.0.unwrap();
        assert_eq!((p.done, p.total, p.moved), (3, 3, 3));
    }
}
