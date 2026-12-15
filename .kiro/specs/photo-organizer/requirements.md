# Requisiti: Photo Organizer

Porting di una utility Python/Tkinter in app desktop **Tauri v2 + Nuxt + Vue 3 + TypeScript**. UI e testi in italiano.

## Decisioni di perimetro

| Tema | Decisione |
|---|---|
| Piattaforme v1 | Windows e macOS. Linux escluso (nessun target in CI/release). |
| Formati v1 | Immagini JPEG e PNG. Video (MP4, MOV, M4V) con data dai metadati del contenitore, "se fattibile": la fattibilità del crate va confermata in `design.md`. HEIC, TIFF e RAW sono fuori dalla v1. |
| Node | 24.16.0 (prima 22.17.1). Nuxt fissato alla 4.4.8: con Node 22.17.1 era l'ultima versione compatibile, con Node 24.16.0 si può valutare la 4.5+. |
| Gestore pacchetti | pnpm. |
| Lingua | Italiano e ceco, con selettore nell'app. Stringhe centralizzate, così altre lingue si aggiungono con un solo file. |

## Glossario

- **Sorgente**: cartella scelta dall'utente.
- **Destinazione**: cartella radice in cui vengono create le sottocartelle di data. Di default coincide con la sorgente.
- **Piano**: elenco di azioni calcolato in anteprima, senza modificare il disco.
- **Manifest**: file JSON versionato con le operazioni eseguite, usato per l'undo.
- **Fonte della data**: EXIF/metadati, nome file, oppure data di modifica.

## Problemi dell'originale da risolvere

Il match per sottostringa sul nome è fragile ("01" compare ovunque). Mancano anteprima, annullamento e gestione dei conflitti. La UI si blocca durante l'operazione e non c'è un log. Anno e mese sono filtri obbligatori.

## R1. Selezione cartella

1. Quando l'utente preme "Scegli cartella", il sistema deve aprire il dialog nativo di selezione cartella.
2. Quando l'utente trascina una cartella sulla finestra, il sistema deve impostarla come sorgente.
3. Se l'utente trascina un file o più elementi, il sistema deve rifiutare il rilascio e spiegare che serve una sola cartella.
4. All'avvio il sistema deve proporre l'ultima sorgente usata, se esiste ancora; altrimenti deve mostrare lo stato vuoto.

## R2. Determinazione della data

1. Il sistema deve determinare la data di ogni file con questa priorità: (a) EXIF `DateTimeOriginal` per JPEG e PNG, o data di creazione dei metadati del contenitore per i video; (b) data nel nome file; (c) data di modifica.
2. Il sistema deve registrare per ogni file la fonte usata e mostrarla nell'anteprima.
3. Il sistema deve riconoscere nel nome file almeno i pattern: `IMG_YYYYMMDD_...`, `YYYY-MM-DD`, `YYYYMMDD`, `PXL_YYYYMMDD_...`, `WhatsApp Image YYYY-MM-DD ...`, `Screenshot_YYYYMMDD-...`, `VID_YYYYMMDD_...`.
4. Se un candidato del nome file non è una data di calendario valida (mese 13, giorno 32, 30 febbraio) o l'anno è fuori dall'intervallo 1990..anno corrente+1, il sistema deve scartarlo e passare alla fonte successiva.
5. Se l'utente disattiva il fallback sulla data di modifica e nessuna altra fonte è disponibile, il sistema deve marcare il file "senza data" e non pianificarne lo spostamento.
6. Se i metadati sono corrotti o illeggibili, il sistema deve passare alla fonte successiva senza interrompere la scansione.
7. Se `DateTimeOriginal` è assente ma il metadato ha un fuso orario, il sistema deve usare la data locale scritta nel metadato, senza convertirla.

## R3. Filtri (tutti opzionali)

