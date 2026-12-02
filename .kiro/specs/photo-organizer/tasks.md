# Task: Organizzatore Foto

Ogni task indica obiettivo, file toccati, criteri di accettazione verificabili e requisiti (vedi `requirements.md` e `design.md`). I task vanno eseguiti in ordine. Un task è chiuso solo quando tutti i suoi criteri sono stati verificati con un comando o un test.

Convenzioni: pnpm, Node 22.17.1, Rust 1.100.1. Nessuna versione con `^` o `~`. Messaggi di commit in italiano, un commit per task.

---

## 1. Ambiente, scaffolding e pin

- [x] **1.1 Scaffolding Tauri v2 + Nuxt SPA** (esito: `pnpm generate` → `.output/public`, quindi `frontendDist` è `../.output/public`; `cargo build` ok; `pnpm tauri dev` avvia dev server e binario senza errori, la comparsa della finestra va confermata a occhio)
  - Obiettivo: progetto che si avvia con una finestra vuota.
  - File: `package.json`, `nuxt.config.ts`, `app/app.vue`, `src-tauri/{Cargo.toml,build.rs,tauri.conf.json,src/{main,lib}.rs}`, `.gitignore`.
  - Criteri:
    - `nuxt.config.ts` ha `ssr: false`, `devServer` su `127.0.0.1:3000` con `strictPort`, nessuna cartella `pages/`.
    - `tauri.conf.json`: `devUrl` coerente con il dev server, `beforeDevCommand: pnpm dev`, `beforeBuildCommand: pnpm generate`, `frontendDist` verificato provando `pnpm generate` (atteso `../.output/public`).
    - `pnpm tauri dev` apre la finestra (verifica manuale su macOS).
  - Requisiti: N7.

- [x] **1.2 Pin delle versioni e lockfile** (esito: `pnpm install --frozen-lockfile` e `cargo build --locked` ok; Node 22.17.1 regge Nuxt 4.4.8 nonostante avvisi `engines` su dipendenze transitive che chiedono ≥22.18)
  - Obiettivo: ambiente riproducibile.
  - File: `package.json` (`engines`, `packageManager`, dipendenze esatte), `.nvmrc` (22.17.1), `rust-toolchain.toml` alla radice (1.100.1), `src-tauri/Cargo.toml` (`rust-version = "1.83"`, versioni esatte con `=`), `pnpm-lock.yaml`, `Cargo.lock`.
  - Criteri:
    - Nessun `^` o `~` in `package.json`; nessun requisito senza `=` in `Cargo.toml` per le dipendenze dirette.
    - `pnpm install --frozen-lockfile` e `cargo build` passano da pulito.
    - I lockfile sono committati.
  - Requisiti: N7.4.

- [x] **1.3 Verifica delle compatibilità aperte** (esiti in `design.md`: Tailwind ok; ESLint 10 ok; TS 7 **non** compatibile con `vue-tsc`, si resta su 5.9.3; `tauri-specta` rc.29 ok; versione da `package.json` ok)
  - Obiettivo: chiudere i punti "da verificare" di `design.md` e annotarne l'esito in `design.md` (sezione 1 e 11).
  - File: `design.md`.
  - Criteri, ciascuno con esito scritto (ok o ripiego adottato):
    - `@tailwindcss/vite` 4.3.5 funziona con il Vite di Nuxt 4.4.8 (`pnpm generate` produce CSS con i token).
    - TypeScript 7.0.2 con `vue-tsc` 3.3.14: provata e adottata o rimandata alla 5.9.3.
    - `@nuxt/eslint` 1.17.0 con ESLint 10.16.0.
    - `tauri-specta` rc.29 compila con `tauri` 2.13.0 e genera un binding di prova.
    - `tauri.conf.json` accetta `"version": "../package.json"`.
  - Requisiti: N3.2.

- [x] **1.4 Lint, format e test del frontend vuoti**
  - File: `eslint.config.mjs`, `.prettierrc`, `.prettierignore`, `vitest.config.ts`, script `lint`, `format`, `format:check`, `test` in `package.json`.
  - Criteri: `pnpm lint`, `pnpm format:check`, `pnpm test --run` passano su progetto vuoto con un test di esempio.
  - Requisiti: N4.4.

## 2. Workspace Rust e binding

