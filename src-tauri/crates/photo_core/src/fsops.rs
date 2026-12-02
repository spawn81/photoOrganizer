//! Operazioni sul file system che non sovrascrivono mai.
//!
//! - **Sposta, stesso volume:** `hard_link` seguito da `remove_file`. Il link
//!   fallisce in modo atomico se la destinazione esiste. `fs::rename` non si usa
//!   perché su Windows e Unix sostituirebbe un file esistente.
//! - **Sposta, altro volume o file system senza hard link (FAT, rete):** copia su un
//!   file temporaneo nella cartella di destinazione, verifica (dimensione e BLAKE3
//!   riletti dal disco), ripristino della data di modifica, pubblicazione senza
//!   sostituzione e solo dopo rimozione dell'originale.
//! - **Copia:** stesso percorso della copia verificata.
//!
//! Resta una finestra minima di corsa solo sui file system senza hard link: tra il
//! controllo "la destinazione non esiste" e la rinomina finale.

use crate::cancel::CancelToken;
use crate::error::{Error, Result};
use crate::paths::extended;
use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

const BLOCK: usize = 1024 * 1024;
static TMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Come è stata eseguita un'operazione (utile per i log e per i test).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Method {
    HardLink,
    CopyVerified,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct FsOptions {
    /// Salta l'hard link e usa sempre la copia verificata (simula un altro volume).
    pub force_copy_fallback: bool,
}

/// Sposta `src` in `dst` senza mai sovrascrivere. `dst` non deve esistere.
pub fn move_file(src: &Path, dst: &Path, cancel: &CancelToken, opts: &FsOptions) -> Result<Method> {
    let (src, dst) = (extended(src), extended(dst));
    if !opts.force_copy_fallback {
        match fs::hard_link(&src, &dst) {
            Ok(()) => {
                return match fs::remove_file(&src) {
                    Ok(()) => Ok(Method::HardLink),
                    Err(e) => {
                        // Non si lasciano due copie: si annulla il link appena creato.
                        let _ = fs::remove_file(&dst);
                        Err(map_io(e))
                    }
                };
            }
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {
                return Err(Error::DestinationChanged)
            }
            Err(e) if e.kind() == ErrorKind::NotFound => return Err(map_io(e)),
            // EXDEV, file system senza hard link, EPERM su FAT: si prova la copia.
            Err(_) => {}
        }
    }
    copy_verified(&src, &dst, cancel)?;
    if let Err(e) = fs::remove_file(&src) {
        let _ = fs::remove_file(&dst);
        return Err(map_io(e));
    }
    Ok(Method::CopyVerified)
}

/// Copia `src` in `dst` con verifica, senza mai sovrascrivere. `src` resta al suo posto.
pub fn copy_file(src: &Path, dst: &Path, cancel: &CancelToken) -> Result<Method> {
    copy_verified(&extended(src), &extended(dst), cancel)?;
    Ok(Method::CopyVerified)
}

fn copy_verified(src: &Path, dst: &Path, cancel: &CancelToken) -> Result<()> {
    copy_verified_with(src, dst, cancel, |_| {}, |_| {})
}

/// Corpo della copia verificata, con due punti di intervento per i test:
/// `on_block` dopo ogni blocco scritto, `before_verify` prima della verifica.
fn copy_verified_with(
    src: &Path,
    dst: &Path,
    cancel: &CancelToken,
    mut on_block: impl FnMut(usize),
    before_verify: impl FnOnce(&Path),
) -> Result<()> {
    if fs::symlink_metadata(dst).is_ok() {
        return Err(Error::DestinationChanged);
    }
    let src_meta = fs::metadata(src).map_err(map_io)?;
    let tmp = temp_path(dst);
    let outcome = write_temp(src, &tmp, cancel, &mut on_block).and_then(|(len, hash)| {
        before_verify(&tmp);
        verify_temp(&tmp, len, hash, cancel)?;
        if let Ok(modified) = src_meta.modified() {
            set_modified(&tmp, modified)?;
        }
        publish_no_overwrite(&tmp, dst)
    });
    // In ogni caso il temporaneo non deve restare.
    let _ = fs::remove_file(&tmp);
    outcome
}

