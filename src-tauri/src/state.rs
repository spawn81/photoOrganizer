//! Stato condiviso dell'app: il piano corrente, la cache della scansione e
//! l'unica operazione lunga in corso.
//!
//! Le righe del piano (anche 100.000) restano qui: il frontend le chiede a
//! finestre e le indirizza per `id`, mai per percorso.

use crate::error::AppError;
use photo_core::cancel::CancelToken;
use photo_core::model::{FileEntry, Filters, PlanOptions};
use photo_core::plan::PlanData;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

/// Tipo di operazione lunga. Ne esiste una sola alla volta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpKind {
    Plan,
    Exec,
    Undo,
}

/// Chiave per riusare una scansione: stesse cartelle e stesse regole di selezione.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanKey {
    pub source: PathBuf,
    pub recursive: bool,
    pub filters: Filters,
    pub exclude: Vec<PathBuf>,
}

impl ScanKey {
    pub fn new(source: &Path, options: &PlanOptions, exclude: Vec<PathBuf>) -> Self {
        // Anno e mese non cambiano l'elenco dei file, solo il piano.
        let filters = Filters {
            year: None,
            month: None,
            ..options.filters.clone()
        };
        ScanKey {
            source: source.to_path_buf(),
            recursive: options.recursive,
            filters,
            exclude,
        }
    }
}

#[derive(Default)]
struct Inner {
    next_plan_id: u32,
    plan: Option<(u32, Arc<Mutex<PlanData>>)>,
    scan_cache: Option<(ScanKey, Vec<FileEntry>)>,
    busy: Option<(OpKind, CancelToken)>,
    /// Radici dell'ultimo piano, per "Apri cartella" anche dopo l'esecuzione.
    roots: Option<(PathBuf, PathBuf)>,
}

#[derive(Clone)]
pub struct AppState {
    data_dir: Arc<PathBuf>,
    inner: Arc<Mutex<Inner>>,
}

impl AppState {
    pub fn new(data_dir: PathBuf) -> Self {
        AppState {
            data_dir: Arc::new(data_dir),
            inner: Arc::new(Mutex::new(Inner::default())),
        }
    }

