//! Conflitti e duplicati (R7).
//!
//! Dopo la pianificazione, ogni riga `Ok` vuole creare un file in una cartella di
//! destinazione. Se quel percorso è già occupato (sul disco o da un'altra riga del
//! piano) si decide:
//!
//! 1. stesso contenuto (dimensione e hash BLAKE3) → `Duplicate`, si salta;
//! 2. contenuto diverso → `Conflict`: si salta o si rinomina con ` (1)`, ` (2)`, ...
//!    secondo la politica scelta.
//!
//! Nessun file viene mai sovrascritto. L'hash si calcola solo a dimensioni uguali.
//! Prima di scrivere, l'esecuzione ricontrolla comunque il disco (`exec.rs`).

use crate::cancel::CancelToken;
use crate::error::{Error, Result};
use crate::hashing::same_content;
use crate::model::{ConflictPolicy, Mode, PlanAction, PlanStatus};
use crate::plan::{rel_to_path, PlanData, PlanRow};
use rayon::prelude::*;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use unicode_normalization::UnicodeNormalization;

/// Applica la politica dei conflitti al piano, modificando le righe in sede.
pub fn resolve(plan: &mut PlanData, cancel: &CancelToken) -> Result<()> {
    let dest = plan.dest.clone();
    let policy = plan.options.conflict;
    let mode = plan.options.mode;

    let targets: Vec<Option<PathBuf>> = plan.rows.iter().map(|r| target_path(&dest, r)).collect();

    // Confronti sul disco in parallelo: sono i più costosi e non dipendono dall'ordine.
    let prefetched = prefetch_disk_matches(&plan.rows, &targets, cancel)?;

    let mut claimed: HashMap<String, usize> = HashMap::new();
    for idx in 0..plan.rows.len() {
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        let Some(target) = &targets[idx] else {
            continue;
        };
        let key = path_key(target);
        let on_disk = fs::symlink_metadata(target).is_ok();
        let same = if on_disk {
            match prefetched.get(&idx) {
                Some(s) => Some(*s),
                None => Some(false),
            }
        } else if let Some(&other) = claimed.get(&key) {
            let a = plan.rows[other].source_path();
            let b = plan.rows[idx].source_path();
            match same_content(&a, &b, cancel) {
                Ok(s) => Some(s),
                Err(Error::Cancelled) => return Err(Error::Cancelled),
                Err(_) => Some(false),
            }
        } else {
            None
        };

        match same {
            None => {
                claimed.insert(key, idx);
            }
            Some(true) => {
                let row = &mut plan.rows[idx];
                row.status = PlanStatus::Duplicate;
                row.action = PlanAction::Skip;
            }
            Some(false) => match policy {
                ConflictPolicy::Skip => {
                    let row = &mut plan.rows[idx];
                    row.status = PlanStatus::Conflict;
                    row.action = PlanAction::Skip;
                }
                ConflictPolicy::Rename => {
                    let dir = target.parent().map(Path::to_path_buf).unwrap_or_default();
                    let name = plan.rows[idx].dest_name.clone();
                    match free_name(&name, &dir, &claimed) {
                        Some(new_name) => {
                            claimed.insert(path_key(&dir.join(&new_name)), idx);
                            let row = &mut plan.rows[idx];
                            row.dest_name = new_name;
                            row.status = PlanStatus::Conflict;
                            row.action = match mode {
                                Mode::Move => PlanAction::RenameThenMove,
                                Mode::Copy => PlanAction::RenameThenCopy,
                            };
                        }
                        None => {
                            let row = &mut plan.rows[idx];
                            row.status = PlanStatus::Conflict;
                            row.action = PlanAction::Skip;
                        }
                    }
                }
            },
        }
    }
    plan.view = None;
    Ok(())
}

fn target_path(dest: &Path, row: &PlanRow) -> Option<PathBuf> {
    if row.status != PlanStatus::Ok {
        return None;
    }
    let dir = row.dest_dir_rel.as_ref()?;
    Some(dest.join(rel_to_path(dir)).join(&row.dest_name))
}

