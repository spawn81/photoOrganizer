//! Errore restituito ai comandi: un codice stabile, non testo.
//! Il frontend lo traduce con la chiave `error.<code>` nella lingua scelta.

use serde::Serialize;
use specta::Type;

#[derive(Debug, Clone, Serialize, Type)]
pub struct AppError {
    pub code: String,
    /// Dettaglio tecnico non tradotto (log e "Copia elenco errori").
    pub detail: Option<String>,
}

impl AppError {
    pub fn new(code: &str) -> Self {
        AppError {
            code: code.to_string(),
            detail: None,
        }
    }

    pub fn with_detail(code: &str, detail: impl ToString) -> Self {
        AppError {
            code: code.to_string(),
            detail: Some(detail.to_string()),
        }
    }

    /// Un'altra operazione è già in corso.
    pub fn busy() -> Self {
        AppError::new("busy")
    }

    /// Il piano richiesto non esiste più (sostituito o già eseguito).
    pub fn plan_not_found() -> Self {
        AppError::new("plan_not_found")
    }
}

impl From<photo_core::Error> for AppError {
    fn from(e: photo_core::Error) -> Self {
        AppError {
            code: e.code().to_string(),
            detail: Some(e.to_string()),
        }
    }
}

impl From<tauri::Error> for AppError {
    fn from(e: tauri::Error) -> Self {
        AppError::with_detail("internal", e)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gli_errori_di_dominio_mantengono_il_codice() {
        let e: AppError = photo_core::Error::ForbiddenFolder.into();
        assert_eq!(e.code, "forbidden_folder");
        assert!(e.detail.is_some());
    }

    #[test]
    fn errori_dell_app() {
        assert_eq!(AppError::busy().code, "busy");
        assert_eq!(AppError::plan_not_found().code, "plan_not_found");
    }
}
