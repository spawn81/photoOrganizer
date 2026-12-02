//! Comandi Tauri esposti al frontend.
//!
//! Regole:
//! - il frontend non indica mai file singoli: passa solo cartelle (da dialog o drop),
//!   che qui si validano di nuovo, e poi indirizza le righe del piano per `id`;
//! - le operazioni lunghe girano in `spawn_blocking` e riportano l'avanzamento su
//!   `Channel` tipizzati;
//! - gli errori sono codici stabili (`AppError`), tradotti dal frontend.

use crate::error::AppError;
use crate::events::{ChannelSink, ExecEvent, PlanEvent};
use crate::logging;
use crate::state::{AppState, OpKind, ScanKey};
use photo_core::conflict::resolve;
use photo_core::exec::{ExecOptions, Throttled};
use photo_core::fsops::FsOptions;
use photo_core::manifest::{execute_and_record, ManifestStore, ManifestSummary};
use photo_core::model::{
    DestFolder, ExcludeTarget, ExecutionReport, FileEntry, PathRepr, Plan, PlanCounts, PlanOptions,
    PlanPage, PlanQuery, UndoReport,
};
use photo_core::paths::validate_folder as validate_folder_path;
use photo_core::plan::{build_rows, scan_exclusions};
use photo_core::scan::{scan, ScanOptions};
use photo_core::settings::{LoadNote, Settings, SettingsStore};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::path::{Path, PathBuf};
use tauri::ipc::Channel;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

