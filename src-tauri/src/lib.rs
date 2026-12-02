mod commands;
mod error;
mod events;
mod state;

use photo_core::manifest::ManifestSummary;
use photo_core::model::*;
use photo_core::settings::{Settings, Theme, UiLang};
use state::AppState;
use tauri::Manager;
use tauri_specta::{collect_commands, Builder};

/// Costruisce il builder di tauri-specta: comandi, eventi e tipi esportati.
/// Usato sia da `run()` sia dal test che rigenera `app/bindings.ts`.
pub fn specta_builder() -> Builder<tauri::Wry> {
    Builder::<tauri::Wry>::new()
        .disable_serde_phases()
        .commands(collect_commands![
            commands::pick_folder,
            commands::validate_folder,
            commands::scan_folder,
            commands::build_plan,
            commands::query_plan,
            commands::set_excluded,
            commands::execute_plan,
            commands::cancel_operation,
            commands::undo_last,
            commands::last_manifest,
            commands::open_folder,
            commands::load_settings,
            commands::save_settings,
        ])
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
        .typ::<ManifestSummary>()
        .typ::<Settings>()
        .typ::<Theme>()
        .typ::<UiLang>()
}

pub fn run() {
    let builder = specta_builder();
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(builder.invoke_handler())
        .setup(|app| {
            let data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&data_dir)?;
            app.manage(AppState::new(data_dir));
            Ok(())
        })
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