    pub fn data_dir(&self) -> &Path {
        &self.data_dir
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        // Un panico in un altro thread non deve bloccare per sempre l'app.
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Avvia un'operazione lunga. Fallisce con `busy` se ce n'è già una.
    pub fn begin(&self, kind: OpKind) -> Result<OpGuard, AppError> {
        let mut inner = self.lock();
        if inner.busy.is_some() {
            return Err(AppError::busy());
        }
        let token = CancelToken::new();
        inner.busy = Some((kind, token.clone()));
        Ok(OpGuard {
            state: self.clone(),
            token,
        })
    }

    /// Chiede l'annullamento dell'operazione in corso, se c'è. Vero se ce n'era una.
    pub fn cancel_current(&self) -> bool {
        match &self.lock().busy {
            Some((_, token)) => {
                token.cancel();
                true
            }
            None => false,
        }
    }

    /// Sostituisce il piano corrente e restituisce il suo identificatore.
    pub fn set_plan(&self, plan: PlanData) -> u32 {
        let mut inner = self.lock();
        inner.next_plan_id += 1;
        let id = inner.next_plan_id;
        inner.roots = Some((plan.source.clone(), plan.dest.clone()));
        inner.plan = Some((id, Arc::new(Mutex::new(plan))));
        id
    }

    pub fn plan(&self, id: u32) -> Result<Arc<Mutex<PlanData>>, AppError> {
        match &self.lock().plan {
            Some((current, plan)) if *current == id => Ok(plan.clone()),
            _ => Err(AppError::plan_not_found()),
        }
    }

    /// Dopo l'esecuzione il piano non descrive più il disco: va ricreato.
    pub fn clear_plan(&self) {
        let mut inner = self.lock();
        inner.plan = None;
        inner.scan_cache = None;
    }

    pub fn cached_scan(&self, key: &ScanKey) -> Option<Vec<FileEntry>> {
        match &self.lock().scan_cache {
            Some((k, entries)) if k == key => Some(entries.clone()),
            _ => None,
        }
    }

    pub fn store_scan(&self, key: ScanKey, entries: Vec<FileEntry>) {
        self.lock().scan_cache = Some((key, entries));
    }

    pub fn roots(&self) -> Option<(PathBuf, PathBuf)> {
        self.lock().roots.clone()
    }
}

/// Segna l'operazione come terminata quando esce di scope, anche in caso di errore.
pub struct OpGuard {
    state: AppState,
    pub token: CancelToken,
}

impl Drop for OpGuard {
    fn drop(&mut self) {
        self.state.lock().busy = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state() -> AppState {
        AppState::new(PathBuf::from("/dati"))
    }

    fn plan(source: &str) -> PlanData {
        PlanData::new(
            PathBuf::from(source),
            PathBuf::from(source),
            PlanOptions::default(),
            vec![],
        )
    }

    #[test]
    fn una_sola_operazione_alla_volta() {
        let s = state();
        let g = s.begin(OpKind::Plan).unwrap();
        assert_eq!(s.begin(OpKind::Exec).err().unwrap().code, "busy");
        drop(g);
        assert!(s.begin(OpKind::Exec).is_ok());
    }

    #[test]
    fn l_annullamento_raggiunge_l_operazione_in_corso() {
        let s = state();
        assert!(!s.cancel_current());
        let g = s.begin(OpKind::Exec).unwrap();
        assert!(!g.token.is_cancelled());
        assert!(s.cancel_current());
        assert!(g.token.is_cancelled());
    }

    #[test]
    fn la_guardia_libera_lo_stato_anche_con_un_panico() {
        let s = state();
        let s2 = s.clone();
        let r = std::thread::spawn(move || {
            let _g = s2.begin(OpKind::Plan).unwrap();
            panic!("errore simulato");
        })
        .join();
        assert!(r.is_err());
        assert!(s.begin(OpKind::Plan).is_ok(), "lo stato deve ripartire");
    }

    #[test]
    fn i_piani_hanno_identificatori_crescenti_e_il_vecchio_non_e_piu_valido() {
        let s = state();
        let a = s.set_plan(plan("/a"));
        let b = s.set_plan(plan("/b"));
        assert!(b > a);
        assert_eq!(s.plan(a).err().unwrap().code, "plan_not_found");
        assert!(s.plan(b).is_ok());
        s.clear_plan();
        assert_eq!(s.plan(b).err().unwrap().code, "plan_not_found");
    }

    #[test]
    fn le_radici_restano_dopo_l_esecuzione() {
        let s = state();
        s.set_plan(plan("/foto"));
        s.clear_plan();
        assert_eq!(s.roots().unwrap().0, PathBuf::from("/foto"));
    }

    #[test]
    fn la_cache_della_scansione_ignora_anno_e_mese_ma_non_le_estensioni() {
        let s = state();
        let mut o = PlanOptions::default();
        let k1 = ScanKey::new(Path::new("/foto"), &o, vec![]);
        s.store_scan(k1.clone(), vec![]);
        o.filters.year = Some(2024);
        o.filters.month = Some(3);
        assert!(s
            .cached_scan(&ScanKey::new(Path::new("/foto"), &o, vec![]))
            .is_some());
        o.filters.image_exts.push("webp".into());
        assert!(s
            .cached_scan(&ScanKey::new(Path::new("/foto"), &o, vec![]))
            .is_none());
        o = PlanOptions::default();
        o.recursive = true;
        assert!(s
            .cached_scan(&ScanKey::new(Path::new("/foto"), &o, vec![]))
            .is_none());
        assert!(s
            .cached_scan(&ScanKey::new(
                Path::new("/altro"),
                &PlanOptions::default(),
                vec![]
            ))
            .is_none());
    }
}