/// Per le righe il cui bersaglio esiste già con la stessa dimensione, calcola in
/// parallelo se il contenuto coincide. Errori di lettura valgono "diverso".
fn prefetch_disk_matches(
    rows: &[PlanRow],
    targets: &[Option<PathBuf>],
    cancel: &CancelToken,
) -> Result<HashMap<usize, bool>> {
    let candidates: Vec<usize> = (0..rows.len())
        .filter(|&i| {
            targets[i]
                .as_ref()
                .and_then(|t| fs::symlink_metadata(t).ok())
                .is_some_and(|m| m.is_file() && m.len() == rows[i].entry.size)
        })
        .collect();

    let results: Vec<Result<(usize, bool)>> = candidates
        .par_iter()
        .map(|&i| {
            let target = targets[i].as_ref().expect("candidato con bersaglio");
            match same_content(&rows[i].source_path(), target, cancel) {
                Ok(s) => Ok((i, s)),
                Err(Error::Cancelled) => Err(Error::Cancelled),
                Err(_) => Ok((i, false)),
            }
        })
        .collect();

    let mut map = HashMap::new();
    for r in results {
        let (i, same) = r?;
        map.insert(i, same);
    }
    Ok(map)
}

/// Primo nome libero `stem (n).ext` in `dir`, libero sul disco e nel piano.
pub(crate) fn free_name(
    name: &str,
    dir: &Path,
    claimed: &HashMap<String, usize>,
) -> Option<String> {
    let (stem, ext) = split_name(name);
    let taken: HashSet<&String> = claimed.keys().collect();
    (1..=10_000).find_map(|n| {
        let candidate = format!("{stem} ({n}){ext}");
        let full = dir.join(&candidate);
        let free = fs::symlink_metadata(&full).is_err() && !taken.contains(&path_key(&full));
        free.then_some(candidate)
    })
}

/// Divide `IMG.jpg` in (`IMG`, `.jpg`). Un nome che inizia con il punto non ha estensione.
fn split_name(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        Some(i) if i > 0 => (&name[..i], &name[i..]),
        _ => (name, ""),
    }
}

