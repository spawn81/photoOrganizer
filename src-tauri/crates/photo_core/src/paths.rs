//! Validazione dei percorsi, cartelle vietate e percorsi lunghi su Windows.

use crate::error::{Error, Result};
use std::path::{Path, PathBuf};

/// Insieme di cartelle che l'app non deve mai usare come sorgente o destinazione.
#[derive(Debug, Clone, Default)]
pub struct Forbidden {
    /// Vietate la cartella stessa e tutto ciò che contiene.
    pub tree: Vec<PathBuf>,
    /// Vietata solo la cartella stessa (contenitori come `/Users`).
    pub exact: Vec<PathBuf>,
    /// Confronto senza distinzione di maiuscole (Windows).
    pub case_insensitive: bool,
}

impl Forbidden {
    /// Elenco per il sistema operativo corrente.
    pub fn for_current_os() -> Self {
        #[cfg(windows)]
        {
            let env_or = |key: &str, default: &str| {
                PathBuf::from(std::env::var_os(key).unwrap_or_else(|| default.into()))
            };
            Forbidden {
                tree: vec![
                    env_or("SystemRoot", r"C:\Windows"),
                    env_or("ProgramFiles", r"C:\Program Files"),
                    env_or("ProgramFiles(x86)", r"C:\Program Files (x86)"),
                    env_or("ProgramData", r"C:\ProgramData"),
                ],
                exact: vec![PathBuf::from(r"C:\Users")],
                case_insensitive: true,
            }
        }
        #[cfg(not(windows))]
        {
            let p = |s: &str| PathBuf::from(s);
            Forbidden {
                tree: [
                    "/System",
                    "/Library",
                    "/usr",
                    "/bin",
                    "/sbin",
                    "/etc",
                    "/dev",
                    "/Applications",
                ]
                .map(p)
                .to_vec(),
                // `/var` e `/private` sono solo contenitori: le cartelle temporanee
                // dell'utente stanno sotto `/private/var/folders`.
                exact: [
                    "/Users", "/home", "/var", "/private", "/Volumes", "/opt", "/tmp",
                ]
                .map(p)
                .to_vec(),
                case_insensitive: false,
            }
        }
    }

    /// Vero se `path` (già assoluto e normalizzato) non può essere usato.
    pub fn is_forbidden(&self, path: &Path) -> bool {
        // Radice di unità o di file system.
        if path.parent().is_none() {
            return true;
        }
        let norm = |p: &Path| -> PathBuf {
            let s = strip_verbatim(&p.to_string_lossy()).to_string();
            if self.case_insensitive {
                PathBuf::from(s.to_lowercase())
            } else {
                PathBuf::from(s)
            }
        };
        let target = norm(path);
        self.exact.iter().any(|e| norm(e) == target)
            || self.tree.iter().any(|t| target.starts_with(norm(t)))
    }
}

/// Valida una cartella scelta dall'utente e restituisce il percorso canonico
/// (senza prefisso `\\?\` su Windows, per mostrarlo e confrontarlo).
pub fn validate_folder(path: &Path) -> Result<PathBuf> {
    validate_folder_with(path, &Forbidden::for_current_os())
}

pub fn validate_folder_with(path: &Path, forbidden: &Forbidden) -> Result<PathBuf> {
    let meta = std::fs::metadata(path)?;
    if !meta.is_dir() {
        return Err(Error::NotADirectory);
    }
    let canonical = std::fs::canonicalize(path)?;
    let simple = PathBuf::from(strip_verbatim(&canonical.to_string_lossy()));
    // Un percorso non UTF-8 non può passare da `to_string_lossy` senza perdite:
    // in quel caso si tiene il canonico così com'è.
    let result = if canonical.to_str().is_some() {
        simple
    } else {
        canonical
    };
    if forbidden.is_forbidden(&result) {
        return Err(Error::ForbiddenFolder);
    }
    Ok(result)
}

/// Rimuove il prefisso `\\?\` dei percorsi canonici di Windows (non per i UNC).
pub fn strip_verbatim(s: &str) -> &str {
    match s.strip_prefix(r"\\?\") {
        Some(rest) if !rest.starts_with("UNC\\") => rest,
        _ => s,
    }
}

/// Lunghezza oltre la quale su Windows serve il prefisso `\\?\` (limite MAX_PATH = 260).
pub const LONG_PATH_THRESHOLD: usize = 240;

/// Versione "estesa" di un percorso assoluto Windows, adatta a più di 260 caratteri.
/// Funzione pura sulle stringhe, così si può testare su ogni piattaforma.
pub fn to_extended_str(s: &str) -> String {
    if s.starts_with(r"\\?\") {
        return s.to_string();
    }
    if let Some(unc) = s.strip_prefix(r"\\") {
        return format!(r"\\?\UNC\{unc}");
    }
    format!(r"\\?\{s}")
}