/// Scrive `tmp` leggendo `src`; restituisce lunghezza e hash dei byte letti.
fn write_temp(
    src: &Path,
    tmp: &Path,
    cancel: &CancelToken,
    on_block: &mut impl FnMut(usize),
) -> Result<(u64, [u8; 32])> {
    let mut input = File::open(src).map_err(map_io)?;
    let mut output = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(tmp)
        .map_err(map_io)?;
    let mut hasher = blake3::Hasher::new();
    let mut buf = vec![0u8; BLOCK];
    let mut len = 0u64;
    loop {
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        let n = input.read(&mut buf).map_err(map_io)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        output.write_all(&buf[..n]).map_err(map_io)?;
        len += n as u64;
        on_block(n);
    }
    output.sync_all().map_err(map_io)?;
    Ok((len, *hasher.finalize().as_bytes()))
}

/// Imposta la data di modifica di un file.
fn set_modified(path: &Path, time: std::time::SystemTime) -> Result<()> {
    let file = OpenOptions::new().write(true).open(path).map_err(map_io)?;
    file.set_times(fs::FileTimes::new().set_modified(time))
        .map_err(map_io)
}

/// Rilegge `tmp` dal disco e confronta dimensione e hash con quelli della sorgente.
fn verify_temp(tmp: &Path, len: u64, hash: [u8; 32], cancel: &CancelToken) -> Result<()> {
    let meta = fs::metadata(tmp).map_err(map_io)?;
    if meta.len() != len {
        return Err(Error::VerifyFailed);
    }
    if crate::hashing::hash_file(tmp, cancel)? != hash {
        return Err(Error::VerifyFailed);
    }
    Ok(())
}

/// Pubblica `tmp` come `dst` senza sostituire un file esistente.
fn publish_no_overwrite(tmp: &Path, dst: &Path) -> Result<()> {
    match fs::hard_link(tmp, dst) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == ErrorKind::AlreadyExists => Err(Error::DestinationChanged),
        Err(_) => {
            // File system senza hard link: controllo e rinomina (finestra di corsa minima).
            if fs::symlink_metadata(dst).is_ok() {
                return Err(Error::DestinationChanged);
            }
            fs::rename(tmp, dst).map_err(map_io)
        }
    }
}

/// Nome del file temporaneo nella stessa cartella della destinazione.
/// Inizia con il punto, quindi la scansione lo ignora.
fn temp_path(dst: &Path) -> PathBuf {
    let n = TMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let name = dst
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    dst.with_file_name(format!(
        ".{name}.{}-{n}.photoorganizer-tmp",
        std::process::id()
    ))
}