1. Il sistema deve offrire filtri per anno ("Tutti" o un numero a 4 cifre), mese ("Tutti" o gen..dic) e tipo (immagini, video, tutto).
2. Il sistema deve permettere di modificare l'elenco delle estensioni per ciascun tipo. Default: immagini `jpg, jpeg, png`; video `mp4, mov, m4v`. Il confronto sulle estensioni non è sensibile alle maiuscole.
3. Quando nessun filtro è attivo, il sistema deve pianificare tutti i file riconosciuti.
4. Il filtro anno/mese deve usare la data determinata in R2, non il testo del nome file.
5. Se un file non rispetta i filtri, il sistema deve mostrarlo come "ignorato" e non pianificarlo.

## R4. Struttura di destinazione

1. Il sistema deve offrire quattro strutture: `Anno/Mese`, `Anno/MM - nome mese`, `Anno/Anno-MM`, `Anno/Anno-MM-GG`.
2. Il sistema deve usare i nomi dei mesi nella lingua scelta per i nomi delle cartelle (R13.3): italiano (gennaio..dicembre) o ceco (leden..prosinec).
3. Quando l'utente cambia struttura, il sistema deve aggiornare subito l'anteprima del percorso e l'albero di destinazione.
4. Il sistema deve evitare nei nomi di cartella i caratteri non validi su Windows e i nomi riservati (`CON`, `NUL`, ecc.).

## R5. Modalità e ambito

1. Il sistema deve offrire le modalità "Sposta" e "Copia". Default: "Sposta".
2. Il sistema deve offrire l'opzione "Includi sottocartelle", disattivata di default.
3. Il sistema deve permettere una destinazione diversa dalla sorgente. Default: la sorgente.
4. Quando una sottocartella ha già la forma di destinazione (es. `2024/03`), il sistema deve evitare di ripianificare i file già al posto giusto: li deve segnare "già a posto".
5. Il sistema non deve elaborare la cartella di destinazione come sorgente se è annidata nella sorgente, oltre al caso del punto 4.

## R6. Anteprima obbligatoria

1. Il sistema non deve modificare il disco prima che l'utente abbia visto l'anteprima e premuto "Organizza".
2. L'anteprima deve mostrare per ogni file: nome, data rilevata, fonte della data, destinazione, stato.
3. Gli stati sono: ok, conflitto, duplicato, senza data, ignorato, già a posto. Ogni stato deve avere testo e forma, non solo colore.
4. L'utente deve poter escludere singole righe o un gruppo di righe selezionate. Le righe escluse non vengono eseguite.
5. Se l'utente cambia filtri, struttura o modalità dopo l'anteprima, il sistema deve segnare l'anteprima come non aggiornata e disabilitare "Organizza" finché non viene rigenerata.
6. L'anteprima deve poter essere ordinata e filtrata per stato.

## R7. Conflitti e duplicati

1. Quando il file di destinazione esiste, il sistema deve applicare la politica scelta dall'utente: "Salta" o "Rinomina con suffisso (1), (2), ...". Default: "Rinomina".
2. Quando dimensione e hash BLAKE3 coincidono, il sistema deve marcare il file come duplicato e saltarlo, qualunque sia la politica scelta.
3. Il sistema non deve mai sovrascrivere un file esistente.
4. Il sistema deve rilevare anche i conflitti tra due file del piano che puntano allo stesso percorso di destinazione.
5. Il sistema deve controllare di nuovo l'esistenza della destinazione subito prima di scrivere, perché il disco può cambiare tra anteprima ed esecuzione.
6. Il sistema deve calcolare l'hash solo quando le dimensioni coincidono.

## R8. Esecuzione non bloccante

1. Quando l'utente preme "Organizza", il sistema deve eseguire in un thread separato dalla UI.
2. Il sistema deve emettere avanzamento tipizzato: file elaborati su totale, spostati/copiati, saltati, duplicati, errori, file corrente.
3. Il sistema deve limitare la frequenza degli aggiornamenti di avanzamento a non più di 20 al secondo.
4. Quando l'utente preme "Annulla", il sistema deve fermarsi dopo il file in corso, senza lasciare file parziali, e deve produrre un manifest con quanto già eseguito.
5. Durante l'esecuzione il sistema deve disabilitare i controlli di configurazione.

## R9. Undo

