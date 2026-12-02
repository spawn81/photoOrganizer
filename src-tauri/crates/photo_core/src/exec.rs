//! Esecuzione del piano: sposta o copia i file, con avanzamento e annullamento.
//!
//! - Si elaborano le righe `Ok`, `Conflict` e `Duplicate` (il "lavoro" mostrato
//!   all'utente). `NoDate`, `Ignored` e `AlreadyInPlace` non fanno parte del totale.
//! - Le righe escluse e quelle con azione `Skip` sono contate come saltate; i
//!   duplicati sono contati a parte.
//! - Un errore su un file non ferma gli altri (R11.1).
//! - L'annullamento si controlla tra un file e il successivo e a ogni blocco di
//!   copia: non resta mai un file a metà né un temporaneo.
//! - Prima di scrivere si ricontrolla la destinazione (R7.5).

use crate::cancel::CancelToken;
use crate::conflict::free_name;
use crate::error::{Error, Result};
use crate::fsops::{copy_file, move_file, FsOptions};
use crate::hashing::same_content;
use crate::model::{
    ConflictPolicy, ExecProgress, ExecutionReport, ItemError, ManifestOp, ManifestOpKind, PathRepr,
    PlanAction, PlanStatus, UndoManifest, MANIFEST_SCHEMA_VERSION,
};
use crate::plan::{rel_to_path, PlanData, PlanRow};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant, UNIX_EPOCH};

/// Destinatario degli eventi di avanzamento (nell'app è un `Channel` di Tauri).
pub trait ProgressSink {
    fn on_progress(&mut self, progress: &ExecProgress);
    fn on_item_error(&mut self, _error: &ItemError) {}
}

/// Ignora gli eventi.
impl ProgressSink for () {
    fn on_progress(&mut self, _progress: &ExecProgress) {}
}

/// Limita la frequenza degli aggiornamenti (R8.3). Il primo e l'ultimo passano sempre.
pub struct Throttled<S> {
    inner: S,
    min_interval: Duration,
    last: Option<Instant>,
}

impl<S> Throttled<S> {
    /// Al massimo 20 aggiornamenti al secondo.
    pub fn per_second_20(inner: S) -> Self {
        Self::with_interval(inner, Duration::from_millis(50))
    }

    pub fn with_interval(inner: S, min_interval: Duration) -> Self {
        Throttled {
            inner,
            min_interval,
            last: None,
        }
    }

    pub fn into_inner(self) -> S {
        self.inner
    }
}

impl<S: ProgressSink> ProgressSink for Throttled<S> {
    fn on_progress(&mut self, p: &ExecProgress) {
        let due = self.last.is_none_or(|t| t.elapsed() >= self.min_interval);
        if due || p.done == p.total {
            self.last = Some(Instant::now());
            self.inner.on_progress(p);
        }
    }

    fn on_item_error(&mut self, e: &ItemError) {
        self.inner.on_item_error(e);
    }
}

/// Risultato di un'esecuzione: il rapporto e il manifest per l'undo.
#[derive(Debug, Clone)]
pub struct ExecOutcome {
    pub report: ExecutionReport,
    pub manifest: UndoManifest,
}

#[derive(Debug, Clone, Default)]
pub struct ExecOptions {
    pub fs: FsOptions,
}

