//! Tipi condivisi tra dominio, comandi Tauri e frontend.
//!
//! I tipi derivano `specta::Type`: i binding TypeScript si generano da qui.
//! `specta-typescript` vieta i tipi a 64 bit. I campi `u64`/`i64` (dimensioni,
//! timestamp) restano sotto 2^53, quindi sono marcati `#[specta(type = specta_typescript::Number)]`
//! e in TypeScript diventano `number`.

use serde::{Deserialize, Serialize};
use specta::Type;
use std::path::{Path, PathBuf};

/// Versione corrente dello schema del manifest di undo.
pub const MANIFEST_SCHEMA_VERSION: u32 = 1;

// ---------------------------------------------------------------- percorsi

/// Percorso trasportabile. `text` è sempre mostrabile (conversione con perdita);
/// `raw` è presente solo se il percorso non è UTF-8 valido e permette di
/// ricostruirlo senza perdite.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct PathRepr {
    pub text: String,
    pub raw: Option<Vec<u8>>,
}

impl PathRepr {
    pub fn from_path(path: &Path) -> Self {
        match path.to_str() {
            Some(s) => PathRepr {
                text: s.to_owned(),
                raw: None,
            },
            None => PathRepr {
                text: path.to_string_lossy().into_owned(),
                raw: Some(os_to_bytes(path)),
            },
        }
    }

    pub fn to_path_buf(&self) -> PathBuf {
        match &self.raw {
            Some(raw) => bytes_to_path(raw),
            None => PathBuf::from(&self.text),
        }
    }
}

impl From<&Path> for PathRepr {
    fn from(p: &Path) -> Self {
        PathRepr::from_path(p)
    }
}

#[cfg(unix)]
fn os_to_bytes(path: &Path) -> Vec<u8> {
    use std::os::unix::ffi::OsStrExt;
    path.as_os_str().as_bytes().to_vec()
}

#[cfg(unix)]
fn bytes_to_path(raw: &[u8]) -> PathBuf {
    use std::os::unix::ffi::OsStrExt;
    PathBuf::from(std::ffi::OsStr::from_bytes(raw))
}

/// Su Windows i percorsi sono sequenze di u16 (WTF-16): si salvano in little endian.
#[cfg(windows)]
fn os_to_bytes(path: &Path) -> Vec<u8> {
    use std::os::windows::ffi::OsStrExt;
    path.as_os_str()
        .encode_wide()
        .flat_map(|u| u.to_le_bytes())
        .collect()
}

#[cfg(windows)]
fn bytes_to_path(raw: &[u8]) -> PathBuf {
    use std::os::windows::ffi::OsStringExt;
    let wide: Vec<u16> = raw
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    PathBuf::from(std::ffi::OsString::from_wide(&wide))
}