1. Alla fine di ogni esecuzione che ha modificato il disco (anche annullata o con errori) il sistema deve scrivere un manifest JSON con versione dello schema, data, modalità e per ogni operazione percorso di origine e di destinazione. Se l'esecuzione non ha spostato né copiato alcun file, non scrive il manifest, così "Annulla operazione" non si riferisce mai a un'operazione vuota.
2. Il sistema deve salvare il manifest su disco nella cartella dati dell'app, così che l'undo funzioni dopo la chiusura dell'app.
3. Quando l'utente preme "Annulla operazione", il sistema deve riportare i file spostati alla posizione originale e, per le copie, rimuovere le copie create.
4. Prima di ripristinare un file, il sistema deve verificare che la destinazione sia ancora presente e invariata (dimensione e data di modifica). Se non lo è, deve saltare quel file e segnalarlo.
5. Se la posizione originale è occupata, il sistema non deve sovrascrivere e deve segnalare il file.
6. Dopo l'undo il sistema deve rimuovere le cartelle di data rimaste vuote e create dall'operazione, e solo quelle.
7. Il sistema deve conservare i manifest delle ultime 10 operazioni e permettere l'undo della più recente. L'undo di operazioni precedenti non è in perimetro.
8. Se il manifest ha una versione di schema sconosciuta, il sistema deve rifiutarlo con un messaggio chiaro.

## R10. Riepilogo finale

1. A fine operazione il sistema deve mostrare: spostati/copiati, saltati, duplicati, errori con motivo per ogni file.
2. Il riepilogo deve offrire "Apri cartella" (nel file manager del sistema) e "Annulla operazione".
3. L'utente deve poter copiare l'elenco degli errori negli appunti.

## R11. Robustezza

1. Il sistema non deve andare in panic su percorsi non UTF-8, permessi negati, file in uso o cartelle di sistema. Ogni errore diventa una riga d'errore nel riepilogo e l'operazione prosegue sugli altri file.
2. Il sistema deve gestire percorsi lunghi su Windows (oltre 260 caratteri).
3. Il sistema non deve seguire symlink e junction che portano fuori dalla sorgente.
4. Quando sorgente e destinazione sono su volumi diversi, il sistema deve copiare, verificare (dimensione e hash) e solo dopo rimuovere l'originale.
5. Il sistema deve rifiutare come sorgente o destinazione le radici di unità e le cartelle di sistema (es. `C:\Windows`, `/System`).
6. Quando un file è in uso (Windows), il sistema deve segnalarlo come errore del singolo file.
7. Il sistema deve preservare la data di modifica dei file copiati o spostati tra volumi.

## R12. Impostazioni persistenti

1. Il sistema deve salvare in locale: tema (chiaro, scuro, sistema), lingua dell'interfaccia, lingua dei nomi delle cartelle, struttura di destinazione, politica conflitti, modalità, fallback mtime, estensioni, ultima cartella.
2. Se il file delle impostazioni è corrotto o ha una versione sconosciuta, il sistema deve usare i valori di default e non bloccarsi.

## R13. Lingua

1. Il sistema deve offrire italiano e ceco come lingue dell'interfaccia, con un selettore sempre raggiungibile (impostazioni) che applica la scelta subito, senza riavvio.
2. Al primo avvio il sistema deve usare la lingua del sistema se è italiano o ceco, altrimenti l'italiano.
3. Il sistema deve avere un'impostazione separata "Lingua dei nomi delle cartelle" (italiano o ceco), con default uguale alla lingua dell'interfaccia al primo avvio. Cambiare la lingua dell'interfaccia dopo non modifica i nomi delle cartelle già impostati.
4. Se la lingua dei nomi delle cartelle cambia dopo l'anteprima, il sistema deve segnalare l'anteprima come non aggiornata (R6.5).
5. Tutti i testi, i messaggi d'errore, le date e i numeri mostrati devono seguire la lingua scelta. I plurali devono rispettare le regole della lingua (il ceco ha forme diverse per 1, 2-4 e 5 o più).
6. Il sistema non deve mostrare in nessun caso chiavi di traduzione mancanti: se manca una stringa in ceco, usa quella italiana e registra un avviso nel log.