/// Su Windows converte i percorsi assoluti lunghi nella forma estesa; altrove
/// restituisce il percorso invariato. Va usata prima di ogni operazione sul disco.
pub fn extended(path: &Path) -> PathBuf {
    #[cfg(windows)]
    {
        if let Some(s) = path.to_str() {
            if s.len() >= LONG_PATH_THRESHOLD && path.is_absolute() {
                return PathBuf::from(to_extended_str(&s.replace('/', "\\")));
            }
        }
    }
    path.to_path_buf()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unix_like() -> Forbidden {
        Forbidden {
            tree: vec![PathBuf::from("/System"), PathBuf::from("/usr")],
            exact: vec![PathBuf::from("/Users")],
            case_insensitive: false,
        }
    }

    fn windows_like() -> Forbidden {
        Forbidden {
            tree: vec![
                PathBuf::from("C:/Windows"),
                PathBuf::from("C:/Program Files"),
            ],
            exact: vec![PathBuf::from("C:/Users")],
            case_insensitive: true,
        }
    }

    #[test]
    fn la_radice_e_vietata() {
        assert!(unix_like().is_forbidden(Path::new("/")));
    }

    #[test]
    fn cartelle_di_sistema_e_loro_contenuto_sono_vietati() {
        let f = unix_like();
        assert!(f.is_forbidden(Path::new("/System")));
        assert!(f.is_forbidden(Path::new("/System/Library/Fonts")));
        assert!(f.is_forbidden(Path::new("/usr/share")));
    }

    #[test]
    fn contenitori_sono_vietati_solo_loro() {
        let f = unix_like();
        assert!(f.is_forbidden(Path::new("/Users")));
        assert!(!f.is_forbidden(Path::new("/Users/leon/Foto")));
    }

    #[test]
    fn il_prefisso_di_un_nome_non_basta() {
        // `/usrlocal` non è dentro `/usr`.
        assert!(!unix_like().is_forbidden(Path::new("/usrlocal/foto")));
    }

    #[test]
    fn windows_confronta_senza_maiuscole_e_con_prefisso_esteso() {
        let f = windows_like();
        assert!(f.is_forbidden(Path::new("c:/WINDOWS/System32")));
        assert!(f.is_forbidden(Path::new(r"\\?\C:/Program Files/App")));
        assert!(f.is_forbidden(Path::new("C:/Users")));
        assert!(!f.is_forbidden(Path::new("C:/Users/leon/Foto")));
        assert!(!f.is_forbidden(Path::new("D:/Foto")));
    }

    #[test]
    fn strip_verbatim_toglie_solo_il_prefisso_di_unita() {
        assert_eq!(strip_verbatim(r"\\?\C:\Foto"), r"C:\Foto");
        assert_eq!(
            strip_verbatim(r"\\?\UNC\server\share"),
            r"\\?\UNC\server\share"
        );
        assert_eq!(strip_verbatim("/tmp/foto"), "/tmp/foto");
    }

    #[test]
    fn percorso_esteso_per_unita_e_unc() {
        assert_eq!(to_extended_str(r"C:\Foto\a.jpg"), r"\\?\C:\Foto\a.jpg");
        assert_eq!(
            to_extended_str(r"\\server\share\a.jpg"),
            r"\\?\UNC\server\share\a.jpg"
        );
        assert_eq!(to_extended_str(r"\\?\C:\Foto"), r"\\?\C:\Foto");
    }

    #[test]
    fn validate_folder_accetta_una_cartella_normale() {
        let dir = tempfile::tempdir().unwrap();
        let ok = validate_folder(dir.path()).unwrap();
        assert!(ok.is_dir());
    }

    #[test]
    fn validate_folder_rifiuta_un_file() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a.jpg");
        std::fs::write(&file, b"x").unwrap();
        assert!(matches!(validate_folder(&file), Err(Error::NotADirectory)));
    }

    #[test]
    fn validate_folder_rifiuta_un_percorso_inesistente() {
        let dir = tempfile::tempdir().unwrap();
        let e = validate_folder(&dir.path().join("non_esiste")).unwrap_err();
        assert_eq!(e.code(), "io");
    }

    #[test]
    fn validate_folder_rifiuta_le_cartelle_vietate_reali() {
        let dir = tempfile::tempdir().unwrap();
        let canonical = std::fs::canonicalize(dir.path()).unwrap();
        let forbidden = Forbidden {
            tree: vec![canonical.clone()],
            exact: vec![],
            case_insensitive: false,
        };
        let sub = canonical.join("sub");
        std::fs::create_dir(&sub).unwrap();
        assert!(matches!(
            validate_folder_with(&sub, &forbidden),
            Err(Error::ForbiddenFolder)
        ));
    }

    #[cfg(unix)]
    #[test]
    fn validate_folder_rifiuta_la_radice_di_sistema() {
        assert!(matches!(
            validate_folder(Path::new("/")),
            Err(Error::ForbiddenFolder)
        ));
        assert!(matches!(
            validate_folder(Path::new("/System")),
            Err(Error::ForbiddenFolder) | Err(Error::Io(_))
        ));
    }

    #[cfg(unix)]
    #[test]
    fn le_cartelle_temporanee_dell_utente_sono_consentite() {
        // Su macOS stanno sotto /private/var/folders: non devono essere vietate.
        let dir = tempfile::tempdir().unwrap();
        assert!(validate_folder(dir.path()).is_ok());
    }

    #[cfg(unix)]
    #[test]
    fn percorso_non_utf8_non_va_in_panico() {
        use std::os::unix::ffi::OsStrExt;
        let dir = tempfile::tempdir().unwrap();
        let weird = dir
            .path()
            .join(std::ffi::OsStr::from_bytes(b"cartella_\xff"));
        // APFS (macOS) rifiuta i nomi non UTF-8: in quel caso il percorso non può
        // esistere e il test non ha nulla da verificare.
        if std::fs::create_dir(&weird).is_err() {
            return;
        }
        assert!(validate_folder(&weird).is_ok());
    }
}