// ------------------------------------------------------------------ file

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
pub enum MediaKind {
    Image,
    Video,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
pub enum DateSource {
    /// EXIF `DateTimeOriginal` di un'immagine.
    Exif,
    /// Data di creazione dei metadati di un video.
    VideoMeta,
    FileName,
    Modified,
}

/// Data di calendario, senza ora né fuso.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct CivilDate {
    pub year: i32,
    pub month: u8,
    pub day: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct DetectedDate {
    pub date: CivilDate,
    pub source: DateSource,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct FileEntry {
    pub id: u32,
    pub path: PathRepr,
    pub kind: MediaKind,
    #[specta(type = specta_typescript::Number)]
    pub size: u64,
    /// Data di modifica, secondi Unix.
    #[specta(type = specta_typescript::Number)]
    pub modified: i64,
}

// ----------------------------------------------------------------- opzioni

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type, Default)]
pub enum KindFilter {
    #[default]
    All,
    Images,
    Videos,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct Filters {
    /// `None` = tutti gli anni.
    pub year: Option<i32>,
    /// 1..=12, `None` = tutti i mesi.
    pub month: Option<u8>,
    pub kind: KindFilter,
    pub image_exts: Vec<String>,
    pub video_exts: Vec<String>,
}

impl Default for Filters {
    fn default() -> Self {
        Filters {
            year: None,
            month: None,
            kind: KindFilter::All,
            image_exts: ["jpg", "jpeg", "png"].map(String::from).to_vec(),
            video_exts: ["mp4", "mov", "m4v"].map(String::from).to_vec(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type, Default)]
pub enum Layout {
    /// `2024/03`
    #[default]
    YearMonth,
    /// `2024/03 - marzo`
    YearMonthNamed,
    /// `2024/2024-03`
    YearYm,
    /// `2024/2024-03-15`
    YearYmd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type, Default)]
pub enum Mode {
    #[default]
    Move,
    Copy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type, Default)]
pub enum ConflictPolicy {
    Skip,
    #[default]
    Rename,
}

/// Lingua dei nomi di cartella (separata dalla lingua dell'interfaccia).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type, Default)]
pub enum FolderLang {
    #[default]
    It,
    Cs,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct PlanOptions {
    pub filters: Filters,
    pub layout: Layout,
    pub mode: Mode,
    pub recursive: bool,
    pub conflict: ConflictPolicy,
    pub mtime_fallback: bool,
    pub folder_lang: FolderLang,
}

impl Default for PlanOptions {
    fn default() -> Self {
        PlanOptions {
            filters: Filters::default(),
            layout: Layout::default(),
            mode: Mode::default(),
            recursive: false,
            conflict: ConflictPolicy::default(),
            mtime_fallback: true,
            folder_lang: FolderLang::default(),
        }
    }
}

// ------------------------------------------------------------------ piano

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
pub enum PlanStatus {
    Ok,
    Conflict,
    Duplicate,
    NoDate,
    Ignored,
    AlreadyInPlace,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
pub enum PlanAction {
    Move,
    Copy,
    Skip,
    RenameThenMove,
    RenameThenCopy,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct PlanItem {
    pub id: u32,
    pub name: String,
    pub date: Option<DetectedDate>,
    /// Percorso di destinazione relativo alla radice di destinazione.
    pub dest_rel: Option<String>,
    pub status: PlanStatus,
    pub action: PlanAction,
    pub excluded: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct PlanCounts {
    pub total: u32,
    pub ok: u32,
    pub conflict: u32,
    pub duplicate: u32,
    pub no_date: u32,
    pub ignored: u32,
    pub already_in_place: u32,
    pub excluded: u32,
    /// Righe che l'esecuzione sposterà o copierà davvero: `Ok` e `Conflict` con azione
    /// diversa da `Skip`, non escluse.
    pub will_run: u32,
}

/// Il piano espone solo i conteggi: le righe restano in Rust e il frontend
/// le chiede a finestre (`query_plan`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct Plan {
    pub id: u32,
    pub source: PathRepr,
    pub dest: PathRepr,
    pub options: PlanOptions,
    pub counts: PlanCounts,
}

/// Colonna di ordinamento della tabella di anteprima.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type, Default)]
pub enum SortKey {
    #[default]
    Name,
    Date,
    /// Fonte della data (EXIF, nome, modifica).
    DateSource,
    Dest,
    Status,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type, Default)]
pub enum SortDir {
    #[default]
    Asc,
    Desc,
}

/// Richiesta di una finestra di righe: ordinamento, filtro per stato e ricerca di testo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type, Default)]
pub struct PlanQuery {
    pub sort: SortKey,
    pub dir: SortDir,
    pub status: Option<PlanStatus>,
    /// Sottostringa cercata nel nome e nella destinazione (senza distinzione di maiuscole).
    pub text: Option<String>,
}

/// Finestra di righe e numero totale delle righe che soddisfano la richiesta.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct PlanPage {
    pub items: Vec<PlanItem>,
    pub total: u32,
}

/// Una cartella di destinazione e quanti file ci finiranno.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct DestFolder {
    /// Percorso relativo alla radice di destinazione, con `/` (es. `2024/03`).
    pub path: String,
    pub count: u32,
}

/// A quali righe si applica un'esclusione.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub enum ExcludeTarget {
    Ids(Vec<u32>),
    /// Tutte le righe che soddisfano la richiesta (es. "tutti i duplicati").
    Matching(PlanQuery),
}

// -------------------------------------------------------------- esecuzione

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct ItemError {
    pub id: u32,
    pub name: String,
    /// Codice stabile (vedi `Error::code`), tradotto dal frontend.
    pub code: String,
    /// Dettaglio tecnico non tradotto, solo per il log e per "Copia elenco errori".
    pub detail: Option<String>,
}

/// Avanzamento dell'esecuzione, inviato al frontend a intervalli regolari.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct ExecProgress {
    pub done: u32,
    pub total: u32,
    pub moved: u32,
    pub copied: u32,
    pub skipped: u32,
    pub duplicates: u32,
    pub errors: u32,
    /// Nome del file in lavorazione.
    pub current: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct ExecutionReport {
    pub op_id: String,
    pub moved: u32,
    pub copied: u32,
    pub skipped: u32,
    pub duplicates: u32,
    pub errors: Vec<ItemError>,
    pub cancelled: bool,
}

