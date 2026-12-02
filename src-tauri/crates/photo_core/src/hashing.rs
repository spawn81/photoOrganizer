//! Hash BLAKE3 a blocchi e confronto del contenuto di due file.

use crate::cancel::CancelToken;
use crate::error::{Error, Result};
use std::fs::{self, File};
use std::io::Read;
use std::path::Path;

/// Dimensione del blocco di lettura: 1 MiB, mai un file intero in memoria.
const BLOCK: usize = 1024 * 1024;

/// Hash BLAKE3 di un file, con controllo dell'annullamento a ogni blocco.
pub fn hash_file(path: &Path, cancel: &CancelToken) -> Result<[u8; 32]> {
    let mut file = File::open(path)?;
    let mut hasher = blake3::Hasher::new();
    let mut buf = vec![0u8; BLOCK];
    loop {
        if cancel.is_cancelled() {
            return Err(Error::Cancelled);
        }
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(*hasher.finalize().as_bytes())
}

/// Vero se `a` e `b` sono file regolari con dimensione e hash uguali.
///
/// L'hash si calcola solo se le dimensioni coincidono (R7.6). I link simbolici
/// non si seguono: un link non è mai considerato "uguale" a un file.
pub fn same_content(a: &Path, b: &Path, cancel: &CancelToken) -> Result<bool> {
    let (ma, mb) = (fs::symlink_metadata(a)?, fs::symlink_metadata(b)?);
    if !ma.is_file() || !mb.is_file() || ma.len() != mb.len() {
        return Ok(false);
    }
    Ok(hash_file(a, cancel)? == hash_file(b, cancel)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(dir: &Path, name: &str, bytes: &[u8]) -> std::path::PathBuf {
        let p = dir.join(name);
        std::fs::write(&p, bytes).unwrap();
        p
    }

    #[test]
    fn hash_noto() {
        let d = tempfile::tempdir().unwrap();
        let p = write(d.path(), "a", b"");
        let h = hash_file(&p, &CancelToken::new()).unwrap();
        assert_eq!(h, *blake3::hash(b"").as_bytes());
    }

    #[test]
    fn file_piu_grande_di_un_blocco() {
        let d = tempfile::tempdir().unwrap();
        let data: Vec<u8> = (0..(BLOCK * 2 + 17)).map(|i| (i % 251) as u8).collect();
        let p = write(d.path(), "grande", &data);
        let h = hash_file(&p, &CancelToken::new()).unwrap();
        assert_eq!(h, *blake3::hash(&data).as_bytes());
    }

    #[test]
    fn contenuti_uguali_e_diversi() {
        let d = tempfile::tempdir().unwrap();
        let a = write(d.path(), "a", b"abcd");
        let b = write(d.path(), "b", b"abcd");
        let c = write(d.path(), "c", b"abce");
        let t = CancelToken::new();
        assert!(same_content(&a, &b, &t).unwrap());
        assert!(!same_content(&a, &c, &t).unwrap());
    }

    #[test]
    fn dimensioni_diverse_non_aprono_i_file() {
        let d = tempfile::tempdir().unwrap();
        let a = write(d.path(), "a", b"abcd");
        let b = write(d.path(), "b", b"abcde");
        // Se l'hash fosse calcolato, la lettura fallirebbe per i permessi.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&a, std::fs::Permissions::from_mode(0o000)).unwrap();
            std::fs::set_permissions(&b, std::fs::Permissions::from_mode(0o000)).unwrap();
        }
        let r = same_content(&a, &b, &CancelToken::new());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&a, std::fs::Permissions::from_mode(0o644)).unwrap();
            std::fs::set_permissions(&b, std::fs::Permissions::from_mode(0o644)).unwrap();
        }
        assert!(!r.unwrap());
    }

    #[test]
    fn una_cartella_non_e_uguale_a_un_file() {
        let d = tempfile::tempdir().unwrap();
        let a = write(d.path(), "a", b"x");
        assert!(!same_content(&a, d.path(), &CancelToken::new()).unwrap());
    }

    #[cfg(unix)]
    #[test]
    fn un_link_simbolico_non_e_mai_uguale() {
        let d = tempfile::tempdir().unwrap();
        let a = write(d.path(), "a", b"x");
        let link = d.path().join("l");
        std::os::unix::fs::symlink(&a, &link).unwrap();
        assert!(!same_content(&a, &link, &CancelToken::new()).unwrap());
    }

    #[test]
    fn l_annullamento_interrompe_l_hash() {
        let d = tempfile::tempdir().unwrap();
        let a = write(d.path(), "a", b"abcd");
        let t = CancelToken::new();
        t.cancel();
        assert_eq!(hash_file(&a, &t).unwrap_err().code(), "cancelled");
    }
}