## Requisiti non funzionali

### N1. Prestazioni
1. Il sistema deve gestire cartelle con almeno 100.000 file senza congelare la UI.
2. Scansione e hashing devono girare fuori dal thread UI e inviare i risultati a blocchi tramite `Channel` Tauri.
3. La tabella deve essere virtualizzata. Il rendering non deve dipendere dal numero totale di righe.
4. Il sistema deve permettere di annullare anche la scansione.

### N2. Sicurezza
1. Il sistema deve usare capabilities Tauri minime: solo `dialog`, `opener` (solo "apri cartella") e `store`. Shell disabilitata. Nessun `fs` esposto al frontend.
2. Il sistema deve applicare una CSP restrittiva, senza risorse remote né CDN.
3. Il frontend non deve poter indicare percorsi arbitrari per le operazioni di scrittura: sorgente e destinazione arrivano dal dialog o dal drop e vengono validate in Rust.
4. Le scelte vanno documentate in `design.md`.

### N3. Architettura
1. La logica di dominio (data, piano, esecuzione, undo) sta in un crate Rust `photo_core` senza dipendenze da Tauri e testabile da solo.
2. I tipi condivisi Rust/TypeScript sono generati automaticamente, senza duplicati scritti a mano.
3. La UI Vue contiene solo presentazione e stato.
4. Gli errori di dominio usano `thiserror` e hanno un codice stabile e vengono mostrati come messaggi comprensibili nella lingua scelta. I log usano `tracing` su file ruotato nella cartella dati dell'app.

### N4. Qualità e test
1. Unit test Rust: parsing date e pattern, pianificazione, conflitti, undo, con `tempfile`.
2. Test Vitest sui composable.
3. Almeno un test end-to-end del flusso anteprima, esecuzione, undo su cartella temporanea.
4. `cargo clippy -D warnings`, `cargo fmt --check`, ESLint e Prettier devono passare.

### N5. Accessibilità
1. Tutte le azioni devono essere raggiungibili da tastiera, con focus visibile.
2. Il contrasto deve rispettare WCAG AA in entrambi i temi.
3. Il sistema deve rispettare `prefers-reduced-motion`.

### N6. Interfaccia
1. Layout a due zone: configurazione a sinistra, anteprima a destra, barra inferiore con riepilogo e azione primaria.
2. Stile sobrio da strumento di lavoro, un solo colore d'accento, temi chiaro e scuro progettati separatamente, font di sistema o self-hosted, senza CDN.
3. Il dettaglio visivo e gli stati sono specificati in `design.md`.

### N7. Build e rilascio
1. La CI deve girare su Windows e macOS: lint, format check, test.
2. La release su tag `v*` deve produrre installer Windows (NSIS e/o MSI) e macOS (universal o arm64+x64) in una GitHub Release in bozza.
3. La versione ha una sola fonte e viene sincronizzata tra `package.json`, `Cargo.toml` e `tauri.conf.json`.
4. Node e Rust sono fissati nei workflow alla stessa versione di `.nvmrc` e `rust-toolchain.toml`.
5. La firma del codice è opzionale e condizionata alla presenza dei secrets. Il README documenta l'avviso SmartScreen e Gatekeeper per build non firmate.

## Fuori perimetro (v1)

HEIC, TIFF e RAW. Linux. Inglese (solo predisposizione). Undo di operazioni diverse dall'ultima. Rilevamento duplicati in tutta la libreria. Modifica dei metadati dei file.

## Punti aperti da chiudere in `design.md`

1. Crate per EXIF e per i metadati video (`kamadak-exif` o `nom-exif`), verificando PNG (chunk `eXIf`) e MP4/MOV. Se i video non sono supportabili in modo affidabile, ripiego su nome file e data di modifica, dichiarandolo nell'interfaccia.
2. Versioni di `specta` e `tauri-specta` compatibili con Tauri 2.13.
3. Compatibilità incrociata di Nuxt 4.4.8 con Vite 8, Tailwind 4 e TypeScript 7.