/// Massimo di righe restituite da una singola richiesta di finestra.
const MAX_PAGE: u32 = 1000;

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct FolderInfo {
    pub path: PathRepr,
    /// Nome dell'ultima componente, da mostrare nell'interfaccia.
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct ScanSummary {
    pub found: u32,
    pub unreadable: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub enum OpenTarget {
    Source,
    Dest,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct ExecResult {
    pub report: ExecutionReport,
    /// Vero se è stato scritto un manifest, quindi l'operazione si può annullare.
    pub undoable: bool,
    /// Codice dell'errore di salvataggio del manifest, se c'è stato.
    pub manifest_error: Option<String>,
}

fn folder_info(path: &Path) -> Result<FolderInfo, AppError> {
    let canonical = validate_folder_path(path)?;
    let name = canonical
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| canonical.to_string_lossy().into_owned());
    Ok(FolderInfo {
        path: PathRepr::from_path(&canonical),
        name,
    })
}

fn store(state: &AppState) -> ManifestStore {
    ManifestStore::new(state.data_dir())
}

// ------------------------------------------------------------------ cartelle

/// Dialog nativo di selezione cartella. `title` arriva già tradotto.
#[tauri::command]
#[specta::specta]
pub async fn pick_folder(app: AppHandle, title: String) -> Result<Option<FolderInfo>, AppError> {
    let picked = tauri::async_runtime::spawn_blocking(move || {
        app.dialog().file().set_title(title).blocking_pick_folder()
    })
    .await?;
    match picked {
        None => Ok(None),
        Some(p) => {
            let path = p
                .into_path()
                .map_err(|e| AppError::with_detail("internal", e))?;
            folder_info(&path).map(Some)
        }
    }
}

/// Valida una cartella arrivata da un drag & drop.
#[tauri::command]
#[specta::specta]
pub async fn validate_folder(path: PathRepr) -> Result<FolderInfo, AppError> {
    folder_info(&path.to_path_buf())
}

// ------------------------------------------------------- scansione e anteprima

struct Scanned {
    entries: Vec<FileEntry>,
    unreadable: u32,
}

/// Scansione con riuso della cache se le regole di selezione non sono cambiate.
fn scan_cached(
    state: &AppState,
    source: &Path,
    dest: &Path,
    options: &PlanOptions,
    cancel: &photo_core::cancel::CancelToken,
    mut on_found: impl FnMut(u32),
) -> Result<Scanned, AppError> {
    let exclude = scan_exclusions(source, dest);
    let key = ScanKey::new(source, options, exclude.clone());
    if let Some(entries) = state.cached_scan(&key) {
        on_found(entries.len() as u32);
        return Ok(Scanned {
            entries,
            unreadable: 0,
        });
    }
    let scan_opts = ScanOptions {
        recursive: options.recursive,
        filters: options.filters.clone(),
        exclude_dirs: exclude,
    };
    let found = scan(source, &scan_opts, cancel, &mut on_found)?;
    state.store_scan(key, found.entries.clone());
    Ok(Scanned {
        entries: found.entries,
        unreadable: found.unreadable,
    })
}

/// Conta i file che la scansione trova, senza leggere le date.
#[tauri::command]
#[specta::specta]
pub async fn scan_folder(
    state: State<'_, AppState>,
    source: PathRepr,
    options: PlanOptions,
    on_event: Channel<PlanEvent>,
) -> Result<ScanSummary, AppError> {
    let state = state.inner().clone();
    let guard = state.begin(OpKind::Plan)?;
    tauri::async_runtime::spawn_blocking(move || {
        let source = validate_folder_path(&source.to_path_buf())?;
        let scanned = scan_cached(&state, &source, &source, &options, &guard.token, |found| {
            let _ = on_event.send(PlanEvent::Scanning { found });
        })?;
        Ok(ScanSummary {
            found: scanned.entries.len() as u32,
            unreadable: scanned.unreadable,
        })
    })
    .await?
}

/// Prepara l'anteprima: scansione, date, filtri, destinazioni, conflitti.
/// Non modifica il disco.
#[tauri::command]
#[specta::specta]
pub async fn build_plan(
    state: State<'_, AppState>,
    source: PathRepr,
    dest: Option<PathRepr>,
    options: PlanOptions,
    on_event: Channel<PlanEvent>,
) -> Result<Plan, AppError> {
    let state = state.inner().clone();
    let guard = state.begin(OpKind::Plan)?;
    tauri::async_runtime::spawn_blocking(move || {
        let source = validate_folder_path(&source.to_path_buf())?;
        let dest = match dest {
            Some(d) => validate_folder_path(&d.to_path_buf())?,
            None => source.clone(),
        };

        let scanned = scan_cached(&state, &source, &dest, &options, &guard.token, |found| {
            let _ = on_event.send(PlanEvent::Scanning { found });
        })?;

        let mut data = build_rows(
            scanned.entries,
            &source,
            &dest,
            &options,
            &guard.token,
            |done, total| {
                let _ = on_event.send(PlanEvent::Planning { done, total });
            },
        )?;
        let _ = on_event.send(PlanEvent::Resolving);
        resolve(&mut data, &guard.token)?;

        let counts = data.counts();
        let plan = Plan {
            id: 0,
            source: PathRepr::from_path(&source),
            dest: PathRepr::from_path(&dest),
            options: options.clone(),
            counts: counts.clone(),
        };
        logging::log_plan(&counts);
        let id = state.set_plan(data);
        let _ = on_event.send(PlanEvent::Done { counts });
        Ok(Plan { id, ..plan })
    })
    .await?
}

/// Una finestra di righe dell'anteprima, ordinata e filtrata.
#[tauri::command]
#[specta::specta]
pub async fn query_plan(
    state: State<'_, AppState>,
    plan_id: u32,
    query: PlanQuery,
    offset: u32,
    limit: u32,
) -> Result<PlanPage, AppError> {
    let plan = state.plan(plan_id)?;
    let mut plan = plan.lock().unwrap_or_else(|e| e.into_inner());
    Ok(plan.query(&query, offset as usize, limit.min(MAX_PAGE) as usize))
}

/// Cartelle di destinazione con il numero di file, per l'albero della struttura.
#[tauri::command]
#[specta::specta]
pub async fn plan_folders(
    state: State<'_, AppState>,
    plan_id: u32,
) -> Result<Vec<DestFolder>, AppError> {
    let plan = state.plan(plan_id)?;
    let plan = plan.lock().unwrap_or_else(|e| e.into_inner());
    Ok(plan.dest_folders())
}

/// Esclude o riabilita righe del piano, per `id` o per filtro.
#[tauri::command]
#[specta::specta]
pub async fn set_excluded(
    state: State<'_, AppState>,
    plan_id: u32,
    target: ExcludeTarget,
    excluded: bool,
) -> Result<PlanCounts, AppError> {
    let plan = state.plan(plan_id)?;
    let mut plan = plan.lock().unwrap_or_else(|e| e.into_inner());
    Ok(plan.set_excluded(&target, excluded))
}

// ---------------------------------------------------------- esecuzione e undo

/// Esegue il piano. Alla fine il piano non è più valido: va ricreato.
#[tauri::command]
#[specta::specta]
pub async fn execute_plan(
    state: State<'_, AppState>,
    plan_id: u32,
    on_event: Channel<ExecEvent>,
) -> Result<ExecResult, AppError> {
    let state = state.inner().clone();
    let plan = state.plan(plan_id)?;
    let guard = state.begin(OpKind::Exec)?;
    // Copia di lavoro: la tabella può continuare a leggere il piano durante l'esecuzione.
    let snapshot = plan.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let store = store(&state);
    let result = tauri::async_runtime::spawn_blocking(move || {
        let mut sink = Throttled::per_second_20(ChannelSink(on_event));
        execute_and_record(
            &snapshot,
            &store,
            &guard.token,
            &mut sink,
            &ExecOptions::default(),
        )
    })
    .await??;
    state.clear_plan();
    logging::log_exec(&result.outcome.report);
    if let Some(e) = &result.save_error {
        tracing::error!(codice = e.code(), "manifest non salvato");
    }
    Ok(ExecResult {
        undoable: result.manifest_path.is_some(),
        manifest_error: result.save_error.map(|e| e.code().to_string()),
        report: result.outcome.report,
    })
}

/// Chiede l'annullamento dell'operazione in corso. Vero se ce n'era una.
#[tauri::command]
#[specta::specta]
pub async fn cancel_operation(state: State<'_, AppState>) -> Result<bool, AppError> {
    Ok(state.cancel_current())
}

/// Annulla l'ultima operazione (solo la più recente, R9.7).
#[tauri::command]
#[specta::specta]
pub async fn undo_last(
    state: State<'_, AppState>,
    on_event: Channel<ExecEvent>,
) -> Result<UndoReport, AppError> {
    let state = state.inner().clone();
    let guard = state.begin(OpKind::Undo)?;
    let store = store(&state);
    let report = tauri::async_runtime::spawn_blocking(move || {
        let mut sink = Throttled::per_second_20(ChannelSink(on_event));
        photo_core::undo::undo_last(&store, &guard.token, &mut sink, &FsOptions::default())
            .map_err(AppError::from)
    })
    .await??;
    logging::log_undo(&report);
    Ok(report)
}

/// Riepilogo dell'operazione che si può ancora annullare, se c'è (anche dopo un riavvio).
#[tauri::command]
#[specta::specta]
pub async fn last_manifest(
    state: State<'_, AppState>,
) -> Result<Option<ManifestSummary>, AppError> {
    Ok(store(&state)
        .list()
        .into_iter()
        .next()
        .filter(|m| !m.undone))
}

/// Apre nel file manager la sorgente o la destinazione dell'ultimo piano.
#[tauri::command]
#[specta::specta]
pub async fn open_folder(state: State<'_, AppState>, target: OpenTarget) -> Result<(), AppError> {
    let (source, dest) = state.roots().ok_or_else(AppError::plan_not_found)?;
    let path: PathBuf = match target {
        OpenTarget::Source => source,
        OpenTarget::Dest => dest,
    };
    tauri_plugin_opener::open_path(path, None::<&str>)
        .map_err(|e| AppError::with_detail("open_failed", e))
}

// ------------------------------------------------------------- impostazioni

/// Carica le impostazioni. `locale` (es. `cs-CZ`) serve solo al primo avvio.
#[tauri::command]
#[specta::specta]
pub async fn load_settings(
    state: State<'_, AppState>,
    locale: String,
) -> Result<Settings, AppError> {
    let (settings, note) = SettingsStore::new(state.data_dir()).load(&locale);
    match note {
        LoadNote::Loaded => {}
        other => tracing::warn!(?other, "impostazioni non caricate come salvate"),
    }
    Ok(settings)
}

/// Salva le impostazioni e restituisce la versione normalizzata.
#[tauri::command]
#[specta::specta]
pub async fn save_settings(
    state: State<'_, AppState>,
    settings: Settings,
) -> Result<Settings, AppError> {
    let normalized = settings.normalized();
    SettingsStore::new(state.data_dir()).save(&normalized)?;
    Ok(normalized)
}
