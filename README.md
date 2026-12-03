# Photo Organizer

[![Ultima versione](https://img.shields.io/github/v/release/spawn81/photoOrganizer?label=ultima%20versione&color=0f6e6e)](https://github.com/spawn81/photoOrganizer/releases/latest)
[![Scarica](https://img.shields.io/badge/scarica-Windows%20%C2%B7%20macOS-0f6e6e)](https://github.com/spawn81/photoOrganizer/releases/latest)
[![Licenza: GPL-3.0](https://img.shields.io/badge/licenza-GPL--3.0-0f6e6e)](LICENSE)
[![CI](https://github.com/spawn81/photoOrganizer/actions/workflows/ci.yml/badge.svg)](https://github.com/spawn81/photoOrganizer/actions/workflows/ci.yml)

App desktop che ordina foto e video in cartelle per data di scatto. Funziona su Windows e macOS, in italiano e in ceco. Costruita con Tauri v2 (Rust), Nuxt 4 e Vue 3.

Prima di spostare o copiare qualsiasi file mostra un'anteprima con la data trovata per ogni file e la sua fonte. Non sovrascrive mai nulla e ogni operazione si può annullare, anche dopo aver chiuso l'app.

## Scaricare

Gli installer dell'ultima versione sono nella pagina [**Releases**](https://github.com/spawn81/photoOrganizer/releases/latest).

| Sistema                               | File                                  |
| ------------------------------------- | ------------------------------------- |
| Windows                               | `Photo.Organizer_x.y.z_x64-setup.exe` |
| macOS Apple Silicon (M1 e successivi) | `Photo.Organizer_x.y.z_aarch64.dmg`   |
| macOS Intel                           | `Photo.Organizer_x.y.z_x64.dmg`       |

Se non sai quale Mac hai: menu Apple → _Informazioni su questo Mac_; "Chip Apple M…" è Apple Silicon, "Processore Intel" è Intel. Su macOS apri il `.dmg` e trascina l'app nella cartella Applicazioni. I file non sono firmati: alla prima apertura il sistema mostra un avviso (vedi [Avvisi con installer non firmati](#avvisi-con-installer-non-firmati)).

## Cosa fa

- **Data di ogni file**, in quest'ordine: EXIF (`DateTimeOriginal`) o metadati del video, data nel nome del file (`IMG_20240315_…`, `2024-03-15`, `PXL_…`, `WhatsApp Image …`, `Screenshot_…`), data di modifica (disattivabile). L'anteprima indica quale fonte è stata usata.
- **Formati**: JPEG e PNG; video MP4, MOV, M4V. Le estensioni si possono cambiare nell'app. HEIC, TIFF e RAW non sono supportati in questa versione.
- **Filtri opzionali** per anno, mese e tipo: senza filtri organizza tutto. Il filtro usa la data trovata, non il testo del nome.
- **Strutture**: `Anno/Mese`, `Anno/MM - nome mese`, `Anno/Anno-MM`, `Anno/Anno-MM-GG`. I nomi dei mesi seguono la lingua scelta per le cartelle (italiano o ceco), indipendente dalla lingua dell'interfaccia.
- **Conflitti**: rinomina con `(1)`, `(2)` oppure salta. Un file identico (stessa dimensione e stesso hash BLAKE3) è un duplicato e viene sempre saltato.
- **Sposta o copia**, con sottocartelle opzionali e destinazione diversa dalla sorgente.
- **Annullamento**: l'operazione in corso si ferma dopo il file in lavorazione; l'ultima operazione si può annullare in qualsiasi momento, anche dopo un riavvio.

## Requisiti per sviluppare

| Strumento | Versione | Dove è fissata        |
| --------- | -------- | --------------------- |
| Node      | 22.17.1  | `.nvmrc`, `engines`   |
| pnpm      | 12.23.0  | `packageManager`      |
| Rust      | 1.100.1  | `rust-toolchain.toml` |

Su macOS servono gli strumenti da riga di comando di Xcode; su Windows i Build Tools di Visual Studio e WebView2 (già presente su Windows 11). Vedi i [prerequisiti di Tauri](https://v2.tauri.app/start/prerequisites/).

```sh
pnpm install
pnpm tauri dev          # avvia l'app in sviluppo
```

## Comandi utili

| Comando                                                                                        | Cosa fa                                                                 |
| ---------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------- |
| `pnpm test --run`                                                                              | test del frontend (Vitest)                                              |
| `cargo test --workspace` (in `src-tauri/`)                                                     | test di Rust, compreso il flusso completo anteprima → esecuzione → undo |
| `pnpm lint`, `pnpm format:check`, `pnpm typecheck`                                             | ESLint, Prettier, vue-tsc                                               |
| `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings` (in `src-tauri/`) | rustfmt e clippy                                                        |
| `pnpm bindings`                                                                                | rigenera `app/bindings.ts` dai tipi Rust (lo fa anche `cargo test`)     |
| `pnpm check:contrast`                                                                          | verifica i contrasti WCAG AA dei due temi                               |
| `pnpm version:check`                                                                           | verifica che la versione sia allineata in tutti i file                  |
| `pnpm tauri build`                                                                             | crea gli installer per il sistema in uso                                |

## Struttura

```
app/                      frontend Nuxt: solo presentazione e stato
  bindings.ts             GENERATO da Rust (non modificare a mano)
  i18n/{it,cs}.json       tutte le stringhe dell'interfaccia
src-tauri/
  src/                    comandi Tauri, stato, eventi, log
  crates/photo_core/      logica di dominio, senza dipendenze da Tauri
  capabilities/           permessi della finestra (solo i comandi dell'app)
scripts/                  controllo contrasti e versione unica
```

Tutta la logica (date, piano, conflitti, esecuzione, undo) sta in `photo_core` ed è testabile senza Tauri. Il frontend non indica mai singoli file: passa solo cartelle, che Rust valida di nuovo, e indirizza le righe del piano per identificativo.

## Fare una release

La versione ha una sola fonte, `version` in `package.json`. `tauri.conf.json` la legge da lì; `Cargo.toml` e `Cargo.lock` si allineano con uno script.

```sh
pnpm version:set 1.2.3          # aggiorna package.json, Cargo.toml e Cargo.lock
git commit -am "Versione 1.2.3"
git tag v1.2.3
git push origin main v1.2.3     # il tag avvia il workflow "Release"
```

Il workflow verifica che il tag coincida con la versione, costruisce l'installer Windows (NSIS) e due `.dmg` per macOS, uno per Apple Silicon e uno per Intel, e **pubblica subito la release** su GitHub con gli installer allegati. Non c'è un passo di approvazione: il tag è la decisione di rilasciare. Se una build fallisce la release non viene pubblicata; se esce con un difetto, cancella la release e il tag (`git push origin :refs/tags/vX.Y.Z`) e rifai il tag con la versione corretta.

Per una prova usa un tag di prerelease (es. `v0.2.0-rc.1`): la release esce comunque pubblica, quindi cancellala dopo le verifiche.

I workflow usano gli stessi Node e Rust del lavoro locale (`.nvmrc` e `rust-toolchain.toml`). La CI (`ci.yml`) gira su ogni push e pull request, su Windows e macOS.

### Scaricare gli installer

- Da una release pubblicata: pagina _Releases_ del repository, sezione _Assets_.
- Dall'esecuzione del workflow: scheda _Actions_, riepilogo del job (riporta la dimensione di ogni installer).

### Firma del codice (opzionale)

Senza secrets la build funziona ma gli installer **non sono firmati**. Per firmarli aggiungi questi secrets in _Settings → Secrets and variables → Actions_; i passi di firma si attivano da soli.

| Piattaforma | Secrets                                                                                                                                                                         |
| ----------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| macOS       | `APPLE_CERTIFICATE` (file `.p12` in base64), `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY`, `APPLE_ID`, `APPLE_PASSWORD` (password specifica per app), `APPLE_TEAM_ID` |
| Windows     | `WINDOWS_CERTIFICATE` (file `.pfx` in base64), `WINDOWS_CERTIFICATE_PASSWORD`                                                                                                   |

I passi di firma non sono stati provati con certificati reali: al primo tentativo controlla il log del workflow.

### Avvisi con installer non firmati

- **Windows (SmartScreen)**: compare "Windows ha protetto il PC". Premi _Ulteriori informazioni_, poi _Esegui comunque_. L'avviso scompare solo con un certificato di firma e una reputazione costruita nel tempo.
- **macOS (Gatekeeper)**: l'app non firmata viene bloccata al primo avvio. Apri _Impostazioni di Sistema → Privacy e sicurezza_ e premi _Apri comunque_ accanto al nome dell'app. In alternativa, da terminale: `xattr -dr com.apple.quarantine "/Applications/Photo Organizer.app"`.

## Sicurezza

- Il frontend non ha accesso diretto a file, shell, dialog o opener: la capability concede solo i comandi dell'app (`src-tauri/capabilities/default.json`). Dialog di selezione e apertura cartella sono usati da Rust.
- CSP restrittiva, nessuna risorsa remota, nessun font o libreria da CDN.
- I test verificano che comandi registrati, `build.rs` e capability restino allineati e che la CSP non si allarghi.
- Il log (cartella dati dell'app, ultimi 7 giorni) contiene solo conteggi e codici di errore, mai nomi di file o percorsi.

## Peso

Misure di questa versione (non sono garanzie):

| Voce                                | Valore           | Obiettivo |
| ----------------------------------- | ---------------- | --------- |
| JavaScript caricato all'avvio       | ~94 kB compressi | < 150 kB  |
| CSS                                 | ~5 kB compressi  | < 30 kB   |
| App macOS (Apple Silicon)           | 8,4 MiB          | n/d       |
| Installer `.dmg` (Apple Silicon)    | 3,5 MiB          | n/d       |
| Installer Windows (`x64-setup.exe`) | 4,7 MiB          | n/d       |

La dimensione di ogni installer compare anche nel riepilogo del job di release.

## Limiti noti

- Le date dei video si leggono dal contenitore (MP4, MOV). Sono in UTC e vengono convertite nel fuso del computer; il tag Apple con l'ora locale (`com.apple.quicktime.creationdate`) è gestito ma non è stato provato con file reali.
- I test usano file di prova costruiti secondo le specifiche, non file di fotocamere reali.
- Le traduzioni in ceco sono state scritte senza revisione di un madrelingua.
- Il comportamento su Windows (file in uso, percorsi oltre 260 caratteri, giunzioni) è coperto da codice e test scritti ma eseguiti solo dalla CI.
- `tauri-specta` è in versione release candidate (`2.0.0-rc.29`, fissata esatta): per Tauri v2 non esiste una stabile.

## Licenza

GPL-3.0, vedi `LICENSE`.
