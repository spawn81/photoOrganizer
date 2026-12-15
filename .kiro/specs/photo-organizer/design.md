# Design: Photo Organizer

Riferimenti ai requisiti: `R1..R13`, `N1..N7` (vedi `requirements.md`).

## 1. Decisioni tecniche e versioni

Versioni lette da registro npm e crates.io il 2 dicembre 2026. Da pinnare esatte nel task 1 (nessun `^` né `~`). Le voci "da verificare" non ho potuto provarle senza scaffolding.

| Area | Scelta | Motivo / stato |
|---|---|---|
| Node | 24.16.0 (`.nvmrc`, `engines`) | Versione installata (prima era la 22.17.1). |
| Gestore pacchetti | pnpm 12.23.0 (`packageManager`) | Già installato, nessun lockfile preesistente. |
| Rust | 1.100.1 (`rust-toolchain.toml` alla radice), `rust-version = "1.83"` | 1.83 è l'MSRV di `nom-exif` 3.x. |
| Tauri | `tauri` 2.13.0, `tauri-build` 2.8.0, `@tauri-apps/cli` 2.13.0, `@tauri-apps/api` 2.13.0 | Ultime stabili. |
| Plugin Tauri | `tauri-plugin-dialog` 2.9.0, `tauri-plugin-opener` 2.7.3 (solo lato Rust) | Vedi 5. **`store` e `fs` non servono**: le impostazioni stanno in Rust. |
| Nuxt | 4.4.8 | Versione fissata. Con Node 22.17.1 era l'ultima compatibile (la 4.5+ richiede ≥22.19); con Node 24.16.0 si può valutare la 4.5+. |
| Vite | quella dichiarata da Nuxt 4.4.8 (7.3.x), **non** la 8 | Nuxt 4.4.8 dipende da `vite ^7.3.3`. Non aggiungo Vite come dipendenza diretta. |
| Vue | 3.5.46 | |
| TypeScript | 5.9.3 | **Verificato (task 1.3):** con TS 7.0.2 `vue-tsc` 3.3.14 fallisce con `ERR_PACKAGE_PATH_NOT_EXPORTED` su `typescript/lib/tsc`. Si resta sulla 5.9.3; la 7 si riprova quando `vue-tsc` la supporta. |
| Test/lint | Vitest 5.1.2, ESLint 10.16.0 (`@nuxt/eslint` 1.17.0, **verificato** con ESLint 10.16.0 nel task 1.3), Prettier 3.10.1, `@vue/test-utils` 2.6.0, `happy-dom` 21.0.4 | Node richiesto da Vitest e ESLint è soddisfatto. |
| i18n | Nessun modulo: `app/i18n/{it,cs}.json` + composable `useT()` (~40 righe) con `Intl.PluralRules`, `Intl.DateTimeFormat`, `Intl.NumberFormat` | Due lingue non giustificano il peso e il rischio di compatibilità di un modulo. Il ceco ha 4 categorie di plurale (`one`, `few`, `many`, `other`): `Intl.PluralRules('cs')` le fornisce, e `useT()` accetta le chiavi `chiave.one/few/many/other`. Aggiungere una lingua significa un nuovo file JSON. Se servissero più lingue o formati complessi, si passa a `vue-i18n`. |
| Tabella virtuale | `@tanstack/vue-virtual` 3.13.57 | Headless, nessun look predefinito. |
| Stile | Tailwind 4.3.5 con `@tailwindcss/vite` 4.3.5 (**verificato** con il Vite 7.3.8 di Nuxt 4.4.8), token definiti in `@theme` | Genera solo le classi usate. Nessuna libreria di componenti, nessun preset di colori di default: la palette di Tailwind viene azzerata (`--color-*: initial`) e sostituita dai token di 8.2. Controlli nativi (`select`, `input`, `dialog`) stilizzati da zero. |
| EXIF + video | **`nom-exif` 3.8.0** | Vedi 1.1. |
| Binding TS | **`tauri-specta` 2.0.0-rc.29** (**verificato** con `tauri` 2.13.0: compila e genera `bindings.ts`) con `specta =2.0.0-rc.28`, `specta-typescript` 0.0.15 | Vedi 1.2. |
| Hash | `blake3` 1.8.9 | |
| Altri crate | `thiserror` 2.0.21, `tracing` 0.1.44, `tracing-appender` 0.2.5, `tempfile` 3.27.0, `regex` 1.13.2, `walkdir` 2.5.1 | `chrono`, `serde`, `filetime`, `uuid` da fissare nel task 1. |
| Actions | `actions/checkout` v7.0.1, `actions/setup-node` v7.2.0, `pnpm/action-setup` v6.1.1, `Swatinem/rust-cache` v2.9.3, `tauri-apps/tauri-action` v1.0.0 | Ultimi tag. Vengono pinnati al tag esatto. |

### 1.1 Crate per data: `nom-exif`

`kamadak-exif` 0.6.2 legge solo immagini e non ha parsing dei video. `nom-exif` 3.8.0 dichiara nel README supporto per JPEG e PNG (immagini) e MP4, MOV e 3GP (metadati di traccia), con una sola API. Un solo crate copre tutti i formati della v1, quindi lo scelgo. Il suo MSRV è 1.83.

