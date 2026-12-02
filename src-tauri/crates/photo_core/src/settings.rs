//! Impostazioni persistenti (R12, R13).
//!
//! `settings.json` nella cartella dati dell'app, con `schema_version` e scrittura
//! atomica. La lettura non fallisce mai: un file mancante, corrotto o di una versione
//! sconosciuta restituisce i valori predefiniti (con una nota per il log), e un campo
//! non valido non fa perdere gli altri.

use crate::error::Result;
use crate::fsops::map_io;
use crate::model::{ConflictPolicy, Filters, FolderLang, Layout, Mode, PathRepr, PlanOptions};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use specta::Type;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

pub const SETTINGS_SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type, Default)]
pub enum Theme {
    Light,
    Dark,
    #[default]
    System,
}

/// Lingue dell'interfaccia.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type, Default)]
pub enum UiLang {
    #[default]
    It,
    Cs,
}

impl UiLang {
    /// Lingua dell'interfaccia per un codice locale (`cs`, `cs-CZ`, `it_IT`, ...).
    /// Qualunque altra lingua dà l'italiano (R13.2).
    pub fn from_locale(locale: &str) -> UiLang {
        let primary = locale
            .split(['-', '_'])
            .next()
            .unwrap_or("")
            .to_ascii_lowercase();
        match primary.as_str() {
            "cs" => UiLang::Cs,
            _ => UiLang::It,
        }
    }

    pub fn folder_lang(self) -> FolderLang {
        match self {
            UiLang::It => FolderLang::It,
            UiLang::Cs => FolderLang::Cs,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct Settings {
    pub schema_version: u32,
    pub theme: Theme,
    pub ui_lang: UiLang,
    /// Lingua dei nomi di cartella: indipendente da quella dell'interfaccia dopo il primo avvio.
    pub folder_lang: FolderLang,
    pub layout: Layout,
    pub conflict: ConflictPolicy,
    pub mode: Mode,
    pub recursive: bool,
    pub mtime_fallback: bool,
    pub image_exts: Vec<String>,
    pub video_exts: Vec<String>,
    pub last_folder: Option<PathRepr>,
}

impl Settings {
    /// Valori predefiniti per un primo avvio con il locale indicato (R13.2, R13.3).
    pub fn defaults_for_locale(locale: &str) -> Settings {
        let ui_lang = UiLang::from_locale(locale);
        let filters = Filters::default();
        Settings {
            schema_version: SETTINGS_SCHEMA_VERSION,
            theme: Theme::System,
            ui_lang,
            folder_lang: ui_lang.folder_lang(),
            layout: Layout::default(),
            conflict: ConflictPolicy::default(),
            mode: Mode::default(),
            recursive: false,
            mtime_fallback: true,
            image_exts: filters.image_exts,
            video_exts: filters.video_exts,
            last_folder: None,
        }
    }

    /// Opzioni di piano derivate dalle impostazioni (filtri anno/mese/tipo sono di sessione).
    pub fn to_plan_options(&self) -> PlanOptions {
        PlanOptions {
            filters: Filters {
                image_exts: self.image_exts.clone(),
                video_exts: self.video_exts.clone(),
                ..Filters::default()
            },
            layout: self.layout,
            mode: self.mode,
            recursive: self.recursive,
            conflict: self.conflict,
            mtime_fallback: self.mtime_fallback,
            folder_lang: self.folder_lang,
        }
    }

    /// Porta i valori in forma valida: estensioni pulite, mai entrambe vuote.
    pub fn normalized(mut self) -> Settings {
        self.schema_version = SETTINGS_SCHEMA_VERSION;
        self.image_exts = clean_extensions(&self.image_exts);
        self.video_exts = clean_extensions(&self.video_exts);
        let defaults = Filters::default();
        if self.image_exts.is_empty() && self.video_exts.is_empty() {
            self.image_exts = defaults.image_exts;
            self.video_exts = defaults.video_exts;
        }
        self
    }
}

/// Estensioni in minuscolo, senza punto iniziale, senza duplicati e solo con
/// caratteri alfanumerici.
pub fn clean_extensions(list: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for e in list {
        let e = e.trim().trim_start_matches('.').to_lowercase();
        if !e.is_empty()
            && e.len() <= 10
            && e.chars().all(|c| c.is_ascii_alphanumeric())
            && !out.contains(&e)
        {
            out.push(e);
        }
    }
    out
}

/// Perché sono stati usati i valori predefiniti.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefaultReason {
    Missing,
    Corrupt,
    UnknownVersion(u32),
}

/// Esito della lettura, per il log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadNote {
    Loaded,
    /// File letto, ma alcuni campi non validi sono stati sostituiti dai predefiniti.
    Repaired(Vec<String>),
    Defaulted(DefaultReason),
}

#[derive(Debug, Clone)]
pub struct SettingsStore {
    path: PathBuf,
}

impl SettingsStore {
    pub fn new(base: &Path) -> Self {
        SettingsStore {
            path: base.join("settings.json"),
        }
    }

