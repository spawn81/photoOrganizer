//! Comandi Tauri esposti al frontend. I comandi reali arrivano nel task 6.

/// Comando di prova per la pipeline dei binding.
#[tauri::command]
#[specta::specta]
pub fn ping(name: String) -> String {
    format!("pong {name}")
}
