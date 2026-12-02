mod commands;

use photo_core::model::*;
use tauri_specta::{collect_commands, Builder};

/// Costruisce il builder di tauri-specta: comandi e tipi esportati.
/// Usato sia da `run()` sia dal test che rigenera `app/bindings.ts`.
pub fn specta_builder() -> Builder<tauri::Wry> {
    Builder::<tauri::Wry>::new()
        .disable_serde_phases()
        .commands(collect_commands![commands::ping])
        .typ::<PathRepr>()
        .typ::<FileEntry>()
        .typ::<DetectedDate>()
        .typ::<PlanOptions>()
        .typ::<PlanItem>()
        .typ::<PlanCounts>()
        .typ::<Plan>()
        .typ::<ExecutionReport>()
        .typ::<UndoManifest>()
        .typ::<PlanQuery>()
        .typ::<PlanPage>()
        .typ::<ExcludeTarget>()
        .typ::<ExecProgress>()
}

pub fn run() {
    let builder = specta_builder();
    tauri::Builder::default()
        .invoke_handler(builder.invoke_handler())
        .run(tauri::generate_context!())
        .expect("errore durante l'avvio dell'applicazione");
}

#[cfg(test)]
mod tests {
    use specta_typescript::Typescript;

    /// Rigenera `app/bindings.ts`. Eseguito da `pnpm bindings` e dalla CI.
    #[test]
    fn export_bindings() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../app/bindings.ts");
        super::specta_builder()
            .export(Typescript::default(), path)
            .expect("esportazione dei binding fallita");
    }
}