Rischi, da coprire con test su fixture nel task 3:
- Per i video la data di creazione QuickTime/MP4 è in **UTC**. Per questo i video usano l'ora locale del sistema (conversione con `chrono::Local`), mentre per le immagini si usa l'ora scritta nell'EXIF senza conversione. Questo precisa R2.7, che parla solo di immagini.
- Se un formato non restituisce una data in modo affidabile, il file passa alla fonte successiva (R2.6). Nessuna dichiarazione di supporto video viene mostrata in UI finché i test sulle fixture non passano.

### 1.2 Binding: `tauri-specta`

L'ultima versione "stabile" su crates.io (1.0.2) dipende da Tauri **v1**. Per Tauri v2 esiste solo la linea 2.0.0-rc, ultima `rc.29`, che dipende da `tauri ^2`. Alternativa stabile: `ts-rs` 12.0.1, che genera solo i tipi e non i comandi.

Scelta: `tauri-specta` rc.29 con versioni esatte, perché genera tipi, comandi, eventi e `Channel<T>` da una sola fonte. Il file generato `app/bindings.ts` viene committato e controllato in CI (build che rigenera e `git diff --exit-code`). Ripiego se rc.29 dà problemi: `ts-rs` per i tipi e un unico file `app/api.ts` con wrapper tipati dei comandi.

### 1.3 Leggerezza

Tauri usa il webview del sistema (WebView2 su Windows, WKWebView su macOS), quindi non include un browser: è già la parte più leggera dello stack. Le scelte seguenti riducono il resto. I budget sono **obiettivi da misurare** nel task 12 e riportare nel README, non risultati già ottenuti.

| Voce | Obiettivo | Come |
|---|---|---|
| JS caricato all'avvio | < 150 kB gzip | Nessuna libreria UI, nessun Pinia, nessun vue-router, nessun modulo i18n; solo Vue, Nuxt runtime, `@tanstack/vue-virtual` e `@tauri-apps/api`. `devtools` e payload extraction disattivati nella build. Ispezione con `nuxi analyze`. |
| CSS | < 30 kB | Tailwind genera solo le classi usate. |
| Font | 0 kB | Font di sistema. |
| Icone | pochi SVG inline (~10) | Nessun set di icone. |
| Eseguibile Rust | più piccolo possibile | Profilo release: `lto = "fat"`, `codegen-units = 1`, `strip = true`, `opt-level = 3` (BLAKE3 e scansione beneficiano della velocità; `"s"` solo se il risparmio misurato vale la perdita). `default-features = false` su `chrono`, `regex`, `tracing-subscriber`, `walkdir`. Nessun `tokio` esplicito oltre a quello di Tauri. |
| Dipendenze Tauri | solo ciò che serve | Solo `dialog` e `opener`; nessun `fs`, `shell`, `store`, `updater` nella v1. Feature Cargo di `tauri` ridotte allo stretto necessario. |
| Installer | misurato in CI | Il workflow di release stampa la dimensione di ogni artefatto nel riepilogo del job. `embedBootstrapper` aggiunge circa 1,8 MB su Windows (valore della documentazione Tauri). |
| Memoria | indipendente dal numero di file | Righe in Rust con struct compatta (percorso come `Box<str>`, `id` `u32`, enum a 1 byte), finestre da 200 righe verso il frontend, hash a blocchi da 1 MiB, mai file interi in memoria. |
| CPU/disco | | Pool `rayon` limitato a `max(2, cpu/2)` thread per lasciare reattivo il sistema; hash solo quando le dimensioni coincidono; lettura dei soli primi KB per EXIF. |

## 2. Struttura del repository

```
photoOrganizer/
  package.json            # unica fonte della versione, engines, packageManager
  pnpm-lock.yaml
  .nvmrc                  # 24.16.0
  rust-toolchain.toml     # 1.100.1 (alla radice, così lo trovano anche CI e comandi dalla radice)
  nuxt.config.ts
  app/                    # Nuxt 4: solo presentazione e stato
    app.vue               # unica schermata, nessuna pagina: `pages/` assente, quindi senza vue-router
    components/           # vedi 8
    composables/          # useSession, usePlanTable, useSettings, useTheme, useDropTarget, useT
    i18n/{it,cs}.json     # stringhe italiane e ceche; it.json è il riferimento e il ripiego
    assets/css/main.css   # @import "tailwindcss"; @theme { token }; temi chiaro/scuro
    bindings.ts           # GENERATO da tauri-specta
  src-tauri/
    Cargo.toml            # [workspace] + package dell'app
    tauri.conf.json
    build.rs              # tauri_build con permessi per i comandi dell'app
    capabilities/default.json
    src/{main.rs, lib.rs, commands.rs, state.rs, events.rs, logging.rs}
    crates/photo_core/    # dominio puro, nessuna dipendenza da Tauri
      src/{lib.rs, error.rs, model.rs, date/{mod,exif,filename,mtime}.rs,
           scan.rs, plan.rs, layout.rs, conflict.rs, exec.rs, fsops.rs,
           manifest.rs, undo.rs, settings.rs, paths.rs}
      tests/{e2e_flow.rs, fixtures/}
  scripts/sync-version.mjs
  .github/workflows/{ci.yml, release.yml}
  README.md
```

