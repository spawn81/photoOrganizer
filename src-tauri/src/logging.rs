//! Log su file nella cartella dati dell'app, con rotazione giornaliera e gli ultimi
//! 7 file conservati.
//!
//! Privacy: a livello `info` e `warn` si registrano solo conteggi e codici di errore,
//! mai nomi di file o percorsi. Le funzioni `log_*` accettano soltanto strutture di
//! conteggi, così un nome di file non può finire nel log per distrazione.

use photo_core::model::{ExecutionReport, PlanCounts, UndoReport};
use std::path::Path;
use tracing_appender::non_blocking::{NonBlocking, WorkerGuard};
use tracing_appender::rolling::{RollingFileAppender, Rotation};
use tracing_subscriber::filter::LevelFilter;

/// Quanti file di log si conservano.
pub const KEEP_LOG_FILES: usize = 7;

/// Tiene vivo il thread di scrittura: va conservato finché l'app gira.
pub struct LogGuard(#[allow(dead_code)] WorkerGuard);

/// Writer su file ruotato in `dir`.
pub fn file_writer(dir: &Path) -> Result<(NonBlocking, WorkerGuard), String> {
    let appender = RollingFileAppender::builder()
        .rotation(Rotation::DAILY)
        .filename_prefix("photo-organizer")
        .filename_suffix("log")
        .max_log_files(KEEP_LOG_FILES)
        .build(dir)
        .map_err(|e| e.to_string())?;
    Ok(tracing_appender::non_blocking(appender))
}

/// Livello di log: `info` salvo diversa richiesta in `PHOTO_ORGANIZER_LOG`.
pub fn level_from(value: Option<&str>) -> LevelFilter {
    value
        .and_then(|v| v.trim().parse::<LevelFilter>().ok())
        .unwrap_or(LevelFilter::INFO)
}

/// Installa il log globale. Se non riesce (cartella non scrivibile) l'app parte
/// comunque, senza log su file.
pub fn init(logs_dir: &Path) -> Option<LogGuard> {
    if std::fs::create_dir_all(logs_dir).is_err() {
        return None;
    }
    let (writer, guard) = file_writer(logs_dir).ok()?;
    let level = level_from(std::env::var("PHOTO_ORGANIZER_LOG").ok().as_deref());
    let subscriber = tracing_subscriber::fmt()
        .with_writer(writer)
        .with_ansi(false)
        .with_max_level(level)
        .finish();
    tracing::subscriber::set_global_default(subscriber).ok()?;
    install_panic_hook();
    tracing::info!(versione = env!("CARGO_PKG_VERSION"), "app avviata");
    Some(LogGuard(guard))
}

/// Registra i panic con il solo punto del codice, senza il messaggio (potrebbe
/// contenere percorsi).
fn install_panic_hook() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let place = info
            .location()
            .map(|l| format!("{}:{}", l.file(), l.line()))
            .unwrap_or_else(|| "sconosciuto".into());
        tracing::error!(posizione = %place, "panic");
        previous(info);
    }));
}

pub fn log_plan(counts: &PlanCounts) {
    tracing::info!(
        totale = counts.total,
        ok = counts.ok,
        conflitti = counts.conflict,
        duplicati = counts.duplicate,
        senza_data = counts.no_date,
        ignorati = counts.ignored,
        gia_a_posto = counts.already_in_place,
        "anteprima pronta"
    );
}

pub fn log_exec(report: &ExecutionReport) {
    tracing::info!(
        op = %report.op_id,
        spostati = report.moved,
        copiati = report.copied,
        saltati = report.skipped,
        duplicati = report.duplicates,
        errori = report.errors.len(),
        annullata = report.cancelled,
        "esecuzione terminata"
    );
    // Solo i codici, raggruppati: mai i nomi dei file.
    for (code, n) in count_codes(report.errors.iter().map(|e| e.code.as_str())) {
        tracing::warn!(codice = %code, quanti = n, "errori durante l'esecuzione");
    }
}

pub fn log_undo(report: &UndoReport) {
    tracing::info!(
        op = %report.op_id,
        ripristinati = report.restored,
        copie_rimosse = report.removed_copies,
        gia_ripristinati = report.already_restored,
        cartelle_rimosse = report.removed_dirs,
        errori = report.errors.len(),
        annullato = report.cancelled,
        "undo terminato"
    );
    for (code, n) in count_codes(report.errors.iter().map(|e| e.code.as_str())) {
        tracing::warn!(codice = %code, quanti = n, "errori durante l'undo");
    }
}

