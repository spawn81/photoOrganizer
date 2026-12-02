//! Eventi di avanzamento inviati al frontend tramite `Channel` tipizzati.

use photo_core::exec::ProgressSink;
use photo_core::model::{ExecProgress, ItemError, PlanCounts};
use serde::Serialize;
use specta::Type;
use tauri::ipc::Channel;

/// Avanzamento della preparazione dell'anteprima.
#[derive(Debug, Clone, Serialize, Type)]
pub enum PlanEvent {
    /// File trovati finora nella scansione.
    Scanning {
        found: u32,
    },
    /// Lettura delle date e pianificazione.
    Planning {
        done: u32,
        total: u32,
    },
    /// Controllo di conflitti e duplicati.
    Resolving,
    Done {
        counts: PlanCounts,
    },
}

/// Avanzamento dell'esecuzione e dell'undo.
#[derive(Debug, Clone, Serialize, Type)]
pub enum ExecEvent {
    Progress(ExecProgress),
    ItemError(ItemError),
}

/// Inoltra l'avanzamento di `photo_core` a un `Channel`. Va avvolto in `Throttled`
/// per rispettare il limite di 20 aggiornamenti al secondo.
pub struct ChannelSink(pub Channel<ExecEvent>);

impl ProgressSink for ChannelSink {
    fn on_progress(&mut self, progress: &ExecProgress) {
        // Se il frontend ha chiuso il canale non c'è nessuno da avvisare: si ignora.
        let _ = self.0.send(ExecEvent::Progress(progress.clone()));
    }

    fn on_item_error(&mut self, error: &ItemError) {
        let _ = self.0.send(ExecEvent::ItemError(error.clone()));
    }
}
