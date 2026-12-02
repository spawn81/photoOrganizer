//! Manifest di undo su disco.
//!
//! Ogni operazione che ha modificato il disco lascia un file JSON in
//! `<cartella dati>/manifests/<op_id>.json`, scritto in modo atomico (file
//! temporaneo + rinomina), così un crash non lascia mai un manifest a metà.
//! Si conservano le ultime 10 operazioni; l'undo vale solo per la più recente.

use crate::cancel::CancelToken;
use crate::error::{Error, Result};
use crate::exec::{execute, ExecOptions, ExecOutcome, ProgressSink};
use crate::fsops::map_io;
use crate::model::{Mode, UndoManifest, MANIFEST_SCHEMA_VERSION};
use crate::plan::PlanData;
use serde::{Deserialize, Serialize};
use specta::Type;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

/// Quanti manifest si conservano.
pub const KEEP_MANIFESTS: usize = 10;

/// Riepilogo di un manifest, senza l'elenco completo delle operazioni.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct ManifestSummary {
    pub op_id: String,
    #[specta(type = specta_typescript::Number)]
    pub created_at: i64,
    pub mode: Mode,
    pub ops: u32,
    pub undone: bool,
}

#[derive(Debug, Clone)]
pub struct ManifestStore {
    dir: PathBuf,
}

impl ManifestStore {
    /// `base` è la cartella dati dell'app; i manifest stanno in `base/manifests`.
    pub fn new(base: &Path) -> Self {
        ManifestStore {
            dir: base.join("manifests"),
        }
    }