/// Chiave di confronto dei percorsi: senza distinzione di maiuscole e in forma NFC,
/// perché su Windows e macOS due nomi che differiscono così sono lo stesso file.
fn path_key(p: &Path) -> String {
    p.to_string_lossy().nfc().collect::<String>().to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::PlanOptions;
    use crate::plan::{build_rows, scan_exclusions};
    use crate::scan::{scan, ScanOptions};

    fn write(p: &Path, bytes: &[u8]) {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, bytes).unwrap();
    }

    fn opts(policy: ConflictPolicy) -> PlanOptions {
        PlanOptions {
            mtime_fallback: false,
            conflict: policy,
            recursive: true,
            ..PlanOptions::default()
        }
    }

    fn planned(root: &Path, o: &PlanOptions) -> PlanData {
        let so = ScanOptions {
            recursive: o.recursive,
            filters: o.filters.clone(),
            exclude_dirs: scan_exclusions(root, root),
        };
        let found = scan(root, &so, &CancelToken::new(), |_| {}).unwrap();
        let mut p =
            build_rows(found.entries, root, root, o, &CancelToken::new(), |_, _| {}).unwrap();
        resolve(&mut p, &CancelToken::new()).unwrap();
        p
    }

    fn row<'a>(p: &'a PlanData, name: &str) -> &'a PlanRow {
        p.rows
            .iter()
            .find(|r| r.to_item().name == name && r.status != PlanStatus::AlreadyInPlace)
            .unwrap_or_else(|| panic!("riga {name} non trovata"))
    }

    #[test]
    fn senza_conflitti_le_righe_restano_ok() {
        let d = tempfile::tempdir().unwrap();
        write(&d.path().join("IMG_20240315_1.jpg"), b"a");
        let p = planned(d.path(), &opts(ConflictPolicy::Rename));
        assert_eq!(p.rows[0].status, PlanStatus::Ok);
        assert_eq!(p.rows[0].action, PlanAction::Move);
    }

    #[test]
    fn destinazione_occupata_con_contenuto_diverso_si_rinomina() {
        let d = tempfile::tempdir().unwrap();
        write(&d.path().join("IMG_20240315_1.jpg"), b"nuovo!");
        write(&d.path().join("2024/03/IMG_20240315_1.jpg"), b"vecchio");
        let p = planned(d.path(), &opts(ConflictPolicy::Rename));
        let r = row(&p, "IMG_20240315_1.jpg");
        assert_eq!(r.status, PlanStatus::Conflict);
        assert_eq!(r.action, PlanAction::RenameThenMove);
        assert_eq!(
            r.dest_rel().as_deref(),
            Some("2024/03/IMG_20240315_1 (1).jpg")
        );
    }

    #[test]
    fn il_suffisso_salta_i_nomi_gia_presi() {
        let d = tempfile::tempdir().unwrap();
        write(&d.path().join("IMG_20240315_1.jpg"), b"nuovo!");
        write(&d.path().join("2024/03/IMG_20240315_1.jpg"), b"v0");
        write(&d.path().join("2024/03/IMG_20240315_1 (1).jpg"), b"v1");
        let p = planned(d.path(), &opts(ConflictPolicy::Rename));
        let r = row(&p, "IMG_20240315_1.jpg");
        assert_eq!(
            r.dest_rel().as_deref(),
            Some("2024/03/IMG_20240315_1 (2).jpg")
        );
    }

    #[test]
    fn politica_salta_non_rinomina() {
        let d = tempfile::tempdir().unwrap();
        write(&d.path().join("IMG_20240315_1.jpg"), b"nuovo!");
        write(&d.path().join("2024/03/IMG_20240315_1.jpg"), b"vecchio");
        let p = planned(d.path(), &opts(ConflictPolicy::Skip));
        let r = row(&p, "IMG_20240315_1.jpg");
        assert_eq!(r.status, PlanStatus::Conflict);
        assert_eq!(r.action, PlanAction::Skip);
        assert_eq!(r.dest_name, "IMG_20240315_1.jpg");
    }

    #[test]
    fn contenuto_identico_e_un_duplicato_con_qualsiasi_politica() {
        for policy in [ConflictPolicy::Skip, ConflictPolicy::Rename] {
            let d = tempfile::tempdir().unwrap();
            write(&d.path().join("IMG_20240315_1.jpg"), b"stesso");
            write(&d.path().join("2024/03/IMG_20240315_1.jpg"), b"stesso");
            let p = planned(d.path(), &opts(policy));
            let r = row(&p, "IMG_20240315_1.jpg");
            assert_eq!(r.status, PlanStatus::Duplicate, "{policy:?}");
            assert_eq!(r.action, PlanAction::Skip);
        }
    }

    #[test]
    fn stessa_dimensione_ma_contenuto_diverso_e_un_conflitto() {
        let d = tempfile::tempdir().unwrap();
        write(&d.path().join("IMG_20240315_1.jpg"), b"aaaa");
        write(&d.path().join("2024/03/IMG_20240315_1.jpg"), b"aaab");
        let p = planned(d.path(), &opts(ConflictPolicy::Rename));
        assert_eq!(row(&p, "IMG_20240315_1.jpg").status, PlanStatus::Conflict);
    }

    #[test]
    fn due_file_del_piano_sulla_stessa_destinazione() {
        let d = tempfile::tempdir().unwrap();
        write(&d.path().join("a/IMG_20240315_1.jpg"), b"uno");
        write(&d.path().join("b/IMG_20240315_1.jpg"), b"altro!");
        let p = planned(d.path(), &opts(ConflictPolicy::Rename));
        assert_eq!(p.rows[0].status, PlanStatus::Ok);
        assert_eq!(p.rows[0].dest_name, "IMG_20240315_1.jpg");
        assert_eq!(p.rows[1].status, PlanStatus::Conflict);
        assert_eq!(p.rows[1].dest_name, "IMG_20240315_1 (1).jpg");
    }

    #[test]
    fn due_file_identici_del_piano_il_secondo_e_un_duplicato() {
        let d = tempfile::tempdir().unwrap();
        write(&d.path().join("a/IMG_20240315_1.jpg"), b"uguale");
        write(&d.path().join("b/IMG_20240315_1.jpg"), b"uguale");
        let p = planned(d.path(), &opts(ConflictPolicy::Rename));
        assert_eq!(p.rows[0].status, PlanStatus::Ok);
        assert_eq!(p.rows[1].status, PlanStatus::Duplicate);
    }

    #[test]
    fn tre_file_con_lo_stesso_nome_ricevono_suffissi_distinti() {
        let d = tempfile::tempdir().unwrap();
        write(&d.path().join("a/IMG_20240315_1.jpg"), b"1");
        write(&d.path().join("b/IMG_20240315_1.jpg"), b"22");
        write(&d.path().join("c/IMG_20240315_1.jpg"), b"333");
        let p = planned(d.path(), &opts(ConflictPolicy::Rename));
        let names: Vec<&str> = p.rows.iter().map(|r| r.dest_name.as_str()).collect();
        assert_eq!(
            names,
            [
                "IMG_20240315_1.jpg",
                "IMG_20240315_1 (1).jpg",
                "IMG_20240315_1 (2).jpg"
            ]
        );
    }

    #[test]
    fn nomi_che_differiscono_solo_per_le_maiuscole_sono_in_conflitto() {
        let d = tempfile::tempdir().unwrap();
        write(&d.path().join("a/IMG_20240315_1.JPG"), b"uno");
        write(&d.path().join("b/img_20240315_1.jpg"), b"altro!");
        let p = planned(d.path(), &opts(ConflictPolicy::Rename));
        assert_eq!(p.rows[0].status, PlanStatus::Ok);
        assert_eq!(p.rows[1].status, PlanStatus::Conflict);
    }

    #[test]
    fn il_resolve_non_modifica_il_disco() {
        let d = tempfile::tempdir().unwrap();
        write(&d.path().join("IMG_20240315_1.jpg"), b"nuovo!");
        write(&d.path().join("2024/03/IMG_20240315_1.jpg"), b"vecchio");
        let _ = planned(d.path(), &opts(ConflictPolicy::Rename));
        assert_eq!(
            fs::read(d.path().join("IMG_20240315_1.jpg")).unwrap(),
            b"nuovo!"
        );
        assert_eq!(
            fs::read(d.path().join("2024/03/IMG_20240315_1.jpg")).unwrap(),
            b"vecchio"
        );
        assert!(!d.path().join("2024/03/IMG_20240315_1 (1).jpg").exists());
    }

    #[test]
    fn le_righe_non_ok_non_sono_toccate() {
        let d = tempfile::tempdir().unwrap();
        write(&d.path().join("senza_data.jpg"), b"x");
        let p = planned(d.path(), &opts(ConflictPolicy::Rename));
        assert_eq!(p.rows[0].status, PlanStatus::NoDate);
    }

    #[test]
    fn l_annullamento_interrompe_la_risoluzione() {
        let d = tempfile::tempdir().unwrap();
        write(&d.path().join("IMG_20240315_1.jpg"), b"a");
        let o = opts(ConflictPolicy::Rename);
        let mut p = planned(d.path(), &o);
        let c = CancelToken::new();
        c.cancel();
        assert_eq!(resolve(&mut p, &c).unwrap_err().code(), "cancelled");
    }

    #[test]
    fn divisione_del_nome() {
        assert_eq!(split_name("IMG.jpg"), ("IMG", ".jpg"));
        assert_eq!(split_name("a.b.c.png"), ("a.b.c", ".png"));
        assert_eq!(split_name(".nascosto"), (".nascosto", ""));
        assert_eq!(split_name("senza"), ("senza", ""));
    }

    #[test]
    fn nomi_con_suffisso_nel_stem_non_si_confondono() {
        let d = tempfile::tempdir().unwrap();
        write(&d.path().join("IMG_20240315_1.jpg"), b"nuovo!");
        write(&d.path().join("2024/03/IMG_20240315_1.jpg"), b"vecchio");
        let p = planned(d.path(), &opts(ConflictPolicy::Rename));
        assert!(row(&p, "IMG_20240315_1.jpg")
            .dest_name
            .ends_with(" (1).jpg"));
    }
}