/// Esito di un undo. `errors` elenca i file che non si sono potuti ripristinare.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct UndoReport {
    pub op_id: String,
    /// File spostati tornati al posto originale.
    pub restored: u32,
    /// Copie rimosse.
    pub removed_copies: u32,
    /// File già al posto originale (undo ripreso dopo un'interruzione).
    pub already_restored: u32,
    /// Cartelle create dall'operazione e rimosse perché vuote.
    pub removed_dirs: u32,
    pub errors: Vec<ItemError>,
    pub cancelled: bool,
}

// ---------------------------------------------------------------- manifest

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
pub enum ManifestOpKind {
    Moved,
    Copied,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct ManifestOp {
    pub src: PathRepr,
    pub dst: PathRepr,
    #[specta(type = specta_typescript::Number)]
    pub size: u64,
    /// Data di modifica del file al momento dell'operazione, secondi Unix.
    #[specta(type = specta_typescript::Number)]
    pub modified: i64,
    pub kind: ManifestOpKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct UndoManifest {
    pub schema_version: u32,
    pub op_id: String,
    /// Secondi Unix.
    #[specta(type = specta_typescript::Number)]
    pub created_at: i64,
    pub mode: Mode,
    pub dest_root: PathRepr,
    /// Cartelle create dall'operazione (le sole che l'undo può rimuovere).
    pub created_dirs: Vec<PathRepr>,
    pub ops: Vec<ManifestOp>,
    /// Vero dopo un undo riuscito: impedisce di ripeterlo.
    #[serde(default)]
    pub undone: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roundtrip<T>(v: &T) -> T
    where
        T: Serialize + for<'de> Deserialize<'de>,
    {
        serde_json::from_str(&serde_json::to_string(v).unwrap()).unwrap()
    }

    #[test]
    fn percorso_utf8_non_ha_raw() {
        let p = PathRepr::from_path(Path::new("/tmp/foto/IMG_1.jpg"));
        assert_eq!(p.raw, None);
        assert_eq!(p.to_path_buf(), PathBuf::from("/tmp/foto/IMG_1.jpg"));
        assert_eq!(roundtrip(&p), p);
    }

    #[cfg(unix)]
    #[test]
    fn percorso_non_utf8_viaggia_senza_perdite() {
        use std::os::unix::ffi::OsStrExt;
        let original = PathBuf::from(std::ffi::OsStr::from_bytes(b"/tmp/foto/\xff\xfe.jpg"));
        let p = PathRepr::from_path(&original);
        assert!(p.raw.is_some());
        assert!(p.text.contains('\u{fffd}'));
        let back = roundtrip(&p);
        assert_eq!(back.to_path_buf(), original);
    }

    #[test]
    fn opzioni_di_default_sono_quelle_dei_requisiti() {
        let o = PlanOptions::default();
        assert_eq!(o.mode, Mode::Move);
        assert_eq!(o.conflict, ConflictPolicy::Rename);
        assert!(!o.recursive);
        assert!(o.mtime_fallback);
        assert_eq!(o.filters.year, None);
        assert_eq!(o.filters.image_exts, ["jpg", "jpeg", "png"]);
        assert_eq!(o.filters.video_exts, ["mp4", "mov", "m4v"]);
        assert_eq!(roundtrip(&o), o);
    }

    #[test]
    fn manifest_serializza_con_versione_di_schema() {
        let m = UndoManifest {
            schema_version: MANIFEST_SCHEMA_VERSION,
            op_id: "op1".into(),
            created_at: 1_700_000_000,
            mode: Mode::Move,
            dest_root: PathRepr::from_path(Path::new("/tmp/foto")),
            created_dirs: vec![PathRepr::from_path(Path::new("/tmp/foto/2024"))],
            ops: vec![ManifestOp {
                src: PathRepr::from_path(Path::new("/tmp/foto/a.jpg")),
                dst: PathRepr::from_path(Path::new("/tmp/foto/2024/03/a.jpg")),
                size: 10,
                modified: 1_700_000_000,
                kind: ManifestOpKind::Moved,
            }],
            undone: false,
        };
        let json = serde_json::to_string(&m).unwrap();
        assert!(json.contains("\"schema_version\":1"));
        assert_eq!(roundtrip(&m), m);
    }

    #[test]
    fn manifest_senza_campo_undone_vale_false() {
        let json = r#"{"schema_version":1,"op_id":"x","created_at":0,"mode":"Move",
            "dest_root":{"text":"/a","raw":null},"created_dirs":[],"ops":[]}"#;
        let m: UndoManifest = serde_json::from_str(json).unwrap();
        assert!(!m.undone);
    }
}