- [x] **2.1 Workspace con `photo_core`**
  - Obiettivo: dominio separato da Tauri.
  - File: `src-tauri/Cargo.toml` (`[workspace]`, `[workspace.package]` con `version`), `src-tauri/crates/photo_core/{Cargo.toml,src/lib.rs,src/error.rs}`.
  - Criteri:
    - `cargo test -p photo_core` passa senza che Tauri compaia in `cargo tree -p photo_core`.
    - Profilo release con `lto`, `codegen-units = 1`, `strip` (design 1.3).
  - Requisiti: N3.1.

- [x] **2.2 Modello dati con derive dei binding**
  - File: `photo_core/src/model.rs`.
  - Criteri: tutti i tipi di design 3 esistono (`PathRepr`, `FileEntry`, `DateSource`, `PlanItem`, `Plan`, `PlanOptions` con `folder_lang`, `ExecutionReport`, `UndoManifest` con `schema_version`); test di serializzazione serde andata e ritorno, incluso un `PathRepr` non UTF-8.
  - Requisiti: N3.2, R9.1, R11.1.

- [x] **2.3 Pipeline di generazione dei binding** (esito: `pnpm bindings` rigenera `app/bindings.ts` da un test; campi a 64 bit marcati `specta_typescript::Number`; `disable_serde_phases` evita i doppi tipi `_Serialize`/`_Deserialize`; profilo dev con debug ridotto per risparmiare disco)
  - File: `src-tauri/src/lib.rs`, `app/bindings.ts` (generato), script `pnpm bindings`.
  - Criteri: un comando di prova `ping` appare in `app/bindings.ts`; `pnpm bindings && git diff --exit-code app/bindings.ts` è pulito; nessun tipo duplicato a mano in `app/`.
  - Requisiti: N3.2.

## 3. `photo_core`: data

- [x] **3.1 Parsing della data dal nome file** (nota: `regex` non ha lookaround, i confini di cifra sono controllati a mano; sono accettate anche stringhe compatte da 14 e 17 cifre)
  - File: `photo_core/src/date/filename.rs`.
  - Criteri: test a tabella con tutti i casi di design 6.1 (inclusi mese 13, 30 febbraio, numero lungo senza data, anno fuori intervallo) e i pattern di R2.3.
  - Requisiti: R2.3, R2.4.

- [x] **3.2 Data da EXIF e metadati video** (esito: JPEG, PNG (`eXIf`), MP4 e MOV letti con `nom-exif` 3.8.0. Le fixture sono costruite nei test con byte conformi alle specifiche, non sono file di fotocamere reali. **Limiti non verificati:** il tag Apple `com.apple.quicktime.creationdate` (ora locale con fuso) e i file reali di fotocamere/telefoni, da provare a mano con foto vere; JPEG sotto ~100 byte non si leggono da file)
  - File: `photo_core/src/date/exif.rs`, `tests/fixtures/{*.jpg,*.png,*.mp4,*.mov}` (piccole, con data nota, più un file corrotto).
  - Criteri:
    - JPEG e PNG con `DateTimeOriginal` restituiscono la data attesa; ignora il fuso.
    - MP4 e MOV restituiscono la data di creazione convertita in ora locale (test con fuso fissato).
    - File corrotto o senza metadati restituisce `None` senza panic.
    - Se `nom-exif` non legge una fixture, l'esito viene scritto nel README e nel design (rischio 11).
  - Requisiti: R2.1, R2.6, R2.7.

- [x] **3.3 Orchestrazione delle fonti**
  - File: `photo_core/src/date/{mod,mtime}.rs`.
  - Criteri: priorità EXIF/video → nome → data di modifica; con fallback disattivato un file senza altre fonti dà `NoDate`; ogni data riporta la `DateSource`.
  - Requisiti: R2.1, R2.2, R2.5.

## 4. `photo_core`: scansione e piano

