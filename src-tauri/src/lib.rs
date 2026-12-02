mod commands;
mod error;
mod events;
mod logging;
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
            commands::plan_folders,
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
        .typ::<DestFolder>()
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
            if let Some(guard) = logging::init(&data_dir.join("logs")) {
                app.manage(guard);
            }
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

    // ---- Coerenza della configurazione di sicurezza (N2) ----

    use std::collections::BTreeSet;

    fn read(rel: &str) -> String {
        std::fs::read_to_string(format!("{}/{rel}", env!("CARGO_MANIFEST_DIR"))).unwrap()
    }

    /// Nomi dei comandi registrati in `collect_commands![...]`.
    fn registered_commands() -> BTreeSet<String> {
        let lib = read("src/lib.rs");
        let start = lib.find("collect_commands![").unwrap();
        let end = lib[start..].find(']').unwrap() + start;
        lib[start..end]
            .lines()
            .filter_map(|l| l.trim().strip_prefix("commands::"))
            .map(|n| n.trim_end_matches(',').to_string())
            .collect()
    }

    fn manifest_commands() -> BTreeSet<String> {
        let build = read("build.rs");
        let start = build.find("const COMMANDS").unwrap();
        let end = build[start..].find("];").unwrap() + start;
        build[start..end]
            .lines()
            .filter_map(|l| l.trim().strip_prefix('"'))
            .map(|n| n.trim_end_matches(',').trim_end_matches('"').to_string())
            .collect()
    }

    fn capability_permissions() -> Vec<String> {
        let v: serde_json::Value =
            serde_json::from_str(&read("capabilities/default.json")).unwrap();
        v["permissions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p.as_str().unwrap().to_string())
            .collect()
    }

    #[test]
    fn comandi_registrati_manifest_e_capability_coincidono() {
        let registered = registered_commands();
        assert_eq!(registered.len(), 14, "{registered:?}");
        assert_eq!(
            registered,
            manifest_commands(),
            "build.rs non allineato a lib.rs"
        );
        let allowed: BTreeSet<String> = capability_permissions()
            .iter()
            .filter_map(|p| p.strip_prefix("allow-"))
            .map(|p| p.replace('-', "_"))
            .collect();
        assert_eq!(
            registered, allowed,
            "capabilities/default.json non allineato"
        );
    }

    #[test]
    fn la_capability_non_concede_accessi_diretti() {
        for p in capability_permissions() {
            assert!(
                p == "core:default" || p.starts_with("allow-"),
                "permesso inatteso: {p}"
            );
            for vietato in ["fs:", "shell:", "dialog:", "opener:", "http:", "process:"] {
                assert!(!p.starts_with(vietato), "permesso vietato: {p}");
            }
        }
    }

    #[test]
    fn nessun_plugin_pericoloso_e_la_csp_e_restrittiva() {
        let cargo = read("Cargo.toml");
        for vietato in ["tauri-plugin-fs", "tauri-plugin-shell", "tauri-plugin-http"] {
            assert!(
                !cargo.contains(vietato),
                "{vietato} non deve essere una dipendenza"
            );
        }
        let conf: serde_json::Value = serde_json::from_str(&read("tauri.conf.json")).unwrap();
        for key in ["csp", "devCsp"] {
            let csp = conf["app"]["security"][key].as_object().expect(key);
            let all = serde_json::to_string(csp).unwrap();
            assert!(!all.contains("unsafe-eval"), "{key}: unsafe-eval");
            assert!(!all.contains("https:"), "{key}: origine remota");
            assert!(
                csp["default-src"].as_str().unwrap() == "'self'",
                "{key}: default-src"
            );
            assert!(
                csp["object-src"].as_str().unwrap() == "'none'",
                "{key}: object-src"
            );
        }
        // In produzione gli script sono solo locali: niente `unsafe-inline`.
        let prod = conf["app"]["security"]["csp"]["script-src"]
            .as_str()
            .unwrap();
        assert_eq!(prod, "'self'");
        // Nessuna origine di rete oltre all'IPC e, solo in sviluppo, al dev server locale.
        let prod_connect = conf["app"]["security"]["csp"]["connect-src"]
            .as_str()
            .unwrap();
        assert_eq!(prod_connect, "ipc: http://ipc.localhost");
    }
}