/// Traduce gli errori di I/O in errori di dominio, riconoscendo "file in uso" su Windows.
pub fn map_io(e: std::io::Error) -> Error {
    #[cfg(windows)]
    {
        // 32 = ERROR_SHARING_VIOLATION, 33 = ERROR_LOCK_VIOLATION.
        if matches!(e.raw_os_error(), Some(32) | Some(33)) {
            return Error::InUse;
        }
    }
    Error::from(e)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    fn write(p: &Path, bytes: &[u8]) {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, bytes).unwrap();
    }

    fn mtime(p: &Path) -> u64 {
        fs::metadata(p)
            .unwrap()
            .modified()
            .unwrap()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs()
    }

    fn set_old_mtime(p: &Path) {
        set_modified(
            p,
            SystemTime::UNIX_EPOCH + Duration::from_secs(1_500_000_000),
        )
        .unwrap();
    }

    fn no_tmp_files(dir: &Path) -> bool {
        fs::read_dir(dir).unwrap().all(|e| {
            !e.unwrap()
                .file_name()
                .to_string_lossy()
                .ends_with(".photoorganizer-tmp")
        })
    }

    fn t() -> CancelToken {
        CancelToken::new()
    }

    #[test]
    fn sposta_con_hard_link_sullo_stesso_volume() {
        let d = tempfile::tempdir().unwrap();
        let (src, dst) = (d.path().join("a.jpg"), d.path().join("2024/03/a.jpg"));
        write(&src, b"contenuto");
        fs::create_dir_all(dst.parent().unwrap()).unwrap();
        set_old_mtime(&src);
        let m = move_file(&src, &dst, &t(), &FsOptions::default()).unwrap();
        assert_eq!(m, Method::HardLink);
        assert!(!src.exists());
        assert_eq!(fs::read(&dst).unwrap(), b"contenuto");
        assert_eq!(mtime(&dst), 1_500_000_000);
    }

    #[test]
    fn sposta_non_sovrascrive() {
        let d = tempfile::tempdir().unwrap();
        let (src, dst) = (d.path().join("a.jpg"), d.path().join("b.jpg"));
        write(&src, b"nuovo");
        write(&dst, b"esistente");
        let e = move_file(&src, &dst, &t(), &FsOptions::default()).unwrap_err();
        assert_eq!(e.code(), "destination_changed");
        assert_eq!(fs::read(&src).unwrap(), b"nuovo");
        assert_eq!(fs::read(&dst).unwrap(), b"esistente");
    }

    #[test]
    fn copia_verificata_mantiene_l_originale_e_la_data() {
        let d = tempfile::tempdir().unwrap();
        let (src, dst) = (d.path().join("a.jpg"), d.path().join("out/a.jpg"));
        write(&src, b"contenuto");
        fs::create_dir_all(dst.parent().unwrap()).unwrap();
        set_old_mtime(&src);
        assert_eq!(copy_file(&src, &dst, &t()).unwrap(), Method::CopyVerified);
        assert_eq!(fs::read(&src).unwrap(), b"contenuto");
        assert_eq!(fs::read(&dst).unwrap(), b"contenuto");
        assert_eq!(mtime(&dst), 1_500_000_000);
        assert!(no_tmp_files(dst.parent().unwrap()));
    }

    #[test]
    fn copia_non_sovrascrive() {
        let d = tempfile::tempdir().unwrap();
        let (src, dst) = (d.path().join("a.jpg"), d.path().join("b.jpg"));
        write(&src, b"nuovo");
        write(&dst, b"esistente");
        let e = copy_file(&src, &dst, &t()).unwrap_err();
        assert_eq!(e.code(), "destination_changed");
        assert_eq!(fs::read(&dst).unwrap(), b"esistente");
        assert!(no_tmp_files(d.path()));
    }

    #[test]
    fn spostamento_con_copia_verificata_come_tra_volumi_diversi() {
        let d = tempfile::tempdir().unwrap();
        let (src, dst) = (d.path().join("a.jpg"), d.path().join("out/a.jpg"));
        write(&src, b"contenuto");
        fs::create_dir_all(dst.parent().unwrap()).unwrap();
        set_old_mtime(&src);
        let opts = FsOptions {
            force_copy_fallback: true,
        };
        assert_eq!(
            move_file(&src, &dst, &t(), &opts).unwrap(),
            Method::CopyVerified
        );
        assert!(!src.exists());
        assert_eq!(fs::read(&dst).unwrap(), b"contenuto");
        assert_eq!(mtime(&dst), 1_500_000_000);
        assert!(no_tmp_files(dst.parent().unwrap()));
    }

    #[test]
    fn il_fallback_non_sovrascrive_e_lascia_l_originale() {
        let d = tempfile::tempdir().unwrap();
        let (src, dst) = (d.path().join("a.jpg"), d.path().join("b.jpg"));
        write(&src, b"nuovo");
        write(&dst, b"esistente");
        let opts = FsOptions {
            force_copy_fallback: true,
        };
        let e = move_file(&src, &dst, &t(), &opts).unwrap_err();
        assert_eq!(e.code(), "destination_changed");
        assert_eq!(fs::read(&src).unwrap(), b"nuovo");
        assert_eq!(fs::read(&dst).unwrap(), b"esistente");
        assert!(no_tmp_files(d.path()));
    }

    #[test]
    fn file_grande_piu_blocchi() {
        let d = tempfile::tempdir().unwrap();
        let (src, dst) = (d.path().join("v.mp4"), d.path().join("out/v.mp4"));
        let data: Vec<u8> = (0..(BLOCK * 2 + 5)).map(|i| (i % 253) as u8).collect();
        write(&src, &data);
        fs::create_dir_all(dst.parent().unwrap()).unwrap();
        let opts = FsOptions {
            force_copy_fallback: true,
        };
        move_file(&src, &dst, &t(), &opts).unwrap();
        assert_eq!(fs::read(&dst).unwrap(), data);
    }

    #[test]
    fn annullamento_prima_di_iniziare_non_lascia_nulla() {
        let d = tempfile::tempdir().unwrap();
        let (src, dst) = (d.path().join("a.jpg"), d.path().join("b.jpg"));
        write(&src, b"x");
        let c = t();
        c.cancel();
        let e = copy_verified_with(&src, &dst, &c, |_| {}, |_| {}).unwrap_err();
        assert_eq!(e.code(), "cancelled");
        assert!(!dst.exists());
        assert!(no_tmp_files(d.path()));
    }

    #[test]
    fn annullamento_a_meta_copia_rimuove_il_temporaneo() {
        let d = tempfile::tempdir().unwrap();
        let (src, dst) = (d.path().join("v.mp4"), d.path().join("out.mp4"));
        write(&src, &vec![7u8; BLOCK * 3]);
        let c = t();
        let e = copy_verified_with(&src, &dst, &c, |_| c.cancel(), |_| {}).unwrap_err();
        assert_eq!(e.code(), "cancelled");
        assert!(!dst.exists());
        assert!(src.exists());
        assert!(no_tmp_files(d.path()));
    }

    #[test]
    fn copia_corrotta_e_rilevata_dalla_verifica() {
        let d = tempfile::tempdir().unwrap();
        let (src, dst) = (d.path().join("a.jpg"), d.path().join("b.jpg"));
        write(&src, b"contenuto originale");
        let e = copy_verified_with(
            &src,
            &dst,
            &t(),
            |_| {},
            |tmp| {
                // Simula un errore di scrittura: il file sul disco differisce da quanto letto.
                fs::write(tmp, b"contenuto corrotto!").unwrap();
            },
        )
        .unwrap_err();
        assert_eq!(e.code(), "verify_failed");
        assert!(!dst.exists());
        assert!(src.exists());
        assert!(no_tmp_files(d.path()));
    }

    #[test]
    fn copia_troncata_e_rilevata_dalla_verifica() {
        let d = tempfile::tempdir().unwrap();
        let (src, dst) = (d.path().join("a.jpg"), d.path().join("b.jpg"));
        write(&src, b"contenuto originale");
        let e = copy_verified_with(
            &src,
            &dst,
            &t(),
            |_| {},
            |tmp| {
                fs::write(tmp, b"contenuto").unwrap();
            },
        )
        .unwrap_err();
        assert_eq!(e.code(), "verify_failed");
        assert!(!dst.exists());
    }

    #[test]
    fn sorgente_inesistente_da_errore_senza_creare_file() {
        let d = tempfile::tempdir().unwrap();
        let dst = d.path().join("b.jpg");
        let e = move_file(
            &d.path().join("manca.jpg"),
            &dst,
            &t(),
            &FsOptions::default(),
        )
        .unwrap_err();
        assert_eq!(e.code(), "io");
        let e = copy_file(&d.path().join("manca.jpg"), &dst, &t()).unwrap_err();
        assert_eq!(e.code(), "io");
        assert!(!dst.exists());
        assert!(no_tmp_files(d.path()));
    }

    #[test]
    fn cartella_di_destinazione_mancante_da_errore_e_non_tocca_la_sorgente() {
        let d = tempfile::tempdir().unwrap();
        let src = d.path().join("a.jpg");
        write(&src, b"x");
        let dst = d.path().join("manca/a.jpg");
        assert!(move_file(&src, &dst, &t(), &FsOptions::default()).is_err());
        assert!(move_file(
            &src,
            &dst,
            &t(),
            &FsOptions {
                force_copy_fallback: true
            }
        )
        .is_err());
        assert!(copy_file(&src, &dst, &t()).is_err());
        assert!(src.exists());
    }

    #[cfg(unix)]
    #[test]
    fn permesso_negato_sulla_destinazione_e_un_errore_gestito() {
        use std::os::unix::fs::PermissionsExt;
        let d = tempfile::tempdir().unwrap();
        let src = d.path().join("a.jpg");
        write(&src, b"x");
        let ro = d.path().join("sola_lettura");
        fs::create_dir(&ro).unwrap();
        fs::set_permissions(&ro, fs::Permissions::from_mode(0o555)).unwrap();
        let r = move_file(&src, &ro.join("a.jpg"), &t(), &FsOptions::default());
        fs::set_permissions(&ro, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(r.is_err());
        assert!(src.exists(), "la sorgente non deve sparire");
        assert!(no_tmp_files(&ro));
    }

    #[test]
    fn il_nome_temporaneo_e_nascosto_e_unico() {
        let a = temp_path(Path::new("/x/foto.jpg"));
        let b = temp_path(Path::new("/x/foto.jpg"));
        assert_ne!(a, b);
        let name = a.file_name().unwrap().to_string_lossy().into_owned();
        assert!(name.starts_with('.') && name.ends_with(".photoorganizer-tmp"));
        assert_eq!(a.parent(), Some(Path::new("/x")));
    }
}