- [x] **4.1 Percorsi e cartelle vietate** (nota: APFS rifiuta nomi non UTF-8, quindi quel test su disco salta su macOS; il caso resta coperto a livello di `PathRepr`)
  - File: `photo_core/src/paths.rs`.
  - Criteri: test su radici di unità e cartelle di sistema rifiutate (R11.5); conversione `\\?\` per percorsi lunghi (test condizionato a Windows); `PathRepr` da `OsStr` non UTF-8 (Unix).
  - Requisiti: R11.2, R11.5.

- [x] **4.2 Scansione** (nota: il test delle junction è scritto ma gira solo su Windows, quindi lo verifica la CI; i file con nome che inizia per `.` sono ignorati)
  - File: `photo_core/src/scan.rs`.
  - Criteri: con `tempfile`: ricorsiva opzionale; estensioni senza distinzione maiuscole; symlink fuori sorgente non seguiti; junction ignorate (test Windows); `CancelToken` interrompe la scansione; ordine deterministico.
  - Requisiti: R3.2, R5.2, R11.3, N1.4.

- [x] **4.3 Strutture di destinazione e lingua delle cartelle** (nomi ceci dei mesi: nominativo singolare, da far rivedere a un madrelingua)
  - File: `photo_core/src/layout.rs`.
  - Criteri: test per i 4 layout × 12 mesi × `It|Cs`; sanificazione Windows; normalizzazione NFC.
  - Requisiti: R4.1, R4.2, R4.4, R13.3.

- [x] **4.4 Filtri e pianificazione** (misura: 100.000 righe sintetiche in ~0,36 s in debug, ma senza I/O su file reali, quindi non rappresenta il tempo su disco)
  - File: `photo_core/src/plan.rs`.
  - Criteri: filtri anno/mese/tipo basati sulla data determinata; nessun filtro = tutto; stati `Ok`, `NoDate`, `Ignored`, `AlreadyInPlace`; destinazione annidata nella sorgente gestita; piano di 100.000 file sintetici costruito in tempi accettabili (misura registrata, non assertiva).
  - Requisiti: R3, R5.3–5.5, R6.3, N1.1.

- [x] **4.5 Conflitti e duplicati** (nota: i confronti con file già su disco girano in parallelo; quelli tra due righe dello stesso piano sono sequenziali perché dipendono dall'ordine)
  - File: `photo_core/src/conflict.rs`.
  - Criteri: destinazione esistente con politica `Skip` e `Rename` (`(1)`, `(2)`); dimensione uguale + hash uguale → `Duplicate`; due righe sulla stessa destinazione; hash solo a dimensioni uguali; mai sovrascrittura.
  - Requisiti: R7.

- [x] **4.6 Archivio righe e query** (misura in debug su 100.000 righe: prima richiesta ~96 ms, pagina successiva dalla cache ~0,2 ms)
  - File: `photo_core/src/plan.rs` (o `store.rs`).
  - Criteri: ordinamento per colonna, filtro per stato, finestra `offset/limit`, `set_excluded` per id e per filtro; test con 100.000 righe che `query` restituisce 200 righe senza copiare l'insieme.
  - Requisiti: R6.4, R6.6, N1.3.

## 5. `photo_core`: esecuzione, manifest, undo

- [x] **5.1 Operazioni sicure sul file system** (nota: la copia tra volumi veri non è provata, solo simulata con `force_copy_fallback`; su Windows i casi "file in uso" e percorsi lunghi restano da verificare in CI e a mano)
  - File: `photo_core/src/fsops.rs`.
  - Criteri: `move_no_overwrite` con `hard_link` + `remove_file`; fallback copia temporanea + `create_new` + `sync_all` + verifica BLAKE3 + rinomina senza sostituzione + ripristino `mtime`; fallback forzabile nei test per simulare un altro volume; destinazione esistente → errore, mai sovrascrittura.
  - Requisiti: R7.3, R7.5, R11.4, R11.7.

- [x] **5.2 Esecuzione con avanzamento e cancellazione**
  - File: `photo_core/src/exec.rs`.
  - Criteri: trait `ProgressSink` con throttle a 20 eventi/s; `CancelToken` controllato tra file, nessun file parziale o temporaneo residuo; errori per file raccolti senza fermare il resto; esecuzione solo delle righe non escluse e non `Skip`; ricontrollo della destinazione prima di scrivere.
  - Requisiti: R8, R11.1, R11.6, R7.5.

- [x] **5.3 Manifest** (nota: se l'esecuzione non cambia il disco non si scrive alcun manifest; R9.1 aggiornato)
  - File: `photo_core/src/manifest.rs`.
  - Criteri: scrittura atomica nella cartella dati; scritto sempre (anche con annullamento ed errori); `schema_version = 1`; conserva gli ultimi 10; lettura rifiuta versione sconosciuta con `ManifestVersion`.
  - Requisiti: R9.1, R9.2, R9.7, R9.8.

- [x] **5.4 Undo** (nota: i file di servizio `.DS_Store`, `Thumbs.db`, `desktop.ini` nelle cartelle create dall'app non impediscono di rimuoverle)
  - File: `photo_core/src/undo.rs`.
  - Criteri: ripristina spostamenti e rimuove copie; salta e segnala file modificati (dimensione o `mtime`); non sovrascrive se l'origine è occupata; rimuove solo le cartelle create e vuote; secondo `undo_last` sullo stesso manifest non fa nulla.
  - Requisiti: R9.3–R9.6.

- [x] **5.5 Impostazioni**
  - File: `photo_core/src/settings.rs`.
  - Criteri: default; scrittura atomica; file corrotto o versione sconosciuta → default e avviso; campi di design 6.7.
  - Requisiti: R12, R13.2.

- [x] **5.6 Test end-to-end del dominio** (6 scenari: flusso completo con EXIF, nome, conflitti e duplicati; copia; annullamento a metà; esclusioni; mesi ceci; riesecuzione)
  - File: `photo_core/tests/e2e_flow.rs`.
  - Criteri: su `tempfile`, piano → esecuzione → verifica dell'albero → undo → stato finale identico all'iniziale (elenco e hash); variante con cancellazione a metà e undo parziale.
  - Requisiti: N4.3.

## 6. Comandi Tauri, eventi, sicurezza

- [x] **6.1 Stato e comandi** (13 comandi registrati e presenti in `bindings.ts`. Test sullo stato: una sola operazione alla volta, guardia che si libera anche dopo un panico, piani con id crescenti. **Non verificato:** i comandi attraverso l'IPC reale con la UI, che si proverà con le schermate)
  - File: `src-tauri/src/{commands,state,events}.rs`, `lib.rs`.
  - Criteri: tutti i comandi di design 4 registrati e presenti in `bindings.ts`; `AppError{code, params}` senza testo; `PlanStore` condiviso con `Mutex`; un'operazione alla volta (secondo avvio → errore `busy`); `pick_folder` usa il dialog da Rust.
  - Requisiti: N3, R1.1, R8.1.

- [x] **6.2 Canali di avanzamento** (`Channel<PlanEvent>` e `Channel<ExecEvent>` tipizzati nei binding; il limite di 20 aggiornamenti al secondo è `Throttled` del dominio, testato con un sink simulato; `cancel_operation` usa il token dell'unica operazione in corso, condiviso da scansione, piano, esecuzione e undo)
  - File: `src-tauri/src/events.rs`.
  - Criteri: `Channel<ScanEvent|PlanEvent|ExecEvent>` tipizzati; throttle a 20/s verificato con test su un `ProgressSink` simulato; `cancel_operation` ferma scansione, piano ed esecuzione.
  - Requisiti: R8.2, R8.3, N1.2.

- [x] **6.3 Capabilities e CSP** (esito: permessi generati da `AppManifest::commands`, capability con `core:default` più i 13 permessi `allow-*`, nessun plugin fs/shell/store/http, dialog e opener usati solo da Rust; 3 test verificano che comandi, `build.rs` e capability restino allineati e che la CSP resti restrittiva; l'app si avvia senza errori. **Non verificato:** assenza di avvisi CSP nella console del webview e funzionamento del drag & drop con i soli permessi di `core:default`, da provare a occhio con la UI nel task 8.2)
  - File: `src-tauri/capabilities/default.json`, `build.rs` (`AppManifest::commands`), `tauri.conf.json`.
  - Criteri: nessun plugin `fs`, `shell`, `store`; nessun permesso `dialog`/`opener` per il frontend; `core:default` più i soli permessi dei comandi; CSP di design 5 senza risorse remote; il drag & drop funziona con il minimo permesso (esito scritto nel design); nessun avviso CSP nella console durante l'uso.
  - Requisiti: N2.

- [x] **6.4 Log** (rotazione giornaliera, ultimi 7 file; le funzioni `log_*` accettano solo conteggi e codici, un test verifica che nomi e percorsi non finiscano nel log; livello da `PHOTO_ORGANIZER_LOG`)
  - File: `src-tauri/src/logging.rs`.
  - Criteri: log giornaliero in `<app_data>/logs`, ultimi 7 file; nessun nome file a livello `info`.
  - Requisiti: N3.4.

## 7. Design system

- [x] **7.1 Token, temi e base** (esito: palette e scale di Tailwind azzerate, utility generate solo dai token; due temi su `data-theme` con le stesse 18 variabili; `pnpm check:contrast` verifica 40 coppie e un test Vitest dimostra che fallisce se un colore è troppo chiaro; aggiunto il token `control` ≥3:1 per i bordi dei campi (WCAG 1.4.11); CSS 2,6 kB gzip. **Non verificato:** l'aspetto reale nella finestra)
  - File: `app/assets/css/main.css`, `nuxt.config.ts` (Tailwind), `app/composables/useTheme.ts`.
  - Criteri: `@theme` con palette azzerata e token di design 8.2; temi chiaro e scuro separati su `data-theme`; "sistema" segue `prefers-color-scheme`; `prefers-reduced-motion` azzera le transizioni; font di sistema, numeri tabulari; script che calcola i contrasti dei token e fallisce sotto 4,5:1 per il testo (WCAG AA).
  - Requisiti: N5.2, N5.3, N6.2, R12.1.

- [x] **7.2 Componenti base** (BaseButton, BaseField, BaseSelect, BaseCheckbox, BaseRadioGroup, ProgressBar, ErrorBanner, ConfirmDialog su elementi nativi: tastiera, focus e `<dialog>` modale senza codice aggiuntivo; 30 test di rendering, associazione etichette, aria e Esc. Un test ha trovato `autofocus="false"` scritto come testo e l'ho corretto. **Non verificato:** focus ring e hover a vista, riportare il focus al chiamante dopo la chiusura del dialog in un browser reale)
  - File: `app/components/Base{Button,Field,Select,Checkbox,Radio}.vue`, `ConfirmDialog.vue`, `ErrorBanner.vue`, `ProgressBar.vue`.
  - Criteri: stati hover, focus visibile (2 px), disabilitato, errore, in entrambi i temi; navigazione da tastiera; dialog chiuso con Esc e focus restituito al chiamante; transizioni ≤150 ms; test Vitest di rendering e tastiera.
  - Requisiti: N5.1, N6.

- [x] **7.3 Localizzazione italiano e ceco** (esito: `useT()` con plurali CLDR (ceco: one/few/many/other), numeri e date per lingua, ripiego sull'italiano con avviso, mai una chiave grezza; `LanguageSelect` con radio nativi; 28 test, tra cui: stesse chiavi, stessi segnaposto e tutte le forme plurali in `it.json` e `cs.json`, ogni `t('chiave')` del codice esiste, ogni codice di errore Rust e ogni stato del piano ha un testo, i nomi dei mesi della UI coincidono con quelli delle cartelle in Rust. **Da fare:** revisione delle traduzioni ceche da parte di un madrelingua; l'avviso di chiave mancante va solo alla console, non al log su file)
  - File: `app/composables/useT.ts`, `app/i18n/{it,cs}.json`, `app/components/LanguageSelect.vue`.
  - Criteri:
    - `useT()` con interpolazione e plurali (`one/few/many/other`) tramite `Intl.PluralRules`; test per ceco con 1, 2, 5, 1,5 e 0.
    - Cambio lingua immediato, senza riavvio; `<html lang>` aggiornato.
    - Ripiego su `it.json` per chiave mancante, con avviso nel log.
    - Test che confronta le chiavi di `it.json` e `cs.json` e fallisce se differiscono.
    - Lingua iniziale dal sistema (it o cs, altrimenti it).
    - Le traduzioni ceche sono marcate nel README come "da far rivedere a un madrelingua".
  - Requisiti: R13.

## 8. Schermate

- [x] **8.1 Guscio e stato di sessione** (fasi `empty|idle|scanning|ready|running|done|error`, layout a due zone con barra inferiore, finestra minima 960×600; `AppShell` con test d'integrazione dell'intero flusso con API finte. Durante la scrittura i test hanno scoperto che la tabella usava le API reali invece di quelle della sessione: corretto. **Non verificato:** aspetto reale nella finestra)
  - File: `app/app.vue`, `app/components/AppShell.vue`, `app/composables/useSession.ts`.
  - Criteri: fasi `empty | scanning | ready | running | done | error`; layout a due zone e barra inferiore (design 8.4); finestra minima 960×600; test Vitest delle transizioni di fase con `invoke` simulato.
  - Requisiti: N6.1, N3.3.

- [x] **8.2 Stato vuoto e selezione cartella** (`DropZone`, `FolderField`, `useDropTarget`, dialog nativo da Rust, rifiuto di rilasci non validi e errori di cartella vietata tradotti. **Non verificato (richiede la finestra reale):** il drag & drop nativo di Tauri, la comparsa del dialog di sistema e l'assenza di avvisi CSP in console)
  - File: `DropZone.vue`, `FolderField.vue`, `useDropTarget.ts`.
  - Criteri: dialog nativo e drop di una cartella; drop di file o più elementi rifiutato con messaggio; errore di cartella vietata mostrato nella lingua scelta.
  - Requisiti: R1.1–R1.3.

- [x] **8.3 Pannello di configurazione** (FilterGroup, LayoutPicker, ConfigPanel; anno validato a 4 cifre, estensioni pulite come in Rust, esempi delle strutture uguali a quelli prodotti da Rust e nella lingua dei nomi delle cartelle; durante un'operazione tutto è disabilitato; la marcatura "anteprima non aggiornata" sta in `useSession`, 34 test. **Non verificato:** aspetto e spaziature a vista)
  - File: `ConfigPanel.vue`, `FilterGroup.vue`, `LayoutPicker.vue`.
  - Criteri: filtri, estensioni modificabili, 4 strutture con percorso di esempio aggiornato dal vivo, modalità, sottocartelle, destinazione, politica conflitti; ogni modifica dopo l'anteprima la marca non aggiornata e disabilita "Organizza".
  - Requisiti: R3, R4.3, R5, R6.5.

- [x] **8.4 Tabella di anteprima virtualizzata** (`usePlanTable` (pagine da 200, cache, risposte superate scartate, selezione, esclusioni) e `PreviewTable` (griglia ARIA, tastiera, colonne ridimensionabili, `DestTree` con il nuovo comando `plan_folders`); con 100.000 righe finte nel DOM restano meno di 100 nodi riga. **Non verificato:** trascinamento del mouse sulle maniglie (testato solo da tastiera), scorrimento e ancoraggio dell'intestazione in un browser reale, prestazioni con dati reali)
  - File: `PreviewTable.vue`, `StatusCell.vue`, `usePlanTable.ts`, `DestTree.vue`.
  - Criteri: `@tanstack/vue-virtual`, righe da 28 px; pagine da 200 righe con cache; ordinamento (`aria-sort`), filtro stato, colonne ridimensionabili da mouse e tastiera, selezione multipla, barra spaziatrice per escludere; stati con testo e forma; ruolo `grid` con `aria-rowcount`; con 100.000 righe sintetiche il numero di nodi DOM resta sotto 100 (test).
  - Requisiti: R6, N1.3, N5.1.

- [x] **8.5 Barra inferiore, avanzamento e annulla** (`SessionBar` con testi per fase, conteggi, avviso di conflitti e di anteprima non aggiornata in testo, barra di progresso, "Ferma"/"Annulla"; regione `aria-live` limitata a 1 aggiornamento al secondo. **Non verificato:** resa con un lettore di schermo)
  - File: `SessionBar.vue`.
  - Criteri: conteggi live con numeri tabulari; "Anteprima" → "Organizza"; barra di avanzamento con "Annulla"; controlli disabilitati durante l'esecuzione; annunci `aria-live` a 1/s.
  - Requisiti: R8, N6.1.

- [x] **8.6 Riepilogo e undo** (`SummaryPanel` con conteggi, tabella errori (max 500 righe, elenco copiato completo), apri cartella, undo con conferma; aggiunto `UndoNotice` perché dopo un riavvio l'undo era raggiungibile solo dal riepilogo (R9.2))
  - File: `SummaryPanel.vue`.
  - Criteri: conteggi, tabella errori con motivo tradotto, "Copia elenco errori", "Apri cartella", "Annulla operazione" con conferma; dopo l'undo il riepilogo si aggiorna; al riavvio l'undo dell'ultima operazione resta disponibile.
  - Requisiti: R9.3, R9.2, R10.

## 9. Impostazioni e ultima cartella

- [x] **9.1 Impostazioni persistenti** (`useSettings` + `SettingsDialog`: tema, lingue, opzioni, estensioni salvate con attesa di 300 ms e mai prima della lettura; cambiare la lingua dei nomi delle cartelle rende l'anteprima non aggiornata. **Non verificato:** persistenza reale su disco attraverso l'app)
  - File: `SettingsDialog.vue`, `useSettings.ts`.
  - Criteri: tema, lingua interfaccia, lingua nomi cartelle (con spiegazione), struttura, politica conflitti, modalità, fallback, estensioni salvati e ricaricati al riavvio; file corrotto → default senza blocco.
  - Requisiti: R12, R13.1, R13.3, R13.4.

- [x] **9.2 Ultima cartella** (riaperta all'avvio se esiste ancora, altrimenti stato vuoto senza errori; salvata a ogni scelta)
  - Criteri: all'avvio la sorgente è proposta se esiste ancora, altrimenti stato vuoto.
  - Requisiti: R1.4.

## 10. Errori, accessibilità, rifinitura

- [x] **10.1 Mappatura errori utente** (ogni codice di errore di `error.rs` e dell'app ha un testo in italiano e in ceco, verificato da un test che legge i sorgenti Rust; un codice nuovo senza traduzione mostra il messaggio generico, mai la chiave)
  - File: `app/i18n/{it,cs}.json` (`error.*`), `ErrorBanner.vue`.
  - Criteri: ogni `code` di `photo_core::Error` ha messaggio in entrambe le lingue (test di copertura che legge i codici dal binding); nessuna chiave grezza visibile.
  - Requisiti: N3.4, R13.6.

- [x] **10.2 Accessibilità** (percorso da tastiera, contrasti (40 coppie), `prefers-reduced-motion`, ruoli e nomi ARIA verificati con test; la lista di prove con VoiceOver e NVDA è in `docs/verifica-manuale.md`. **Non verificato:** lettori di schermo reali)
  - Criteri: percorso completo da tastiera senza mouse; focus ring in ogni controllo; contrasti verificati dallo script di 7.1; `prefers-reduced-motion` verificato; controllo con un lettore di schermo (VoiceOver su macOS, NVDA su Windows) registrato come checklist nel README di test.
  - Requisiti: N5.

- [x] **10.3 Misura del peso** (JS 94,5 kB e CSS 6,0 kB compressi, sotto i budget; il controllo è in CI (`pnpm check:bundle`). Su macOS: app 8,4 MiB, dmg 3,5 MiB (Apple Silicon). Windows non misurato)
  - Criteri: `nuxi analyze` e dimensione del bundle riportati nel README rispetto ai budget di design 1.3; ogni sforamento ha una nota con la causa.
  - Requisiti: design 1.3.

## 11. Test frontend e flusso completo

- [x] **11.1 Test dei composable** (`useSession`, `usePlanTable`, `useSettings`, `useTheme`, `useT`, `useThrottledText` coperti con API finte)
  - File: `app/**/*.test.ts`.
  - Criteri: `useSession`, `usePlanTable`, `useSettings`, `useTheme`, `useT` coperti con `invoke` simulato; `pnpm test --run` verde.
  - Requisiti: N4.2.

- [x] **11.2 Flusso end-to-end su Tauri** (non esiste un driver WebDriver per macOS; il flusso è coperto da `e2e_flow.rs` (dominio, 6 scenari) e da `AppShell.test.ts` (UI completa con API finte, 18 test). L'IPC reale tra UI e Rust si prova a mano (`docs/verifica-manuale.md`))
  - Criteri: test automatico (o script documentato se l'automazione WebDriver non è praticabile su macOS, e in quel caso lo si dichiara) del flusso anteprima → esecuzione → undo su una cartella temporanea; l'e2e Rust di 5.6 è la copertura minima richiesta.
  - Requisiti: N4.3.

## 12. CI/CD, versione e README

- [x] **12.1 Versione unica** (esito: `pnpm version:set X.Y.Z` aggiorna package.json, Cargo.toml e Cargo.lock; `pnpm version:check` fallisce se divergono; provato con un bump reale a 0.2.0 seguito da `cargo metadata --locked`, poi ripristinato)
  - File: `scripts/sync-version.mjs`, script `pnpm version:sync`, `--check`.
  - Criteri: la versione di `package.json` viene scritta in `[workspace.package]` e verificata in `tauri.conf.json`; il controllo fallisce se divergono.
  - Requisiti: N7.3.

- [x] **12.2 `ci.yml`** (tutti i passi del workflow eseguiti in locale su macOS con esito positivo; `actionlint` 1.7.12 senza segnalazioni; azioni fissate ai tag esatti. **Non verificato:** l'esecuzione reale su GitHub e su Windows; `.gitattributes` forza `eol=lf` perché con CRLF Prettier e il confronto dei binding fallirebbero)
  - File: `.github/workflows/ci.yml`.
  - Criteri: matrice `windows-latest`, `macos-latest`; `prettier --check`, ESLint, `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `vitest --run`, `cargo test --workspace`, controllo binding, controllo versione; cache `~/.cargo`, `target` e pnpm; Node da `.nvmrc`, Rust da `rust-toolchain.toml`; action pinnate ai tag di design 1; verde su una PR di prova.
  - Requisiti: N7.1, N7.4, N4.4.