    /// Legge le impostazioni. Non fallisce mai. `locale` serve solo ai predefiniti.
    pub fn load(&self, locale: &str) -> (Settings, LoadNote) {
        let defaults = Settings::defaults_for_locale(locale);
        let bytes = match fs::read(&self.path) {
            Ok(b) => b,
            Err(_) => return (defaults, LoadNote::Defaulted(DefaultReason::Missing)),
        };
        let Ok(Value::Object(obj)) = serde_json::from_slice::<Value>(&bytes) else {
            return (defaults, LoadNote::Defaulted(DefaultReason::Corrupt));
        };
        let version = obj
            .get("schema_version")
            .and_then(Value::as_u64)
            .map(|v| v as u32);
        match version {
            Some(v) if v == SETTINGS_SCHEMA_VERSION => {}
            Some(v) => {
                return (
                    defaults,
                    LoadNote::Defaulted(DefaultReason::UnknownVersion(v)),
                )
            }
            None => return (defaults, LoadNote::Defaulted(DefaultReason::Corrupt)),
        }

        let mut bad: Vec<String> = Vec::new();
        let mut field = |name: &str| -> Option<Value> { obj.get(name).cloned() };
        let d = defaults.clone();
        let s = Settings {
            schema_version: SETTINGS_SCHEMA_VERSION,
            theme: take(&mut field, "theme", d.theme, &mut bad),
            ui_lang: take(&mut field, "ui_lang", d.ui_lang, &mut bad),
            folder_lang: take(&mut field, "folder_lang", d.folder_lang, &mut bad),
            layout: take(&mut field, "layout", d.layout, &mut bad),
            conflict: take(&mut field, "conflict", d.conflict, &mut bad),
            mode: take(&mut field, "mode", d.mode, &mut bad),
            recursive: take(&mut field, "recursive", d.recursive, &mut bad),
            mtime_fallback: take(&mut field, "mtime_fallback", d.mtime_fallback, &mut bad),
            image_exts: take(&mut field, "image_exts", d.image_exts, &mut bad),
            video_exts: take(&mut field, "video_exts", d.video_exts, &mut bad),
            last_folder: take(&mut field, "last_folder", d.last_folder, &mut bad),
        };
        let note = if bad.is_empty() {
            LoadNote::Loaded
        } else {
            LoadNote::Repaired(bad)
        };
        (s.normalized(), note)
    }

