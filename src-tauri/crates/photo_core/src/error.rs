//! Errori di dominio. Ogni errore ha un `code` stabile: il frontend lo traduce
//! (`error.<code>`) nella lingua scelta, quindi qui non c'è testo per l'utente.

use thiserror::Error;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug, Error)]
pub enum Error {
    #[error("non è una cartella")]
    NotADirectory,
    #[error("cartella non consentita")]
    ForbiddenFolder,
    #[error("permesso negato")]
    PermissionDenied,
    #[error("file in uso")]
    InUse,
    #[error("la destinazione è cambiata dopo l'anteprima")]
    DestinationChanged,
    #[error("verifica della copia fallita")]
    VerifyFailed,
    #[error("versione del manifest sconosciuta: {0}")]
    ManifestVersion(u32),
    #[error("manifest non valido: {0}")]
    ManifestInvalid(String),
    #[error("nessuna operazione da annullare")]
    NothingToUndo,
    #[error("il file da ripristinare non c'è più")]
    UndoMissing,
    #[error("il file è stato modificato dopo l'operazione")]
    UndoModified,
    #[error("la posizione originale è occupata")]
    UndoSourceOccupied,
    #[error("operazione annullata")]
    Cancelled,
    #[error("errore di I/O: {0}")]
    Io(std::io::Error),
}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        match e.kind() {
            std::io::ErrorKind::PermissionDenied => Error::PermissionDenied,
            _ => Error::Io(e),
        }
    }
}

impl Error {
    /// Codice stabile usato dal frontend come chiave di traduzione.
    pub fn code(&self) -> &'static str {
        match self {
            Error::NotADirectory => "not_a_directory",
            Error::ForbiddenFolder => "forbidden_folder",
            Error::PermissionDenied => "permission_denied",
            Error::InUse => "in_use",
            Error::DestinationChanged => "destination_changed",
            Error::VerifyFailed => "verify_failed",
            Error::ManifestVersion(_) => "manifest_version",
            Error::ManifestInvalid(_) => "manifest_invalid",
            Error::NothingToUndo => "nothing_to_undo",
            Error::UndoMissing => "undo_missing",
            Error::UndoModified => "undo_modified",
            Error::UndoSourceOccupied => "undo_source_occupied",
            Error::Cancelled => "cancelled",
            Error::Io(_) => "io",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codici_stabili() {
        assert_eq!(Error::NotADirectory.code(), "not_a_directory");
        assert_eq!(Error::ManifestVersion(9).code(), "manifest_version");
    }

    #[test]
    fn io_si_converte_con_from() {
        let e: Error = std::io::Error::from(std::io::ErrorKind::NotFound).into();
        assert_eq!(e.code(), "io");
    }

    #[test]
    fn permesso_negato_ha_un_codice_proprio() {
        let e: Error = std::io::Error::from(std::io::ErrorKind::PermissionDenied).into();
        assert_eq!(e.code(), "permission_denied");
    }
}