fn count_codes<'a>(codes: impl Iterator<Item = &'a str>) -> Vec<(String, u32)> {
    let mut map: std::collections::BTreeMap<String, u32> = std::collections::BTreeMap::new();
    for c in codes {
        *map.entry(c.to_string()).or_default() += 1;
    }
    map.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use photo_core::model::ItemError;
    use std::io::Write;
    use std::sync::{Arc, Mutex};

    /// Writer che accumula in memoria, per leggere ciò che il log produce.
    #[derive(Clone, Default)]
    struct Buf(Arc<Mutex<Vec<u8>>>);
    impl Write for Buf {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(b);
            Ok(b.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for Buf {
        type Writer = Buf;
        fn make_writer(&'a self) -> Buf {
            self.clone()
        }
    }

    fn capture(f: impl FnOnce()) -> String {
        let buf = Buf::default();
        let sub = tracing_subscriber::fmt()
            .with_writer(buf.clone())
            .with_ansi(false)
            .with_max_level(LevelFilter::DEBUG)
            .finish();
        tracing::subscriber::with_default(sub, f);
        let out = buf.0.lock().unwrap().clone();
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn il_livello_predefinito_e_info() {
        assert_eq!(level_from(None), LevelFilter::INFO);
        assert_eq!(level_from(Some("rumore")), LevelFilter::INFO);
        assert_eq!(level_from(Some(" debug ")), LevelFilter::DEBUG);
        assert_eq!(level_from(Some("off")), LevelFilter::OFF);
    }

    #[test]
    fn il_log_di_esecuzione_ha_conteggi_e_codici_ma_mai_nomi_di_file() {
        let report = ExecutionReport {
            op_id: "op-1".into(),
            moved: 3,
            skipped: 1,
            errors: vec![
                ItemError {
                    id: 1,
                    name: "IMG_SEGRETA_2024.jpg".into(),
                    code: "permission_denied".into(),
                    detail: Some("/Users/mario/Foto/IMG_SEGRETA_2024.jpg: permesso negato".into()),
                },
                ItemError {
                    id: 2,
                    name: "altra_foto.jpg".into(),
                    code: "permission_denied".into(),
                    detail: None,
                },
            ],
            ..ExecutionReport::default()
        };
        let log = capture(|| log_exec(&report));
        assert!(log.contains("spostati=3"), "{log}");
        assert!(log.contains("errori=2"), "{log}");
        assert!(log.contains("permission_denied"), "{log}");
        assert!(log.contains("quanti=2"), "{log}");
        for vietato in ["IMG_SEGRETA", "altra_foto", "/Users/mario", ".jpg"] {
            assert!(!log.contains(vietato), "il log contiene {vietato}: {log}");
        }
    }

    #[test]
    fn il_log_dell_undo_non_contiene_nomi() {
        let report = UndoReport {
            restored: 2,
            errors: vec![ItemError {
                id: 0,
                name: "riservato.png".into(),
                code: "undo_modified".into(),
                detail: Some("riservato.png".into()),
            }],
            ..UndoReport::default()
        };
        let log = capture(|| log_undo(&report));
        assert!(
            log.contains("ripristinati=2") && log.contains("undo_modified"),
            "{log}"
        );
        assert!(!log.contains("riservato"), "{log}");
    }

    #[test]
    fn il_log_del_piano_riporta_i_conteggi() {
        let counts = PlanCounts {
            total: 10,
            ok: 7,
            conflict: 2,
            ..PlanCounts::default()
        };
        let log = capture(|| log_plan(&counts));
        assert!(
            log.contains("totale=10") && log.contains("conflitti=2"),
            "{log}"
        );
    }

    #[test]
    fn il_file_di_log_si_crea_nella_cartella_dei_log() {
        let dir = tempfile::tempdir().unwrap();
        let (writer, guard) = file_writer(dir.path()).unwrap();
        let sub = tracing_subscriber::fmt()
            .with_writer(writer)
            .with_ansi(false)
            .finish();
        tracing::subscriber::with_default(sub, || tracing::info!("prova di scrittura"));
        drop(guard); // svuota il buffer del thread di scrittura
        let files: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        assert_eq!(files.len(), 1);
        let name = files[0].file_name().unwrap().to_string_lossy().into_owned();
        assert!(
            name.starts_with("photo-organizer") && name.ends_with(".log"),
            "{name}"
        );
        assert!(std::fs::read_to_string(&files[0])
            .unwrap()
            .contains("prova di scrittura"));
    }

    #[test]
    fn si_conservano_solo_gli_ultimi_sette_file() {
        let dir = tempfile::tempdir().unwrap();
        // Dieci file di giorni passati: all'apertura del writer i più vecchi si eliminano.
        for day in 1..=10 {
            std::fs::write(
                dir.path()
                    .join(format!("photo-organizer.2020-01-{day:02}.log")),
                b"x",
            )
            .unwrap();
        }
        let (_w, guard) = file_writer(dir.path()).unwrap();
        drop(guard);
        let n = std::fs::read_dir(dir.path()).unwrap().count();
        assert!(n <= KEEP_LOG_FILES, "file di log rimasti: {n}");
    }
}