    /// Salva in modo atomico (file temporaneo + rinomina).
    pub fn save(&self, settings: &Settings) -> Result<()> {
        let settings = settings.clone().normalized();
        if let Some(dir) = self.path.parent() {
            fs::create_dir_all(dir).map_err(map_io)?;
        }
        let tmp = self.path.with_extension("json.tmp");
        let json = serde_json::to_vec_pretty(&settings)
            .map_err(|e| crate::error::Error::ManifestInvalid(e.to_string()))?;
        {
            let mut f = File::create(&tmp).map_err(map_io)?;
            f.write_all(&json).map_err(map_io)?;
            f.sync_all().map_err(map_io)?;
        }
        fs::rename(&tmp, &self.path).map_err(map_io)
    }
}

/// Legge un campo; se manca resta il predefinito, se non è valido si annota e resta il predefinito.
fn take<T: for<'de> Deserialize<'de>>(
    field: &mut impl FnMut(&str) -> Option<Value>,
    name: &str,
    default: T,
    bad: &mut Vec<String>,
) -> T {
    match field(name) {
        None => default,
        Some(v) => serde_json::from_value(v).unwrap_or_else(|_| {
            bad.push(name.to_string());
            default
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> (tempfile::TempDir, SettingsStore) {
        let d = tempfile::tempdir().unwrap();
        let s = SettingsStore::new(d.path());
        (d, s)
    }

    #[test]
    fn la_lingua_iniziale_segue_il_locale() {
        assert_eq!(UiLang::from_locale("cs"), UiLang::Cs);
        assert_eq!(UiLang::from_locale("cs-CZ"), UiLang::Cs);
        assert_eq!(UiLang::from_locale("CS_cz"), UiLang::Cs);
        assert_eq!(UiLang::from_locale("it-IT"), UiLang::It);
        assert_eq!(UiLang::from_locale("en-US"), UiLang::It);
        assert_eq!(UiLang::from_locale(""), UiLang::It);
    }

    #[test]
    fn i_nomi_delle_cartelle_partono_dalla_lingua_dell_interfaccia() {
        let cs = Settings::defaults_for_locale("cs-CZ");
        assert_eq!((cs.ui_lang, cs.folder_lang), (UiLang::Cs, FolderLang::Cs));
        let it = Settings::defaults_for_locale("it");
        assert_eq!((it.ui_lang, it.folder_lang), (UiLang::It, FolderLang::It));
    }

    #[test]
    fn i_predefiniti_sono_quelli_dei_requisiti() {
        let s = Settings::defaults_for_locale("it");
        assert_eq!(s.theme, Theme::System);
        assert_eq!(s.mode, Mode::Move);
        assert_eq!(s.conflict, ConflictPolicy::Rename);
        assert!(s.mtime_fallback && !s.recursive);
        assert_eq!(s.image_exts, ["jpg", "jpeg", "png"]);
        assert_eq!(s.video_exts, ["mp4", "mov", "m4v"]);
        assert_eq!(s.last_folder, None);
    }

    #[test]
    fn salva_e_ricarica() {
        let (_d, st) = store();
        let mut s = Settings::defaults_for_locale("it");
        s.theme = Theme::Dark;
        s.ui_lang = UiLang::Cs;
        s.folder_lang = FolderLang::It; // indipendente dalla lingua dell'interfaccia
        s.layout = Layout::YearMonthNamed;
        s.mode = Mode::Copy;
        s.last_folder = Some(PathRepr::from_path(Path::new("/foto")));
        st.save(&s).unwrap();
        let (back, note) = st.load("en");
        assert_eq!(back, s);
        assert_eq!(note, LoadNote::Loaded);
    }

    #[test]
    fn file_mancante_da_i_predefiniti() {
        let (_d, st) = store();
        let (s, note) = st.load("cs");
        assert_eq!(note, LoadNote::Defaulted(DefaultReason::Missing));
        assert_eq!(s.ui_lang, UiLang::Cs);
    }

    #[test]
    fn file_corrotto_non_blocca() {
        let (d, st) = store();
        fs::write(d.path().join("settings.json"), b"{ non json").unwrap();
        let (s, note) = st.load("it");
        assert_eq!(note, LoadNote::Defaulted(DefaultReason::Corrupt));
        assert_eq!(s, Settings::defaults_for_locale("it"));
        fs::write(d.path().join("settings.json"), b"[1,2,3]").unwrap();
        assert_eq!(st.load("it").1, LoadNote::Defaulted(DefaultReason::Corrupt));
        fs::write(d.path().join("settings.json"), b"").unwrap();
        assert_eq!(st.load("it").1, LoadNote::Defaulted(DefaultReason::Corrupt));
    }

    #[test]
    fn versione_sconosciuta_da_i_predefiniti() {
        let (d, st) = store();
        fs::write(
            d.path().join("settings.json"),
            br#"{"schema_version":7,"theme":"Dark"}"#,
        )
        .unwrap();
        let (s, note) = st.load("it");
        assert_eq!(note, LoadNote::Defaulted(DefaultReason::UnknownVersion(7)));
        assert_eq!(s.theme, Theme::System);
    }

    #[test]
    fn senza_versione_e_considerato_corrotto() {
        let (d, st) = store();
        fs::write(d.path().join("settings.json"), br#"{"theme":"Dark"}"#).unwrap();
        assert_eq!(st.load("it").1, LoadNote::Defaulted(DefaultReason::Corrupt));
    }

    #[test]
    fn un_campo_non_valido_non_fa_perdere_gli_altri() {
        let (d, st) = store();
        fs::write(
            d.path().join("settings.json"),
            br#"{"schema_version":1,"theme":"Dark","layout":"Inesistente","mode":"Copy","recursive":"si"}"#,
        )
        .unwrap();
        let (s, note) = st.load("it");
        assert_eq!(s.theme, Theme::Dark);
        assert_eq!(s.mode, Mode::Copy);
        assert_eq!(s.layout, Layout::default());
        assert!(!s.recursive);
        assert_eq!(
            note,
            LoadNote::Repaired(vec!["layout".into(), "recursive".into()])
        );
    }

    #[test]
    fn campi_mancanti_ricevono_i_predefiniti() {
        let (d, st) = store();
        fs::write(
            d.path().join("settings.json"),
            br#"{"schema_version":1,"theme":"Light"}"#,
        )
        .unwrap();
        let (s, note) = st.load("cs");
        assert_eq!(s.theme, Theme::Light);
        assert_eq!(s.ui_lang, UiLang::Cs);
        assert_eq!(note, LoadNote::Loaded);
    }

    #[test]
    fn le_estensioni_si_ripuliscono() {
        let v = |l: &[&str]| l.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(
            clean_extensions(&v(&[" .JPG ", "jpg", "Png", "", "a/b", "x y", ".", "webp"])),
            ["jpg", "png", "webp"]
        );
        assert!(clean_extensions(&v(&["molto_lunga_estensione"])).is_empty());
    }

    #[test]
    fn se_le_estensioni_restano_entrambe_vuote_tornano_i_predefiniti() {
        let mut s = Settings::defaults_for_locale("it");
        s.image_exts = vec![];
        s.video_exts = vec!["".into(), "/".into()];
        let n = s.normalized();
        assert_eq!(n.image_exts, ["jpg", "jpeg", "png"]);
        assert_eq!(n.video_exts, ["mp4", "mov", "m4v"]);
    }

    #[test]
    fn una_sola_famiglia_vuota_e_consentita() {
        let mut s = Settings::defaults_for_locale("it");
        s.video_exts = vec![];
        let n = s.normalized();
        assert!(n.video_exts.is_empty());
        assert_eq!(n.image_exts.len(), 3);
    }

    #[test]
    fn le_estensioni_salvate_sono_pulite() {
        let (_d, st) = store();
        let mut s = Settings::defaults_for_locale("it");
        s.image_exts = vec![".JPG".into(), "heic".into()];
        st.save(&s).unwrap();
        assert_eq!(st.load("it").0.image_exts, ["jpg", "heic"]);
    }

    #[test]
    fn la_scrittura_e_atomica() {
        let (d, st) = store();
        st.save(&Settings::defaults_for_locale("it")).unwrap();
        let nomi: Vec<String> = fs::read_dir(d.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(nomi, ["settings.json"]);
    }

    #[test]
    fn le_opzioni_di_piano_derivano_dalle_impostazioni() {
        let mut s = Settings::defaults_for_locale("cs");
        s.mode = Mode::Copy;
        s.layout = Layout::YearYmd;
        s.recursive = true;
        s.mtime_fallback = false;
        let o = s.to_plan_options();
        assert_eq!(o.mode, Mode::Copy);
        assert_eq!(o.layout, Layout::YearYmd);
        assert!(o.recursive && !o.mtime_fallback);
        assert_eq!(o.folder_lang, FolderLang::Cs);
        assert_eq!(o.filters.year, None);
    }
}
