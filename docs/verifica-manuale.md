# Verifiche manuali

Prove che non si possono automatizzare nell'ambiente di sviluppo. Segna l'esito e la data accanto a ogni voce, e indica il sistema usato.

Prepara una cartella di prova **che puoi permetterti di rovinare**: 20–30 foto JPEG e PNG, un paio di video MP4/MOV, qualche file senza data, un file con lo stesso nome in due sottocartelle e due file identici. Meglio una copia, non l'originale.

## Flusso base (macOS e Windows)

- [ ] Scegli la cartella con il dialog nativo; compare nome e percorso.
- [ ] Trascina la cartella sulla finestra: viene accettata. Trascina due elementi o un file: compare il messaggio "Serve una sola cartella".
- [ ] "Anteprima": la tabella mostra data, fonte e destinazione di ogni file; le fonti sono plausibili (EXIF per le foto da fotocamera).
- [ ] Prima di premere "Organizza" controlla nel file manager che **nulla sia cambiato**.
- [ ] Escludi qualche riga con la casella e con la barra spaziatrice; "Organizza"; verifica che le righe escluse siano rimaste dove erano.
- [ ] Riepilogo: i conteggi tornano con ciò che vedi nelle cartelle. "Apri cartella" apre la cartella giusta.
- [ ] "Annulla operazione": lo stato torna come prima (confronta con la copia).
- [ ] Chiudi e riapri l'app subito dopo un'operazione: compare l'avviso "L'ultima operazione … si può ancora annullare" e l'annullamento funziona.
- [ ] Cambia una struttura o un filtro dopo l'anteprima: compare "L'anteprima non è aggiornata" e "Organizza" sparisce finché non la rigeneri.

## Operazioni lunghe

- [ ] Con una cartella grande (migliaia di file) la finestra resta reattiva durante scansione ed esecuzione.
- [ ] "Ferma" durante la scansione e "Annulla" durante l'esecuzione: si fermano; dopo "Annulla" l'undo ripristina quanto già fatto e non restano file `.photoorganizer-tmp`.
- [ ] Prova una cartella con almeno 100.000 file se ne hai una: annota tempo di scansione e fluidità dello scorrimento.

## Date

- [ ] Una foto di una fotocamera o di un telefono: la data in tabella coincide con quella dello scatto.
- [ ] Un video girato di sera: la data coincide con il giorno in cui l'hai girato (fuso orario).
- [ ] Un video registrato con un iPhone: controlla se la data è giusta (tag `com.apple.quicktime.creationdate`, mai provato con file reali).

## Lingua e temi

- [ ] Passa da IT a CS e viceversa dal selettore: tutto cambia subito, senza riavvio.
- [ ] Imposta la lingua dei nomi delle cartelle in ceco e verifica che il nome (`03 - březen`) sia scritto correttamente.
- [ ] **Fai rivedere i testi in ceco a un madrelingua** (tutto `app/i18n/cs.json` e i nomi dei mesi in `layout.rs`).
- [ ] Tema chiaro, scuro e di sistema: leggibilità, contrasto, focus visibile su ogni controllo.
- [ ] Con "Riduci movimento" attivo nel sistema, non ci sono transizioni.

## Accessibilità

- [ ] Percorso completo solo da tastiera: scelta cartella, filtri, anteprima, righe della tabella (frecce, spazio, Maiusc+frecce), "Organizza", riepilogo, dialog. Il focus è sempre visibile.
- [ ] Il dialog di conferma si chiude con Esc e il focus torna al pulsante che l'ha aperto.
- [ ] **VoiceOver (macOS)**: la tabella viene letta come griglia con numero di righe; l'avanzamento è annunciato circa una volta al secondo; gli errori sono annunciati.
- [ ] **NVDA (Windows)**: stesso controllo.

## Solo Windows

- [ ] Installer NSIS: scelta della lingua (italiano/ceco), installazione, avvio, disinstallazione.
- [ ] Con WebView2 assente il bootstrapper incluso lo installa (richiede rete).
- [ ] Avviso SmartScreen per l'installer non firmato: compare e si può superare come descritto nel README.
- [ ] File aperto da un altro programma (es. una foto aperta in un editor) durante "Organizza": compare un errore su quel file e gli altri proseguono.
- [ ] Un percorso con più di 260 caratteri viene elaborato senza errori.
- [ ] Una giunzione (`mklink /J`) dentro la cartella verso un'altra cartella: i file dell'altra cartella non vengono toccati.
- [ ] Spostamento verso un disco diverso: i file arrivano interi (copia verificata) e l'originale sparisce solo dopo.

## Solo macOS

- [ ] `.dmg` Apple Silicon (`aarch64`) su un Mac con chip M e `.dmg` Intel (`x64`) su un Mac Intel: entrambi si avviano.
- [ ] Avviso Gatekeeper per l'app non firmata: si supera come descritto nel README.
- [ ] Cartella su un volume esterno (exFAT/FAT): lo spostamento funziona (non esistono hard link, quindi usa la copia verificata).

## Release

- [ ] Esegui la procedura del README con un tag di prova (es. `v0.1.0-rc.1`) e controlla che la bozza contenga installer per Windows e macOS, e che le dimensioni compaiano nel riepilogo del job.