`photo_core` non importa `tauri`. Avanzamento e cancellazione passano da un trait `ProgressSink` e da un `CancelToken` (`Arc<AtomicBool>`), che l'app Tauri implementa con `Channel`.

## 3. Modello dati (`photo_core::model`, derive `Serialize`, `specta::Type`)

```rust
pub struct PathRepr { pub text: String, pub raw: Option<Vec<u8>> } // raw solo se non UTF-8 (R11.1)
pub enum MediaKind { Image, Video }
pub enum DateSource { Exif, VideoMeta, FileName, Modified }
pub struct FileEntry { id: u32, path: PathRepr, kind: MediaKind, size: u64, modified: i64 }
pub struct DetectedDate { date: NaiveDate, source: DateSource }       // data civile, senza ora

pub enum PlanStatus { Ok, Conflict, Duplicate, NoDate, Ignored, AlreadyInPlace }
pub enum PlanAction { Move, Copy, Skip, RenameThenMove, RenameThenCopy }
pub struct PlanItem { id: u32, name: String, date: Option<DetectedDate>,
                      dest_rel: Option<String>, status: PlanStatus,
                      action: PlanAction, excluded: bool }
pub struct Plan { id: PlanId, source: PathRepr, dest: PathRepr, options: PlanOptions,
                  counts: PlanCounts }                                   // le righe restano in Rust

pub struct PlanOptions { filters: Filters, layout: Layout, mode: Mode,
                         recursive: bool, conflict: ConflictPolicy, mtime_fallback: bool,
                         folder_lang: FolderLang /* It|Cs */ }
pub enum Layout { YearMonth, YearMonthNamed, YearYm, YearYmd }
pub enum ConflictPolicy { Skip, Rename }

pub struct ExecutionReport { op_id, moved, copied, skipped, duplicates, errors: Vec<ItemError>, cancelled: bool }
pub struct UndoManifest { schema_version: u32 /* =1 */, op_id, created_at, mode,
                          dest_root: PathRepr, created_dirs: Vec<PathRepr>, ops: Vec<ManifestOp> }
pub struct ManifestOp { src: PathRepr, dst: PathRepr, size: u64, modified: i64, kind: Moved|Copied }
```

**Scelta chiave per i 100.000 file:** l'elenco completo delle righe resta in Rust (`PlanStore` in `state.rs`). La UI chiede finestre di righe già ordinate e filtrate. Il frontend non indirizza mai un file per percorso, ma solo per `id`. Per questo le mutazioni (esclusioni, esecuzione) non portano percorsi dal frontend (N2.3).

## 4. Comandi, eventi, canali

Tutti i comandi restituiscono `Result<T, AppError>`. `AppError` ha `code` stabile e `params` (nome file, conteggi); **non** contiene testo. Il frontend traduce `error.<code>` con `useT()`. Così Rust non conosce le lingue e il cambio di lingua vale anche per gli errori già mostrati.

| Comando | Argomenti | Risultato |
|---|---|---|
| `pick_folder` | `purpose: Source\|Dest` | `Option<FolderInfo>` (dialog nativo da Rust) |
| `validate_folder` | `path` (da drop) | `FolderInfo` o errore (R11.5, R1.3) |
| `scan_folder` | `source, options, on_event: Channel<ScanEvent>` | `ScanSummary` (conteggi); righe in `PlanStore` |
| `build_plan` | `source, dest?, options, on_event: Channel<PlanEvent>` | `Plan` |
| `query_plan` | `plan_id, sort, status_filter, offset, limit` | `Vec<PlanItem>` + totale |
| `set_excluded` | `plan_id, ids\|status_filter, excluded` | `PlanCounts` |
| `execute_plan` | `plan_id, on_event: Channel<ExecEvent>` | `ExecutionReport` |
| `cancel_operation` | `op_kind` | `()` |
| `undo_last` | `on_event: Channel<ExecEvent>` | `UndoReport` |
| `last_manifest` | | `Option<ManifestSummary>` |
| `open_folder` | `target: Dest\|Source` | `()` (apre la cartella del piano, non un percorso libero) |
| `load_settings`, `save_settings` | | `Settings` |

`scan_folder` e `build_plan` possono essere fusi in un solo passaggio interno: la scansione produce le `FileEntry`, il piano ne ricava le righe. Il frontend li espone come due fasi ("Scansione", "Anteprima") ma `build_plan` riusa la scansione se le opzioni di scansione non sono cambiate.

Eventi (payload tipizzati): `ScanEvent::{Progress{found}, Done}`, `PlanEvent::{Progress{done,total}, Counts(PlanCounts), Done}`, `ExecEvent::{Progress{done,total,moved,copied,skipped,duplicates,errors,current}, ItemError, Done}`. Gli eventi sono limitati a 20/s (R8.3) con un throttle lato Rust.

## 5. Sicurezza Tauri (N2)

