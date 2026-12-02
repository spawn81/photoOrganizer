/// Comandi dell'app esposti al frontend. Ognuno diventa un permesso `allow-<nome>`
/// da concedere esplicitamente in `capabilities/default.json`. Tenere allineato con
/// `collect_commands!` in `src/lib.rs` (un test lo verifica).
const COMMANDS: &[&str] = &[
    "pick_folder",
    "validate_folder",
    "scan_folder",
    "build_plan",
    "query_plan",
    "plan_folders",
    "set_excluded",
    "execute_plan",
    "cancel_operation",
    "undo_last",
    "last_manifest",
    "open_folder",
    "load_settings",
    "save_settings",
];

fn main() {
    tauri_build::try_build(
        tauri_build::Attributes::new()
            .app_manifest(tauri_build::AppManifest::new().commands(COMMANDS)),
    )
    .expect("errore nella generazione dei permessi Tauri");
}