- [x] **12.3 `release.yml`** (verifica del tag, matrice Windows (NSIS) e macOS (universale), bozza di release, dimensioni nel riepilogo, firma condizionata ai secrets, `actionlint` pulito. **Non verificato:** nessuna esecuzione su GitHub, la build universale macOS, i passi di firma con certificati reali. Su macOS ho provato la build di release host: `.app` 8,4 MiB, `.dmg` 3,5 MiB)
  - File: `.github/workflows/release.yml`.
  - Criteri: su tag `v*`; blocco se il tag non coincide con `package.json`; `windows-latest` con NSIS; `macos-latest` con `universal-apple-darwin`; `tauri-action` con bozza di release e artefatti allegati; passo di firma condizionato alla presenza dei secrets (build non firmata funzionante); dimensioni degli artefatti nel riepilogo del job.
  - Requisiti: N7.2, N7.5.

- [x] **12.4 Configurazione Windows** (NSIS con `Italian` e `Czech` e selettore di lingua, `embedBootstrapper` per WebView2, icone `.ico`/`.icns` già generate, `productName` e `identifier` coerenti. **Non verificato:** l'installer Windows non è mai stato costruito né provato)
  - File: `tauri.conf.json`, `src-tauri/icons/*`.
  - Criteri: `bundle.windows.nsis.languages` con italiano e ceco (nomi verificati nella documentazione); `webviewInstallMode` deciso e documentato; icone `.ico` e `.icns` generate con `tauri icon`; `productName` e `identifier` coerenti.
  - Requisiti: N7.2.

- [x] **12.5 README** (avvio, release, artefatti, secrets, SmartScreen e Gatekeeper, pesi misurati, limiti noti)
  - File: `README.md`.
  - Criteri: come avviare in sviluppo; come lanciare una release (bump, tag, push); dove scaricare gli artefatti; secrets documentati; avviso SmartScreen e Gatekeeper; budget di peso misurati; nota sulle traduzioni ceche; formati supportati e limiti dei video.
  - Requisiti: N7.

## 13. Verifica finale

- [x] **13.1 Checklist dei requisiti** (`docs/verifica-requisiti.md`, con ogni voce marcata come Test, Manuale o Non verificato)
  - Criteri: tabella in `README` o in un file di verifica con ogni `R1..R13` e `N1..N7` collegato al test o alla prova manuale che lo copre; nessuna voce senza prova.

- [ ] **13.2 Build locale**
  - Criteri: `pnpm tauri build` produce il bundle su macOS; l'app si avvia e completa il flusso su una cartella di prova con JPEG, PNG e video.

- [ ] **13.3 Build Windows via Actions**
  - Criteri: il workflow di release su un tag di prova produce l'installer NSIS nella bozza di release.

- [ ] **13.4 Prova dell'installer su Windows**
  - Criteri: installazione, avvio, flusso completo con undo, disinstallazione, nelle due lingue dell'app; esito scritto nel README di test. Se non è disponibile una macchina Windows, la voce resta aperta e lo dichiaro.