    fn path_for(&self, op_id: &str) -> Result<PathBuf> {
        // L'identificatore diventa un nome di file: niente separatori o altro.
        if op_id.is_empty()
            || !op_id
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            return Err(Error::ManifestInvalid("identificatore non valido".into()));
        }
        Ok(self.dir.join(format!("{op_id}.json")))
    }

    /// Salva il manifest in modo atomico e poi elimina i più vecchi.
    pub fn save(&self, manifest: &UndoManifest) -> Result<PathBuf> {
        let final_path = self.path_for(&manifest.op_id)?;
        fs::create_dir_all(&self.dir).map_err(map_io)?;
        let tmp = final_path.with_extension("json.tmp");
        let json = serde_json::to_vec_pretty(manifest)
            .map_err(|e| Error::ManifestInvalid(e.to_string()))?;
        {
            let mut f = File::create(&tmp).map_err(map_io)?;
            f.write_all(&json).map_err(map_io)?;
            f.sync_all().map_err(map_io)?;
        }
        fs::rename(&tmp, &final_path).map_err(map_io)?;
        self.prune(KEEP_MANIFESTS);
        Ok(final_path)
    }

    pub fn load(&self, op_id: &str) -> Result<UndoManifest> {
        read_manifest(&self.path_for(op_id)?)
    }

    /// Riepiloghi dei manifest leggibili, dal più recente. Quelli illeggibili o di
    /// una versione sconosciuta non compaiono.
    pub fn list(&self) -> Vec<ManifestSummary> {
        let mut items: Vec<ManifestSummary> = self
            .manifest_files()
            .iter()
            .filter_map(|p| read_manifest(p).ok())
            .map(|m| ManifestSummary {
                op_id: m.op_id,
                created_at: m.created_at,
                mode: m.mode,
                ops: m.ops.len() as u32,
                undone: m.undone,
            })
            .collect();
        items.sort_by(|a, b| (b.created_at, &b.op_id).cmp(&(a.created_at, &a.op_id)));
        items
    }

    /// Il manifest dell'operazione più recente, se si può ancora annullare.
    pub fn latest_undoable(&self) -> Result<UndoManifest> {
        let newest = self.list().into_iter().next().ok_or(Error::NothingToUndo)?;
        if newest.undone {
            return Err(Error::NothingToUndo);
        }
        self.load(&newest.op_id)
    }

    /// Segna un'operazione come annullata, così non si ripete.
    pub fn mark_undone(&self, op_id: &str) -> Result<()> {
        let mut m = self.load(op_id)?;
        m.undone = true;
        self.save(&m).map(|_| ())
    }

    fn manifest_files(&self) -> Vec<PathBuf> {
        fs::read_dir(&self.dir)
            .map(|rd| {
                rd.filter_map(|e| e.ok())
                    .map(|e| e.path())
                    .filter(|p| p.extension().is_some_and(|x| x == "json"))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Elimina i manifest oltre i `keep` più recenti. Gli errori si ignorano:
    /// la pulizia non deve mai far fallire un'operazione già riuscita.
    fn prune(&self, keep: usize) {
        let all = self.list();
        for old in all.into_iter().skip(keep) {
            if let Ok(p) = self.path_for(&old.op_id) {
                let _ = fs::remove_file(p);
            }
        }
    }
}

fn read_manifest(path: &Path) -> Result<UndoManifest> {
    let bytes = fs::read(path).map_err(map_io)?;
    let value: serde_json::Value =
        serde_json::from_slice(&bytes).map_err(|e| Error::ManifestInvalid(e.to_string()))?;
    let version = value
        .get("schema_version")
        .and_then(|v| v.as_u64())
        .ok_or_else(|| Error::ManifestInvalid("manca schema_version".into()))?
        as u32;
    if version != MANIFEST_SCHEMA_VERSION {
        return Err(Error::ManifestVersion(version));
    }
    serde_json::from_value(value).map_err(|e| Error::ManifestInvalid(e.to_string()))
}

/// Esito di un'esecuzione con registrazione del manifest.
#[derive(Debug)]
pub struct RecordedOutcome {
    pub outcome: ExecOutcome,
    /// Percorso del manifest scritto, se l'esecuzione ha modificato il disco.
    pub manifest_path: Option<PathBuf>,
    /// Errore di salvataggio del manifest: i file sono già stati spostati, quindi
    /// non si perde il rapporto, ma l'utente deve saperlo.
    pub save_error: Option<Error>,
}

/// Esegue il piano e registra sempre il manifest, anche dopo un annullamento o con
/// errori, purché almeno un file sia stato spostato o copiato (R9.1).
pub fn execute_and_record(
    plan: &PlanData,
    store: &ManifestStore,
    cancel: &CancelToken,
    sink: &mut dyn ProgressSink,
    opts: &ExecOptions,
) -> Result<RecordedOutcome> {
    let outcome = execute(plan, cancel, sink, opts)?;
    let touched = !outcome.manifest.ops.is_empty() || !outcome.manifest.created_dirs.is_empty();
    if !touched {
        return Ok(RecordedOutcome {
            outcome,
            manifest_path: None,
            save_error: None,
        });
    }
    match store.save(&outcome.manifest) {
        Ok(path) => Ok(RecordedOutcome {
            outcome,
            manifest_path: Some(path),
            save_error: None,
        }),
        Err(e) => Ok(RecordedOutcome {
            outcome,
            manifest_path: None,
            save_error: Some(e),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conflict::resolve;
    use crate::model::{
        ConflictPolicy, ExecProgress, ManifestOp, ManifestOpKind, PathRepr, PlanOptions,
    };
    use crate::plan::{build_rows, scan_exclusions};
    use crate::scan::{scan, ScanOptions};

    fn manifest(op_id: &str, created_at: i64) -> UndoManifest {
        UndoManifest {
            schema_version: MANIFEST_SCHEMA_VERSION,
            op_id: op_id.to_string(),
            created_at,
            mode: Mode::Move,
            dest_root: PathRepr::from_path(Path::new("/d")),
            created_dirs: vec![],
            ops: vec![ManifestOp {
                src: PathRepr::from_path(Path::new("/d/a.jpg")),
                dst: PathRepr::from_path(Path::new("/d/2024/03/a.jpg")),
                size: 1,
                modified: 1_700_000_000,
                kind: ManifestOpKind::Moved,
            }],
            undone: false,
        }
    }

    fn store() -> (tempfile::TempDir, ManifestStore) {
        let d = tempfile::tempdir().unwrap();
        let s = ManifestStore::new(d.path());
        (d, s)
    }

    #[test]
    fn salva_e_ricarica() {
        let (_d, s) = store();
        let m = manifest("op-1", 100);
        let path = s.save(&m).unwrap();
        assert!(path.exists());
        assert_eq!(s.load("op-1").unwrap(), m);
    }

    #[test]
    fn la_scrittura_e_atomica_e_non_lascia_temporanei() {
        let (d, s) = store();
        s.save(&manifest("op-1", 100)).unwrap();
        let nomi: Vec<String> = fs::read_dir(d.path().join("manifests"))
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(nomi, ["op-1.json"]);
    }

    #[test]
    fn versione_sconosciuta_e_rifiutata_con_la_versione_nell_errore() {
        let (d, s) = store();
        fs::create_dir_all(d.path().join("manifests")).unwrap();
        fs::write(
            d.path().join("manifests/op-9.json"),
            br#"{"schema_version":9,"op_id":"op-9"}"#,
        )
        .unwrap();
        match s.load("op-9") {
            Err(Error::ManifestVersion(9)) => {}
            other => panic!("atteso ManifestVersion(9), ottenuto {other:?}"),
        }
    }

    #[test]
    fn manifest_corrotto_o_senza_versione_non_va_in_panico() {
        let (d, s) = store();
        fs::create_dir_all(d.path().join("manifests")).unwrap();
        fs::write(d.path().join("manifests/rotto.json"), b"{ non json").unwrap();
        fs::write(d.path().join("manifests/senza.json"), br#"{"op_id":"x"}"#).unwrap();
        assert_eq!(s.load("rotto").unwrap_err().code(), "manifest_invalid");
        assert_eq!(s.load("senza").unwrap_err().code(), "manifest_invalid");
        assert!(s.list().is_empty());
        assert_eq!(s.latest_undoable().unwrap_err().code(), "nothing_to_undo");
    }

    #[test]
    fn identificatori_con_separatori_sono_rifiutati() {
        let (_d, s) = store();
        for bad in ["../x", "a/b", "a\\b", "", "a.b"] {
            assert_eq!(s.load(bad).unwrap_err().code(), "manifest_invalid", "{bad}");
        }
    }

    #[test]
    fn l_elenco_e_dal_piu_recente() {
        let (_d, s) = store();
        s.save(&manifest("op-a", 100)).unwrap();
        s.save(&manifest("op-c", 300)).unwrap();
        s.save(&manifest("op-b", 200)).unwrap();
        let ids: Vec<String> = s.list().into_iter().map(|m| m.op_id).collect();
        assert_eq!(ids, ["op-c", "op-b", "op-a"]);
        assert_eq!(s.latest_undoable().unwrap().op_id, "op-c");
    }

    #[test]
    fn si_conservano_solo_gli_ultimi_dieci() {
        let (_d, s) = store();
        for i in 0..13 {
            s.save(&manifest(&format!("op-{i:02}"), 100 + i)).unwrap();
        }
        let ids: Vec<String> = s.list().into_iter().map(|m| m.op_id).collect();
        assert_eq!(ids.len(), 10);
        assert_eq!(ids.first().unwrap(), "op-12");
        assert_eq!(ids.last().unwrap(), "op-03");
        assert!(s.load("op-02").is_err());
    }

    #[test]
    fn dopo_l_undo_la_piu_recente_non_e_piu_annullabile() {
        let (_d, s) = store();
        s.save(&manifest("op-1", 100)).unwrap();
        s.save(&manifest("op-2", 200)).unwrap();
        s.mark_undone("op-2").unwrap();
        // Non si "scivola" sull'operazione precedente: l'undo vale solo per l'ultima.
        assert_eq!(s.latest_undoable().unwrap_err().code(), "nothing_to_undo");
        assert!(s.list()[0].undone);
    }

    #[test]
    fn senza_manifest_non_c_e_nulla_da_annullare() {
        let (_d, s) = store();
        assert_eq!(s.latest_undoable().unwrap_err().code(), "nothing_to_undo");
        assert!(s.list().is_empty());
    }

    fn write(p: &Path, bytes: &[u8]) {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, bytes).unwrap();
    }

    fn plan_of(root: &Path) -> PlanData {
        let o = PlanOptions {
            mtime_fallback: false,
            recursive: true,
            conflict: ConflictPolicy::Rename,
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

    #[test]
    fn esecuzione_registra_il_manifest() {
        let d = tempfile::tempdir().unwrap();
        let (_dd, s) = store();
        write(&d.path().join("IMG_20240315_1.jpg"), b"x");
        let r = execute_and_record(
            &plan_of(d.path()),
            &s,
            &CancelToken::new(),
            &mut (),
            &ExecOptions::default(),
        )
        .unwrap();
        assert!(r.save_error.is_none());
        assert!(r.manifest_path.unwrap().exists());
        assert_eq!(s.latest_undoable().unwrap().ops.len(), 1);
    }

    #[test]
    fn l_esecuzione_annullata_registra_comunque_quanto_fatto() {
        let d = tempfile::tempdir().unwrap();
        let (_dd, s) = store();
        for n in 1..=3 {
            write(&d.path().join(format!("IMG_2024031{n}_{n}.jpg")), b"x");
        }
        struct CancelAfterFirst(CancelToken);
        impl ProgressSink for CancelAfterFirst {
            fn on_progress(&mut self, p: &ExecProgress) {
                if p.done == 1 {
                    self.0.cancel();
                }
            }
        }
        let c = CancelToken::new();
        let r = execute_and_record(
            &plan_of(d.path()),
            &s,
            &c,
            &mut CancelAfterFirst(c.clone()),
            &ExecOptions::default(),
        )
        .unwrap();
        assert!(r.outcome.report.cancelled);
        assert_eq!(s.latest_undoable().unwrap().ops.len(), 1);
    }

    #[test]
    fn senza_modifiche_al_disco_non_si_scrive_nessun_manifest() {
        let d = tempfile::tempdir().unwrap();
        let (_dd, s) = store();
        write(&d.path().join("senza_data.jpg"), b"x");
        let r = execute_and_record(
            &plan_of(d.path()),
            &s,
            &CancelToken::new(),
            &mut (),
            &ExecOptions::default(),
        )
        .unwrap();
        assert!(r.manifest_path.is_none());
        assert!(s.list().is_empty());
    }

    #[test]
    fn se_il_salvataggio_fallisce_il_rapporto_non_si_perde() {
        let d = tempfile::tempdir().unwrap();
        // Una "cartella dati" che in realtà è un file: la creazione di `manifests` fallisce.
        let blocco = d.path().join("dati");
        fs::write(&blocco, b"x").unwrap();
        let s = ManifestStore::new(&blocco);
        let src = tempfile::tempdir().unwrap();
        write(&src.path().join("IMG_20240315_1.jpg"), b"x");
        let r = execute_and_record(
            &plan_of(src.path()),
            &s,
            &CancelToken::new(),
            &mut (),
            &ExecOptions::default(),
        )
        .unwrap();
        assert_eq!(r.outcome.report.moved, 1);
        assert!(r.save_error.is_some());
        assert!(r.manifest_path.is_none());
    }
}