/// Esegue il piano. Non scrive il manifest su disco: lo fa `manifest.rs`.
pub fn execute(
    plan: &PlanData,
    cancel: &CancelToken,
    sink: &mut dyn ProgressSink,
    opts: &ExecOptions,
) -> Result<ExecOutcome> {
    let op_id = new_op_id();
    let work: Vec<&PlanRow> = plan
        .rows
        .iter()
        .filter(|r| {
            matches!(
                r.status,
                PlanStatus::Ok | PlanStatus::Conflict | PlanStatus::Duplicate
            )
        })
        .collect();

    let mut report = ExecutionReport {
        op_id: op_id.clone(),
        ..ExecutionReport::default()
    };
    let mut progress = ExecProgress {
        total: work.len() as u32,
        ..ExecProgress::default()
    };
    let mut ops: Vec<ManifestOp> = Vec::new();
    let mut created_dirs: Vec<PathBuf> = Vec::new();
    let mut known_dirs: HashSet<PathBuf> = HashSet::new();
    let policy = plan.options.conflict;

    sink.on_progress(&progress);
    for row in work {
        if cancel.is_cancelled() {
            report.cancelled = true;
            break;
        }
        let name = row.to_item().name;
        progress.current = Some(name.clone());

        let step = process_row(
            plan,
            row,
            policy,
            cancel,
            opts,
            &mut created_dirs,
            &mut known_dirs,
        );
        match step {
            Ok(Step::Done(op)) => {
                match op.kind {
                    ManifestOpKind::Moved => {
                        report.moved += 1;
                        progress.moved += 1;
                    }
                    ManifestOpKind::Copied => {
                        report.copied += 1;
                        progress.copied += 1;
                    }
                }
                ops.push(op);
            }
            Ok(Step::Skipped) => {
                report.skipped += 1;
                progress.skipped += 1;
            }
            Ok(Step::Duplicate) => {
                report.duplicates += 1;
                progress.duplicates += 1;
            }
            Err(Error::Cancelled) => {
                report.cancelled = true;
                break;
            }
            Err(e) => {
                let item = ItemError {
                    id: row.entry.id,
                    name,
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

    let manifest = UndoManifest {
        schema_version: MANIFEST_SCHEMA_VERSION,
        op_id,
        created_at: now_secs(),
        mode: plan.options.mode,
        dest_root: PathRepr::from_path(&plan.dest),
        created_dirs: created_dirs
            .iter()
            .map(|p| PathRepr::from_path(p))
            .collect(),
        ops,
        undone: false,
    };
    Ok(ExecOutcome { report, manifest })
}

enum Step {
    Done(ManifestOp),
    Skipped,
    Duplicate,
}

fn process_row(
    plan: &PlanData,
    row: &PlanRow,
    policy: ConflictPolicy,
    cancel: &CancelToken,
    opts: &ExecOptions,
    created_dirs: &mut Vec<PathBuf>,
    known_dirs: &mut HashSet<PathBuf>,
) -> Result<Step> {
    if row.status == PlanStatus::Duplicate {
        return Ok(Step::Duplicate);
    }
    if row.excluded || row.action == PlanAction::Skip {
        return Ok(Step::Skipped);
    }
    let rel_dir = row.dest_dir_rel.as_deref().ok_or(Error::ForbiddenFolder)?;
    let dir = plan.dest.join(rel_to_path(rel_dir));
    // Difesa in profondità: la destinazione resta sempre dentro la radice scelta.
    if !dir.starts_with(&plan.dest) || row.dest_name.contains(['/', '\\']) {
        return Err(Error::ForbiddenFolder);
    }
    let src = row.source_path();

    ensure_dir(&dir, &plan.dest, created_dirs, known_dirs)?;

    let mut name = row.dest_name.clone();
    // Ricontrollo della destinazione: il disco può essere cambiato dopo l'anteprima.
    let mut dst = dir.join(&name);
    if fs::symlink_metadata(&dst).is_ok() {
        if same_content(&src, &dst, cancel)? {
            return Ok(Step::Duplicate);
        }
        match policy {
            ConflictPolicy::Skip => return Err(Error::DestinationChanged),
            ConflictPolicy::Rename => {
                name = free_name(&name, &dir, &HashMap::new()).ok_or(Error::DestinationChanged)?;
                dst = dir.join(&name);
            }
        }
    }

    let kind = match row.action {
        PlanAction::Move | PlanAction::RenameThenMove => ManifestOpKind::Moved,
        PlanAction::Copy | PlanAction::RenameThenCopy => ManifestOpKind::Copied,
        PlanAction::Skip => return Ok(Step::Skipped),
    };
    match kind {
        ManifestOpKind::Moved => {
            move_file(&src, &dst, cancel, &opts.fs)?;
        }
        ManifestOpKind::Copied => {
            copy_file(&src, &dst, cancel)?;
        }
    }

    let (size, modified) = file_facts(&dst).unwrap_or((row.entry.size, row.entry.modified));
    Ok(Step::Done(ManifestOp {
        src: PathRepr::from_path(&src),
        dst: PathRepr::from_path(&dst),
        size,
        modified,
        kind,
    }))
}

/// Crea `dir` e registra solo le cartelle che prima non esistevano.
fn ensure_dir(
    dir: &Path,
    root: &Path,
    created: &mut Vec<PathBuf>,
    known: &mut HashSet<PathBuf>,
) -> Result<()> {
    if known.contains(dir) || dir.is_dir() {
        return Ok(());
    }
    // Antenati mancanti, dal più esterno al più interno.
    let mut missing: Vec<PathBuf> = dir
        .ancestors()
        .take_while(|a| !a.exists() && a.starts_with(root.parent().unwrap_or(root)))
        .map(Path::to_path_buf)
        .collect();
    missing.reverse();
    fs::create_dir_all(dir).map_err(crate::fsops::map_io)?;
    for m in missing {
        if known.insert(m.clone()) {
            created.push(m);
        }
    }
    known.insert(dir.to_path_buf());
    Ok(())
}

fn file_facts(path: &Path) -> Option<(u64, i64)> {
    let md = fs::metadata(path).ok()?;
    let secs = match md.modified().ok()?.duration_since(UNIX_EPOCH) {
        Ok(d) => d.as_secs() as i64,
        Err(e) => -(e.duration().as_secs() as i64),
    };
    Some((md.len(), secs))
}

fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

static OP_COUNTER: AtomicU32 = AtomicU32::new(0);

/// Identificatore dell'operazione, adatto a un nome di file: `20260312-101500-4321-0`.
pub fn new_op_id() -> String {
    let n = OP_COUNTER.fetch_add(1, Ordering::Relaxed);
    format!(
        "{}-{}-{n:06}",
        chrono::Local::now().format("%Y%m%d-%H%M%S"),
        std::process::id()
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conflict::resolve;
    use crate::model::{Mode, PlanOptions, PlanQuery};
    use crate::plan::{build_rows, scan_exclusions};
    use crate::scan::{scan, ScanOptions};

    fn write(p: &Path, bytes: &[u8]) {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, bytes).unwrap();
    }

    fn opts(mode: Mode, policy: ConflictPolicy) -> PlanOptions {
        PlanOptions {
            mtime_fallback: false,
            recursive: true,
            mode,
            conflict: policy,
            ..PlanOptions::default()
        }
    }

    fn plan_of(root: &Path, o: &PlanOptions) -> PlanData {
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

    fn run(p: &PlanData) -> ExecOutcome {
        execute(p, &CancelToken::new(), &mut (), &ExecOptions::default()).unwrap()
    }

    fn read(p: &Path) -> Vec<u8> {
        fs::read(p).unwrap()
    }

    #[derive(Default)]
    struct Recorder {
        events: Vec<ExecProgress>,
        errors: Vec<ItemError>,
    }
    impl ProgressSink for Recorder {
        fn on_progress(&mut self, p: &ExecProgress) {
            self.events.push(p.clone());
        }
        fn on_item_error(&mut self, e: &ItemError) {
            self.errors.push(e.clone());
        }
    }

    #[test]
    fn sposta_i_file_nelle_cartelle_di_data() {
        let d = tempfile::tempdir().unwrap();
        write(&d.path().join("IMG_20240315_1.jpg"), b"uno");
        write(&d.path().join("IMG_20230102_2.jpg"), b"due");
        let out = run(&plan_of(
            d.path(),
            &opts(Mode::Move, ConflictPolicy::Rename),
        ));
        assert_eq!(
            (out.report.moved, out.report.copied, out.report.skipped),
            (2, 0, 0)
        );
        assert!(out.report.errors.is_empty() && !out.report.cancelled);
        assert_eq!(read(&d.path().join("2024/03/IMG_20240315_1.jpg")), b"uno");
        assert_eq!(read(&d.path().join("2023/01/IMG_20230102_2.jpg")), b"due");
        assert!(!d.path().join("IMG_20240315_1.jpg").exists());
        assert_eq!(out.manifest.ops.len(), 2);
        assert_eq!(out.manifest.schema_version, 1);
    }

    #[test]
    fn copia_lascia_gli_originali() {
        let d = tempfile::tempdir().unwrap();
        write(&d.path().join("IMG_20240315_1.jpg"), b"uno");
        let out = run(&plan_of(
            d.path(),
            &opts(Mode::Copy, ConflictPolicy::Rename),
        ));
        assert_eq!((out.report.copied, out.report.moved), (1, 0));
        assert_eq!(read(&d.path().join("IMG_20240315_1.jpg")), b"uno");
        assert_eq!(read(&d.path().join("2024/03/IMG_20240315_1.jpg")), b"uno");
        assert_eq!(out.manifest.ops[0].kind, ManifestOpKind::Copied);
    }

    #[test]
    fn le_righe_escluse_non_si_toccano() {
        let d = tempfile::tempdir().unwrap();
        write(&d.path().join("IMG_20240315_1.jpg"), b"uno");
        write(&d.path().join("IMG_20240316_2.jpg"), b"due");
        let mut p = plan_of(d.path(), &opts(Mode::Move, ConflictPolicy::Rename));
        p.set_excluded(&crate::model::ExcludeTarget::Ids(vec![0]), true);
        let out = run(&p);
        assert_eq!((out.report.moved, out.report.skipped), (1, 1));
        assert!(d.path().join("IMG_20240315_1.jpg").exists());
        assert!(d.path().join("2024/03/IMG_20240316_2.jpg").exists());
    }

    #[test]
    fn duplicati_contati_a_parte_e_non_toccati() {
        let d = tempfile::tempdir().unwrap();
        write(&d.path().join("IMG_20240315_1.jpg"), b"stesso");
        write(&d.path().join("2024/03/IMG_20240315_1.jpg"), b"stesso");
        let out = run(&plan_of(
            d.path(),
            &opts(Mode::Move, ConflictPolicy::Rename),
        ));
        assert_eq!((out.report.duplicates, out.report.moved), (1, 0));
        assert!(d.path().join("IMG_20240315_1.jpg").exists());
        assert!(out.manifest.ops.is_empty());
    }

    #[test]
    fn conflitto_con_rinomina_conserva_entrambi_i_file() {
        let d = tempfile::tempdir().unwrap();
        write(&d.path().join("IMG_20240315_1.jpg"), b"nuovo!");
        write(&d.path().join("2024/03/IMG_20240315_1.jpg"), b"vecchio");
        let out = run(&plan_of(
            d.path(),
            &opts(Mode::Move, ConflictPolicy::Rename),
        ));
        assert_eq!(out.report.moved, 1);
        assert_eq!(
            read(&d.path().join("2024/03/IMG_20240315_1.jpg")),
            b"vecchio"
        );
        assert_eq!(
            read(&d.path().join("2024/03/IMG_20240315_1 (1).jpg")),
            b"nuovo!"
        );
    }

    #[test]
    fn conflitto_con_politica_salta() {
        let d = tempfile::tempdir().unwrap();
        write(&d.path().join("IMG_20240315_1.jpg"), b"nuovo!");
        write(&d.path().join("2024/03/IMG_20240315_1.jpg"), b"vecchio");
        let out = run(&plan_of(d.path(), &opts(Mode::Move, ConflictPolicy::Skip)));
        assert_eq!((out.report.skipped, out.report.moved), (1, 0));
        assert!(d.path().join("IMG_20240315_1.jpg").exists());
    }

    #[test]
    fn destinazione_comparsa_dopo_l_anteprima_con_rinomina() {
        let d = tempfile::tempdir().unwrap();
        write(&d.path().join("IMG_20240315_1.jpg"), b"nuovo!");
        let p = plan_of(d.path(), &opts(Mode::Move, ConflictPolicy::Rename));
        // Dopo l'anteprima compare un file diverso con lo stesso nome.
        write(&d.path().join("2024/03/IMG_20240315_1.jpg"), b"comparso");
        let out = run(&p);
        assert_eq!(out.report.moved, 1);
        assert_eq!(
            read(&d.path().join("2024/03/IMG_20240315_1.jpg")),
            b"comparso"
        );
        assert_eq!(
            read(&d.path().join("2024/03/IMG_20240315_1 (1).jpg")),
            b"nuovo!"
        );
    }

    #[test]
    fn destinazione_comparsa_dopo_l_anteprima_con_politica_salta_e_errore() {
        let d = tempfile::tempdir().unwrap();
        write(&d.path().join("IMG_20240315_1.jpg"), b"nuovo!");
        let p = plan_of(d.path(), &opts(Mode::Move, ConflictPolicy::Skip));
        write(&d.path().join("2024/03/IMG_20240315_1.jpg"), b"comparso");
        let out = run(&p);
        assert_eq!(out.report.errors.len(), 1);
        assert_eq!(out.report.errors[0].code, "destination_changed");
        assert_eq!(read(&d.path().join("IMG_20240315_1.jpg")), b"nuovo!");
        assert_eq!(
            read(&d.path().join("2024/03/IMG_20240315_1.jpg")),
            b"comparso"
        );
    }

    #[test]
    fn contenuto_identico_comparso_dopo_l_anteprima_e_un_duplicato() {
        let d = tempfile::tempdir().unwrap();
        write(&d.path().join("IMG_20240315_1.jpg"), b"stesso");
        let p = plan_of(d.path(), &opts(Mode::Move, ConflictPolicy::Rename));
        write(&d.path().join("2024/03/IMG_20240315_1.jpg"), b"stesso");
        let out = run(&p);
        assert_eq!((out.report.duplicates, out.report.moved), (1, 0));
    }

    #[test]
    fn un_errore_non_ferma_gli_altri_file() {
        let d = tempfile::tempdir().unwrap();
        write(&d.path().join("IMG_20240315_1.jpg"), b"uno");
        write(&d.path().join("IMG_20240316_2.jpg"), b"due");
        let p = plan_of(d.path(), &opts(Mode::Move, ConflictPolicy::Rename));
        fs::remove_file(d.path().join("IMG_20240315_1.jpg")).unwrap();
        let mut rec = Recorder::default();
        let out = execute(&p, &CancelToken::new(), &mut rec, &ExecOptions::default()).unwrap();
        assert_eq!((out.report.moved, out.report.errors.len()), (1, 1));
        assert_eq!(out.report.errors[0].name, "IMG_20240315_1.jpg");
        assert_eq!(rec.errors.len(), 1);
        assert!(d.path().join("2024/03/IMG_20240316_2.jpg").exists());
    }

    #[test]
    fn annullamento_a_meta_lascia_il_resto_intatto_e_registra_il_fatto() {
        let d = tempfile::tempdir().unwrap();
        for n in 1..=4 {
            write(&d.path().join(format!("IMG_2024031{n}_{n}.jpg")), b"x");
        }
        let p = plan_of(d.path(), &opts(Mode::Move, ConflictPolicy::Rename));
        struct CancelAfterFirst(CancelToken);
        impl ProgressSink for CancelAfterFirst {
            fn on_progress(&mut self, p: &ExecProgress) {
                if p.done == 1 {
                    self.0.cancel();
                }
            }
        }
        let c = CancelToken::new();
        let out = execute(
            &p,
            &c,
            &mut CancelAfterFirst(c.clone()),
            &ExecOptions::default(),
        )
        .unwrap();
        assert!(out.report.cancelled);
        assert_eq!(out.report.moved, 1);
        assert_eq!(out.manifest.ops.len(), 1);
        let rimasti = fs::read_dir(d.path())
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.path().is_file())
            .count();
        assert_eq!(rimasti, 3);
    }

    #[test]
    fn annullamento_prima_di_iniziare_non_tocca_nulla() {
        let d = tempfile::tempdir().unwrap();
        write(&d.path().join("IMG_20240315_1.jpg"), b"uno");
        let p = plan_of(d.path(), &opts(Mode::Move, ConflictPolicy::Rename));
        let c = CancelToken::new();
        c.cancel();
        let out = execute(&p, &c, &mut (), &ExecOptions::default()).unwrap();
        assert!(out.report.cancelled);
        assert!(out.manifest.ops.is_empty());
        assert!(d.path().join("IMG_20240315_1.jpg").exists());
        assert!(!d.path().join("2024").exists());
    }

    #[test]
    fn senza_data_ignorati_e_gia_a_posto_non_fanno_parte_del_totale() {
        let d = tempfile::tempdir().unwrap();
        write(&d.path().join("senza_data.jpg"), b"x");
        write(&d.path().join("2024/03/IMG_20240315_1.jpg"), b"x");
        write(&d.path().join("IMG_20240316_2.jpg"), b"y");
        let mut o = opts(Mode::Move, ConflictPolicy::Rename);
        o.filters.year = Some(2024);
        let p = plan_of(d.path(), &o);
        let mut rec = Recorder::default();
        let out = execute(&p, &CancelToken::new(), &mut rec, &ExecOptions::default()).unwrap();
        assert_eq!(rec.events[0].total, 1);
        assert_eq!(out.report.moved, 1);
        assert!(d.path().join("senza_data.jpg").exists());
    }

    #[test]
    fn l_avanzamento_arriva_fino_al_totale() {
        let d = tempfile::tempdir().unwrap();
        for n in 1..=3 {
            write(&d.path().join(format!("IMG_2024031{n}_{n}.jpg")), b"x");
        }
        let p = plan_of(d.path(), &opts(Mode::Move, ConflictPolicy::Rename));
        let mut rec = Recorder::default();
        execute(&p, &CancelToken::new(), &mut rec, &ExecOptions::default()).unwrap();
        let last = rec.events.last().unwrap();
        assert_eq!((last.done, last.total, last.moved), (3, 3, 3));
        assert_eq!(rec.events[0].done, 0);
    }

    #[test]
    fn il_limitatore_lascia_passare_primo_e_ultimo() {
        let mut t = Throttled::with_interval(Recorder::default(), Duration::from_secs(3600));
        for done in 0..=10u32 {
            t.on_progress(&ExecProgress {
                done,
                total: 10,
                ..ExecProgress::default()
            });
        }
        let ev = t.into_inner().events;
        assert_eq!(ev.len(), 2);
        assert_eq!((ev[0].done, ev[1].done), (0, 10));
    }

    #[test]
    fn il_limitatore_a_intervallo_zero_inoltra_tutto() {
        let mut t = Throttled::with_interval(Recorder::default(), Duration::ZERO);
        for done in 0..=5u32 {
            t.on_progress(&ExecProgress {
                done,
                total: 5,
                ..ExecProgress::default()
            });
        }
        assert_eq!(t.into_inner().events.len(), 6);
    }

    #[test]
    fn registra_solo_le_cartelle_create_dall_operazione() {
        let d = tempfile::tempdir().unwrap();
        fs::create_dir_all(d.path().join("2024")).unwrap(); // esiste già
        write(&d.path().join("IMG_20240315_1.jpg"), b"x");
        write(&d.path().join("IMG_20230102_2.jpg"), b"y");
        let out = run(&plan_of(
            d.path(),
            &opts(Mode::Move, ConflictPolicy::Rename),
        ));
        let dirs: Vec<PathBuf> = out
            .manifest
            .created_dirs
            .iter()
            .map(|p| p.to_path_buf())
            .collect();
        let canon = |p: PathBuf| p.strip_prefix(d.path()).unwrap().to_path_buf();
        let dirs: Vec<PathBuf> = dirs.into_iter().map(canon).collect();
        assert!(dirs.contains(&PathBuf::from("2024/03")));
        assert!(dirs.contains(&PathBuf::from("2023")));
        assert!(dirs.contains(&PathBuf::from("2023/01")));
        assert!(
            !dirs.contains(&PathBuf::from("2024")),
            "2024 esisteva già: {dirs:?}"
        );
        // Gli esterni vengono prima degli interni.
        let pos = |s: &str| dirs.iter().position(|x| x == &PathBuf::from(s)).unwrap();
        assert!(pos("2023") < pos("2023/01"));
    }

    #[test]
    fn il_manifest_registra_dimensione_e_data_del_file_di_destinazione() {
        let d = tempfile::tempdir().unwrap();
        write(&d.path().join("IMG_20240315_1.jpg"), b"12345");
        let out = run(&plan_of(
            d.path(),
            &opts(Mode::Move, ConflictPolicy::Rename),
        ));
        let op = &out.manifest.ops[0];
        assert_eq!(op.size, 5);
        assert!(op.modified > 1_600_000_000);
        assert_eq!(
            op.dst.to_path_buf(),
            d.path().join("2024/03/IMG_20240315_1.jpg")
        );
        assert_eq!(op.src.to_path_buf(), d.path().join("IMG_20240315_1.jpg"));
    }

    #[test]
    fn identificatori_di_operazione_unici_e_adatti_ai_nomi_di_file() {
        let a = new_op_id();
        let b = new_op_id();
        assert_ne!(a, b);
        assert!(a.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'));
    }

    #[test]
    fn query_vuota_non_interferisce_con_l_esecuzione() {
        let d = tempfile::tempdir().unwrap();
        write(&d.path().join("IMG_20240315_1.jpg"), b"x");
        let mut p = plan_of(d.path(), &opts(Mode::Move, ConflictPolicy::Rename));
        p.query(&PlanQuery::default(), 0, 10);
        assert_eq!(run(&p).report.moved, 1);
    }
}