- **Nessun `fs`, `shell`, `store`** e nessun permesso `dialog` o `opener` esposto al frontend: dialog e apertura cartella sono usati dal lato Rust (`tauri-plugin-dialog` e `tauri-plugin-opener` come crate).
- `capabilities/default.json`: finestra `main`, permessi `core:default` più i soli permessi dei comandi dell'app, generati con `tauri_build::AppManifest::commands(...)`. Il drag & drop usa l'evento di finestra, coperto da `core:default` (**da verificare** nel task 6; se serve, si aggiunge il singolo permesso `core:event:allow-listen`).
- CSP (in `tauri.conf.json` come oggetto): `default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; font-src 'self'; connect-src ipc: http://ipc.localhost; object-src 'none'; base-uri 'self'; form-action 'none'; frame-ancestors 'none'`. Lo script inline `window.__NUXT__` generato da Nuxt è coperto dall'hash che Tauri aggiunge in fase di build. `devCsp` aggiunge `unsafe-inline` per gli script e il dev server locale. `unsafe-inline` solo per gli stili iniettati da Vue/Nuxt: **da verificare** se si può togliere (task 6).
- Il frontend può passare solo percorsi di **cartelle** (da `pick_folder` o dal drop). `validate_folder` canonicalizza, rifiuta radici di unità e cartelle di sistema (`C:\Windows`, `C:\Program Files*`, `/System`, `/Library`, `/usr`, `/bin`). Le righe del piano sono indirizzate per `id`.
- Nessun `dangerousRemoteDomainIpcAccess`, nessuna risorsa remota, nessun `asset:` protocol.
- Le anteprime immagini **non** sono nella v1 (evitano di aprire il protocollo asset).

## 6. Logica di dominio (`photo_core`)

### 6.1 Data (R2)

`detect_date(entry, opts) -> Option<DetectedDate>`:
1. `exif::read(path, kind)` con `nom-exif`: `DateTimeOriginal` (poi `CreateDate`) per le immagini; data di creazione della traccia per i video, convertita in ora locale. Lettura limitata ai primi byte necessari, errori mappati a `None`.
2. `filename::parse(name)`: regex precompilate con `LazyLock`, in ordine di specificità: `(?<y>(19|20)\d{2})[-_.]?(?<m>\d{2})[-_.]?(?<d>\d{2})` con ancoraggio ai confini di cifra (`(?<!\d)` e `(?!\d)`) per non pescare numeri di 10+ cifre. Validazione con `NaiveDate::from_ymd_opt`; anno in `1990..=anno corrente+1` (R2.4).
3. `mtime::from(entry)` se abilitato.

Test su tabella: `IMG_20240315_101500.jpg`, `PXL_20231231_235959.mp4`, `WhatsApp Image 2024-03-15 at 10.00.jpg`, `Screenshot_20240315-101500.png`, `20241301_x.jpg` (mese 13, scartato), `IMG_1234567890123.jpg` (nessuna data), `2024-02-30.jpg` (scartato).

### 6.2 Scansione e filtri (R3, R5, R11)

`walkdir` con `follow_links(false)`; si scartano symlink e, su Windows, reparse point (junction) controllando `FILE_ATTRIBUTE_REPARSE_POINT`. Cartelle di destinazione annidate nella sorgente sono saltate per intero, salvo il caso "già a posto" (R5.4/5.5): un file è `AlreadyInPlace` se il suo percorso coincide con la destinazione calcolata. Estensioni confrontate in minuscolo. Scansione e lettura delle date in parallelo con `rayon` (**da aggiungere**, versione da fissare nel task 1) e controllo del `CancelToken` ogni file.

### 6.3 Strutture (R4)

`layout::dest_rel(date, Layout, FolderLang) -> String` con `FolderLang::{It, Cs}`. I nomi dei mesi vivono in `photo_core` (tabella per lingua), perché il nome di cartella è un dato del dominio e non una stringa di UI. `YearMonthNamed` → `2024/03 - marzo` (it) o `2024/03 - březen` (cs). I nomi ceci usano il nominativo (leden, únor, březen, duben, květen, červen, červenec, srpen, září, říjen, listopad, prosinec), da far rivedere a un madrelingua. Sanificazione per file system: i caratteri non ASCII (`ř`, `š`, `č`) sono validi su NTFS e APFS; la normalizzazione Unicode è NFC, per evitare che macOS e Windows creino due cartelle diverse con lo stesso nome visibile. Sanificazione per Windows: caratteri `<>:"/\|?*`, nomi riservati e punto/spazio finale. Test su ogni layout, su tutti i 12 mesi e per entrambe le lingue.

### 6.4 Conflitti e duplicati (R7)

Per ogni riga con destinazione già occupata (su disco o da un'altra riga del piano):
1. Se le dimensioni sono diverse: `Conflict`; con `Rename` si assegna il primo suffisso libero ` (1)`, ` (2)`, ...; con `Skip` l'azione è `Skip`.
2. Se le dimensioni coincidono: hash BLAKE3 dei due file (lettura a blocchi da 1 MiB); se uguali, `Duplicate` e `Skip`.

Gli hash sono calcolati nella fase di piano, in parallelo e con cancellazione. Al momento dell'esecuzione la destinazione viene ricontrollata (R7.5): se è comparsa dopo l'anteprima, la riga diventa errore "destinazione modificata" o riceve un nuovo suffisso secondo la politica.

### 6.5 Esecuzione (R8, R11)

Per ogni riga non esclusa e non `Skip`, in un thread dedicato:

- **Stesso volume, sposta:** `fs::hard_link(src, dst)` seguito da `remove_file(src)`. Il link fallisce in modo atomico se `dst` esiste, quindi non c'è mai sovrascrittura. `std::fs::rename` non è usato perché su Windows e Unix sostituisce un file esistente.
- **Copia, volume diverso, o filesystem senza hard link (FAT/exFAT/rete):** copia su file temporaneo `.<nome>.photoorganizer-tmp` nella cartella di destinazione aperto con `create_new`, `sync_all`, verifica di dimensione e hash BLAKE3 rispetto all'origine, ripristino di `mtime` con `filetime`, rinomina finale **senza sostituzione** (hard link + rimozione del temporaneo), e, per "sposta", rimozione dell'origine solo dopo la verifica (R11.4).
- Percorsi lunghi: su Windows i percorsi assoluti vengono convertiti con il prefisso `\\?\` (`paths::extended`) prima di ogni operazione (R11.2).
- Ogni errore I/O diventa `ItemError{id, kind, message}` e il ciclo prosegue (R11.1, R11.6).
- Cancellazione: controllo del token tra un file e il successivo. Un file mai interrotto a metà; un temporaneo residuo viene rimosso (R8.4).
- Alla fine, in ogni caso (anche con errori o annullamento), si scrive il manifest (R9.1) con scrittura atomica (file temporaneo + rinomina) nella cartella dati dell'app, `manifests/<op_id>.json`. Si mantengono gli ultimi 10 (R9.7).

### 6.6 Undo (R9)

`undo(manifest)` per ogni operazione in ordine inverso: verifica che `dst` esista con stessa dimensione e `mtime` registrati; se `Moved`, riporta `dst` in `src` con la stessa tecnica no-overwrite (se `src` è occupato, errore, nessuna sovrascrittura); se `Copied`, rimuove `dst`. Alla fine rimuove solo le cartelle elencate in `created_dirs` e rimaste vuote (R9.6). Schema sconosciuto: `AppError::ManifestVersion` (R9.8). Dopo un undo riuscito il manifest è marcato `undone` e `undo_last` non lo ripete.

### 6.7 Impostazioni (R12, R13)

Campi: `theme`, `ui_lang`, `folder_lang`, `layout`, `conflict`, `mode`, `mtime_fallback`, `extensions`, `last_folder`. 

`settings.json` nella cartella dati dell'app, con `schema_version`, scrittura atomica. Lettura tollerante: file mancante, corrotto o di versione sconosciuta restituiscono i default e un avviso nel log.

### 6.8 Errori e log (N3.4)

`photo_core::Error` con `thiserror` e varianti (`NotADirectory`, `ForbiddenFolder`, `PermissionDenied`, `InUse`, `DestinationChanged`, `VerifyFailed`, `ManifestVersion`, `Io`, ...). `src-tauri` li mappa in `AppError{code, params}`. Log `tracing` con `tracing-appender` rotazione giornaliera, ultimi 7 file, in `<app_data>/logs`. Non si registrano nomi di file in livello `info`, solo conteggi; i percorsi compaiono a `debug`.

## 7. Sequenza

```mermaid
sequenceDiagram
    actor U as Utente
    participant V as Vue (app/)
    participant T as Tauri (src-tauri)
    participant C as photo_core
    U->>V: Scegli cartella / drop
    V->>T: pick_folder / validate_folder
    T->>C: validate (non sistema, è cartella)
    U->>V: Anteprima
    V->>T: build_plan(source, dest, options, Channel)
    T->>C: scan + detect_date + plan (thread)
    C-->>T: progress (throttle 20/s)
    T-->>V: PlanEvent::Progress / Counts
    V->>T: query_plan(offset, limit, sort, filtro)
    T-->>V: righe visibili
    U->>V: Esclude righe
    V->>T: set_excluded(ids)
    U->>V: Organizza
    V->>T: execute_plan(plan_id, Channel)
    T->>C: execute (thread, CancelToken)
    C-->>V: ExecEvent::Progress
    U-->>V: Annulla (opzionale)
    V->>T: cancel_operation
    C->>C: scrive manifest (sempre)
    T-->>V: ExecutionReport
    U->>V: Annulla operazione
    V->>T: undo_last(Channel)
    T->>C: undo(manifest)
    T-->>V: UndoReport
```

## 8. Interfaccia

### 8.1 Principi

Strumento da lavoro sobrio, ispirato a Finder e Linear: densità alta, nessun testo di benvenuto, nessuna icona decorativa, nessun gradiente né vetro, ombre solo per i dialog. Un solo colore d'accento, usato per il pulsante primario, il focus e la riga attiva. Le icone ci sono solo dove chiariscono un'azione (cartella, chiudi, ordina), in stile lineare a 1,5 px, SVG inline.

### 8.2 Token (`@theme` in `main.css`)

Caldo neutro, un accento blu-verde scuro (`teal`). I token sotto diventano variabili CSS `--color-*`, `--spacing`, `--radius-*`, `--font-*` dentro `@theme`, e Tailwind ne ricava le utility (`bg-surface`, `text-text-2`, `p-3`, `rounded-1`). I colori puntano a variabili semantiche che cambiano con `data-theme`, così le classi non contengono mai varianti `dark:`. I valori sono indicativi e vanno controllati con un calcolo di contrasto nel task 7. Le classi lunghe si raggruppano in pochi componenti Vue o in `@apply` solo per i controlli ripetuti (pulsante, campo, cella).

```
Spaziatura: --s-1:4px --s-2:8px --s-3:12px --s-4:16px --s-5:20px --s-6:24px --s-8:32px
Raggi:      --r-1:3px  --r-2:6px
Ombre:      --shadow-dialog: 0 8px 24px rgb(0 0 0 / .18)    (nessun'altra ombra)
Durate:     --d-fast:100ms  --d-base:150ms   --ease: cubic-bezier(.2,0,0,1)
Tipografia: --font-ui: system-ui, -apple-system, "Segoe UI", sans-serif
            --font-mono: ui-monospace, "SF Mono", "Cascadia Mono", monospace
            corpo 13px/20px, tabella 12.5px/16px, titoli sezione 11px maiuscoletto +0.04em
            numeri: font-variant-numeric: tabular-nums su conteggi, date, tabella
Colori chiari:  --bg:#f6f5f2 --surface:#ffffff --line:#e2dfd8 --text:#1d1c1a --text-2:#5c5a55
                --accent:#0f6e6e --accent-text:#ffffff --focus:#0f6e6e
                --ok:#2d6a3e --warn:#8a5a00 --err:#a42b2b
Colori scuri:   --bg:#1b1a18 --surface:#232220 --line:#35332f --text:#ecebe7 --text-2:#a3a09a
                --accent:#4fb3b3 --accent-text:#0d1a1a --focus:#4fb3b3
                --ok:#6cc08a --warn:#d9a441 --err:#e07a7a
```

I temi sono due blocchi separati (`:root[data-theme=light]` e `[data-theme=dark]`), progettati a parte, non invertiti. "Sistema" imposta l'attributo in base a `prefers-color-scheme`. `@media (prefers-reduced-motion: reduce)` azzera le transizioni.

### 8.3 Stati della tabella

Testo e forma, mai solo colore:

| Stato | Forma | Testo |
|---|---|---|
| Ok | ● pieno | Ok |
| Conflitto | ◆ | Conflitto |
| Duplicato | ▣ | Duplicato |
| Senza data | ○ vuoto | Senza data |
| Ignorato | – | Ignorato |
| Già a posto | ✓ | Già a posto |

Le forme sono SVG con `aria-hidden`; il testo porta il significato.

### 8.4 Layout e wireframe

Finestra minima 960×600. Colonna sinistra 280 px, destra flessibile, barra inferiore 48 px.

**Stato vuoto**
```
+----------------------+--------------------------------------------+
| CARTELLA             |                                            |
| (nessuna)  [Scegli…] |       +------------------------------+     |
| FILTRI               |       |  Trascina qui una cartella   |     |
|  Anno [Tutti ▾]      |       |  Le foto vengono ordinate    |     |
|  Mese [Tutti ▾]      |       |  per data di scatto.         |     |
|  Tipo [Tutto ▾]      |       |        [Scegli cartella…]    |     |
| STRUTTURA            |       +------------------------------+     |
| ...                  |                                            |
+----------------------+--------------------------------------------+
| Nessun file                                         [Anteprima]   |   (disabilitato)
+-------------------------------------------------------------------+
```

**Scansione in corso**
```
|  (colonna sinistra disabilitata)  | Scansione… 12.480 file trovati   [Ferma] |
|                                   | righe già pronte appaiono in tabella     |
| 12.480 file · lettura date 34%                            [Ferma]            |
```

**Anteprima pronta**
```
| CARTELLA ~/Foto  [Cambia]  | Stato [Tutti ▾] 🔍 cerca   Albero ▸      |
| ...configurazione...       |-----------------------------------------|
|                            | ☑ File          Data     Fonte  Dest.  Stato |
|                            | ☑ IMG_2024…jpg  15/03/24 EXIF   2024/03 ● Ok |
|                            | ☑ foto.png      02/11/22 Nome   2022/11 ◆ Conflitto|
|                            | ☐ x.mov         —        —      —       ○ Senza data|
| 3.204 file · 3.100 ok · 71 conflitti · 20 duplicati · 13 senza data   [Organizza]|
```
(L'emoji 🔍 qui è solo schematica: nell'app è un campo di testo con etichetta "Cerca".)

**Conflitti**: come "Anteprima pronta", con il filtro stato impostato su "Conflitto" e, nella barra inferiore, un avviso testuale "71 conflitti: verranno rinominati con (1)". La politica è nel pannello sinistro.

**Esecuzione**
```
| (sinistra disabilitata)  | tabella in sola lettura                      |
| Spostamento 1.204 / 3.100   ████████░░░░░  38%   Saltati 3 · Errori 0     [Annulla] |
```

**Completato**
```
| Riepilogo (in alto nella zona destra)                                      |
| Spostati 3.090   Saltati 3   Duplicati 20   Errori 7 [Copia elenco errori] |
| Tabella degli errori: File · Motivo                                        |
| [Apri cartella]                                       [Annulla operazione] |
```

**Errore** (es. cartella non valida o scansione fallita): banner non modale sopra la tabella con messaggio italiano e azione "Riprova"; la configurazione resta intatta.

Selettore lingua: un controllo segmentato "IT | CS" in alto nel pannello sinistro, sempre visibile, accanto al pulsante Impostazioni; nel dialog Impostazioni compare anche "Lingua dei nomi delle cartelle" con una riga di spiegazione ("Usata per i nomi come `03 - březen`").

Microinterazioni: tutte ≤150 ms, solo per hover/focus, apertura dialog e avanzamento barra. Nessuna animazione decorativa.

### 8.5 Tabella (R6, N1.3)

Virtualizzata con `@tanstack/vue-virtual`, altezza riga fissa 28 px, 20 righe di overscan. I dati arrivano a pagine da `query_plan` (200 righe) con cache per indice. Colonne ridimensionabili con maniglia da tastiera (frecce) e mouse; ordinamento cliccando l'intestazione (`aria-sort`); filtro stato; selezione multipla con Maiusc e Ctrl/Cmd; barra spaziatrice attiva/disattiva l'esclusione della riga. Ruolo ARIA `grid` con `aria-rowcount` totale e `aria-rowindex` per riga.

### 8.6 Componenti Vue

| Componente | Props | Eventi |
|---|---|---|
| `AppShell` | | |
| `SessionBar` (barra inferiore) | `counts, phase, canRun` | `run, cancel` |
| `ConfigPanel` | `modelValue: PlanOptions, disabled` | `update:modelValue` |
| `FolderField` | `label, folder, error` | `pick, drop` |
| `FilterGroup` | `modelValue: Filters, extensions` | `update:modelValue` |
| `LayoutPicker` | `modelValue: Layout, sample: string` | `update:modelValue` |
| `DropZone` | `active` | `drop, pick` |
| `PreviewTable` | `planId, total, sort, statusFilter, selection` | `update:sort, update:statusFilter, toggle, resize` |
| `StatusCell` | `status` | |
| `DestTree` | `planId` | |
| `ProgressBar` | `done, total, label` | |
| `SummaryPanel` | `report` | `open-folder, undo, copy-errors` |
| `ConfirmDialog` | `title, body, confirmLabel` | `confirm, cancel` |
| `ErrorBanner` | `message, action` | `action` |
| `SettingsDialog` | `modelValue: Settings` | `update:modelValue` |
| `LanguageSelect` | `modelValue: 'it'\|'cs', label` | `update:modelValue` |

Stile: utility Tailwind sui componenti, con i token di 8.2. Le classi ripetute vivono in pochi componenti base (`BaseButton`, `BaseField`, `BaseSelect`) e non in `@apply` sparsi.

Stato in composable: `useSession` (fase: `empty|scanning|ready|running|done|error`, conteggi, plan id), `usePlanTable`, `useSettings`, `useTheme`. Nessun Pinia: lo stato è piccolo e condiviso con `useState` di Nuxt. Nessuna logica di business in Vue.

### 8.7 Accessibilità e i18n (N5, N3)

Tab order lineare sinistra → tabella → barra; focus ring 2 px `--focus` con offset 2 px; Esc chiude i dialog e riporta il focus al chiamante; annunci `aria-live="polite"` per avanzamento (aggiornati a 1/s, non a 20/s) e completamento. Tutte le stringhe in `app/i18n/{it,cs}.json`, mai in linea nei componenti; plurali con `Intl.PluralRules`. L'attributo `<html lang>` segue la lingua scelta. Chiave mancante in `cs.json`: ripiego su `it.json` e avviso nel log; un test Vitest confronta le chiavi dei due file e fallisce se differiscono.

## 9. Test (N4)

- **Rust (`photo_core`)**: tabella date da nome file; fixture JPEG/PNG/MP4/MOV minime con data nota (generate nello script di preparazione, committate piccole); layout; conflitti (esistente, duplicato, due righe sulla stessa destinazione); esecuzione con `tempfile`; cancellazione; fallback copia+verifica (simulato forzando l'assenza di hard link); undo con file modificato e con origine occupata; manifest di schema sconosciuto.
- **E2E Rust** (`tests/e2e_flow.rs`): cartella temporanea → `build_plan` → `execute` → verifica albero → `undo` → verifica stato iniziale identico (confronto di elenco e hash).
- **Vitest**: `useSession`, `usePlanTable` (paginazione e cache), `useSettings`, `useTheme`, formattazione numeri e date, con `invoke` simulato.
- **Smoke manuale** su Windows e macOS: tabella di controllo nel README di test (task 13).

## 10. CI/CD (N7)

**Versione unica:** `package.json` → `version`. `scripts/sync-version.mjs` scrive la stessa versione in `[workspace.package]` di `src-tauri/Cargo.toml` (con `version.workspace = true` nei crate) e verifica `tauri.conf.json`. Il campo `version` di `tauri.conf.json` punta a `../package.json` (**verificato** nel task 1.3: il bundle macOS riporta la versione di `package.json`). Resta da sincronizzare solo `Cargo.toml`. Il job `ci` esegue `node scripts/sync-version.mjs --check`.

**`ci.yml`** (push e PR; matrice `windows-latest`, `macos-latest`):
`checkout` → `pnpm/action-setup` → `setup-node` (da `.nvmrc`, cache pnpm) → toolchain Rust da `rust-toolchain.toml` → `Swatinem/rust-cache` (workspace `src-tauri`) → `pnpm install --frozen-lockfile` → `prettier --check`, `eslint` → `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` → `vitest --run`, `cargo test --workspace` → controllo dei binding generati (`git diff --exit-code app/bindings.ts`) → controllo versione.

**`release.yml`** (tag `v*`): matrice `windows-latest` (NSIS) e due job `macos-latest`, uno con `--target aarch64-apple-darwin` e uno con `--target x86_64-apple-darwin` (cross-compilazione dal runner Apple Silicon): due `.dmg` separati invece di uno universale. `tauri-apps/tauri-action` con `releaseDraft: true`, `tagName: ${{ github.ref_name }}`, artefatti allegati alla bozza. La verifica che il tag coincida con la versione di `package.json` blocca la release se diversi. Node e Rust sono letti da `.nvmrc` e `rust-toolchain.toml`, gli stessi file della CI.

**Windows:** bundle `nsis` con `languages: ["Italian", "Czech"]` e selettore lingua dell'installer (nomi **da verificare** nella documentazione NSIS di Tauri nel task 12); `webviewInstallMode: downloadBootstrapper` (default, installer più piccolo, richiede rete). In alternativa `embedBootstrapper` (+1,8 MB): si propone `embedBootstrapper`, perché permette di installare con la rete fallita sul download del runtime, e si lascia il default come ripiego. Icone con `tauri icon` da un'origine 1024×1024 PNG; `productName` e `identifier` (`it.photoorganizer.app`, da confermare) coerenti in `tauri.conf.json`. MSI non incluso nella v1 (richiede WiX v3 e aggiunge un secondo installer senza valore per l'utente).

**Firma (opzionale):** step condizionati a `secrets.WINDOWS_CERTIFICATE`, `WINDOWS_CERTIFICATE_PASSWORD` (Windows) e `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY`, `APPLE_ID`, `APPLE_PASSWORD`, `APPLE_TEAM_ID` (macOS). Senza secrets la build produce artefatti non firmati. Il README spiega SmartScreen ("Ulteriori informazioni" → "Esegui comunque") e Gatekeeper (clic destro → Apri).

**README:** come fare una release (`pnpm version:bump x.y.z`, commit, tag `vx.y.z`, push del tag), dove trovare la bozza e scaricare gli artefatti, come impostare i secrets.

## 11. Rischi e ripieghi

| Rischio | Ripiego |
|---|---|
| `tauri-specta` è RC | Versioni esatte; ripiego `ts-rs` + wrapper tipato (1.2). |
| `nom-exif` non legge una fixture PNG o video | La fonte passa al nome file o alla data di modifica; si dichiara nel README il formato non coperto. |
| TypeScript 7 non compatibile con `vue-tsc` | Resta la 5.9.3. |
| `@nuxt/eslint` non compatibile con Nuxt 4.4.8 / ESLint 10 | ESLint 9 con config piatta. |
| Dipendenze transitive di Nuxt 4.4.8 (`ast-kit`, `@babel/parser` 8) dichiarano Node ≥22.18 | Con Node 24.16.0 il requisito (≥22.18) è soddisfatto. In precedenza, con Node 22.17.1, non si osservavano errori (`generate`, `dev`, `typecheck`, `eslint` ok). |
| Hard link non supportato dal filesystem | Percorso copia+verifica+rimozione (6.5). |
| 100k righe | Righe in Rust, finestre da `query_plan`, nessun array completo in JS. |
| `frontendDist` di Nuxt 4 | **Verificato:** `pnpm generate` produce `.output/public` (e `dist` come link simbolico); si usa `../.output/public`. |

## 12. Differenze rispetto a `requirements.md`

0. **Tailwind 4 e nessun modulo i18n** (richiesta dell'utente per Tailwind; il modulo i18n è sostituito da un composable per risparmiare peso). N3 e N6 restano soddisfatti: stringhe centralizzate, token personalizzati.
1. **Plugin `store` rimosso** da N2.1: le impostazioni sono un file JSON gestito da `photo_core::settings`. Un permesso in meno da esporre.
2. **Video in ora locale** (R2.7, precisazione): UTC convertito in locale per i video; per le immagini si usa l'ora scritta.
3. **NSIS solo**: MSI rinviato (N7.2 diceva "NSIS e/o MSI").

Se non sei d'accordo con una di queste tre, dimmelo prima di approvare.
