//! Tabelle di traduzione dei menu generate dai file i18n
//! upstream di NotePadPQ (`i18n/*.json`): chiave = stringa dei
//! menu in italiano (come statico in `menu.rs`), valore =
//! traduzione nella lingua del gruppo. Voci con traduzioni
//! conflittuali tra chiavi diverse sono escluse.

pub const EN: &[(&str, &str)] = &[
    ("(apri un file per scoprire i task del progetto)", "(open a file to discover project tasks)"),
    ("(cartella predefinita dati utente)", "(default user data folder)"),
    ("(disabilitato)", "(disabled)"),
    ("(in fondo se nessuna riga è selezionata)", "(at the end if no row is selected)"),
    ("(nessun comando build per questo profilo)", "(no build command for this profile)"),
    ("(nessun comando compile per questo profilo)", "(no compile command for this profile)"),
    ("(nessun comando run per questo profilo)", "(no run command for this profile)"),
    ("(nessun file aperto — profilo non determinato)", "(no file open — profile not determined)"),
    ("(nessun profilo)", "(no profile)"),
    ("(nessun suggerimento)", "(no suggestions)"),
    ("(nessun task trovato in {dir})", "(no task found in {dir})"),
    ("(nessuna differenza)", "(no differences)"),
    ("(nessuna query recente)", "(no recent queries)"),
    ("(prime {max_items} righe mostrate)", "(showing first {max_items} lines)"),
    ("(solo LaTeX e Markdown)", "(LaTeX and Markdown only)"),
    ("(vuoto)", "(empty)"),
    ("+ Accoda", "+ Append"),
    ("+ Nuova…", "+ New…"),
    ("+ Separatore", "+ Separator"),
    ("+Gruppo", "+Group"),
    ("0 match trovati", "0 matches found"),
    ("0 risultati per «{query}»", "0 results for «{query}»"),
    ("1 match trovato", "1 match found"),
    ("A 3 vie", "3-way"),
    ("Abbassa sezione", "Demote section"),
    ("Abilita", "Enable"),
    ("Abilita autobackup periodico", "Enable periodic autobackup"),
    ("Abilita autocompletamento", "Enable autocomplete"),
    ("Abilita il ragionamento esteso di Claude (Opus 4.7 e Sonnet 4.5-thinking).

Con questa opzione attiva, il modello 'pensa' prima di rispondere:
analizza il problema da più angolazioni e produce risposte più accurate
su matematica, logica, codice complesso e pianificazione.

Svantaggio: usa molti più token e la risposta arriva più lentamente.", "Enable Claude's extended reasoning (Opus 4.7 and Sonnet 4.5-thinking).

With this option enabled, the model 'thinks' before answering:
it analyzes the problem from multiple angles and produces more accurate responses
for math, logic, complex code and planning.

Downside: uses many more tokens and the response arrives more slowly."),
    ("Abilita il rendering di diagrammi Mermaid nei blocchi mermaid)", "Enable Mermaid diagram rendering in mermaid)"),
    ("Abilita intestazione", "Enable header"),
    ("Abilita o disabilita i preset usati per estrarre simboli nella Function List. Seleziona un preset per configurarne i tipi di simbolo visibili.", "Enables or disables the presets used to extract symbols for the Function List. Select a preset to configure its visible symbol types."),
    ("Abilita pannello anteprima laterale", "Enable side preview panel"),
    ("Abilita piè di pagina", "Enable footer"),
    ("Abilitato", "Enabled"),
    ("Accenti internazionali", "International Accents"),
    ("Adatta alla larghezza", "Fit to width"),
    ("Adatta alla pagina intera", "Fit to full page"),
    ("Aggiorna", "Refresh"),
    ("Aggiorna (F5)", "Refresh (F5)"),
    ("Aggiorna albero", "Refresh tree"),
    ("Aggiorna automaticamente l'elenco quando il documento cambia", "Refresh the result list automatically when the document changes"),
    ("Aggiorna automaticamente l'elenco quando il documento cambia.", "Refresh the result list automatically when the document changes."),
    ("Aggiorna diff", "Refresh diff"),
    ("Aggiorna lista", "Refresh list"),
    ("Aggiorna lista file", "Refresh file list"),
    ("Aggiorna risultati automaticamente", "Auto-refresh results"),
    ("Aggiorna schema", "Refresh schema"),
    ("Aggiunge il testo selezionato (o il file intero se nulla è selezionato)
direttamente nel punto in cui si trova il cursore nel campo di input.

Utile per aggiungere contesto in mezzo a un messaggio già scritto.", "Adds the selected text (or the entire file if nothing is selected)
directly at the cursor position in the input field.

Useful for adding context in the middle of an already-written message."),
    ("Aggiunge una directory di file .cwl per il completamento LaTeX.", "Adds a directory of .cwl files for LaTeX completion."),
    ("Aggiungi", "Add"),
    ("Aggiungi alla toolbar", "Add to toolbar"),
    ("Aggiungi allo stage", "Stage file"),
    ("Aggiungi commenti magici…", "Add Magic Comments…"),
    ("Aggiungi cursore sopra", "Add Cursor Above"),
    ("Aggiungi cursore sotto", "Add Cursor Below"),
    ("Aggiungi file", "Add file"),
    ("Aggiungi file al progetto", "Add file to project"),
    ("Aggiungi file…", "Add file…"),
    ("Aggiungi gruppo", "Add group"),
    ("Aggiungi gruppo…", "Add group…"),
    ("Aggiungi margine verticale per ogni riga", "Add vertical padding per row"),
    ("Aggiungi nuova riga a fine file", "Add newline at end of file"),
    ("Aggiungi riga vuota a fine file", "Add newline at end of file"),
    ("Aggiungi tutte le modifiche (anche file nuovi) all'area di stage", "Add every change (including new files) to the staging area"),
    ("Aggiungi/Rimuovi bookmark", "Toggle Bookmark"),
    ("Aggiunto allo stage: {file}", "Staged: {file}"),
    ("Aiuto", "Help"),
    ("Aiuto contestuale", "Context Help"),
    ("Algoritmo:", "Algorithm:"),
    ("All'avvio recupera anche il contenuto dei documenti che non erano stati salvati (hot exit).
Il testo digitato non viene mai perso, anche senza Ctrl+S.", "On startup, also recovers the content of documents that were not saved (hot exit).
No work is ever lost, even without pressing Ctrl+S."),
    ("All'avvio riapre tutti i file che erano aperti nell'ultima sessione.
Solo i file già presenti su disco vengono ripristinati.", "On startup, reopens all files that were open in the last session.
Only files already present on disk are restored."),
    ("Allinea Tabella", "Align Table"),
    ("Allinea a destra", "Align right"),
    ("Allinea a sinistra", "Align left"),
    ("Allineamento colonne:", "Column alignment:"),
    ("Allineamento:", "Alignment:"),
    ("Alterna delimitatori matematica", "Toggle math delimiters"),
    ("Altezza:", "Height:"),
    ("Altro ▾", "More ▾"),
    ("Ambiente", "Environment"),
    ("Ambiente:", "Environment:"),
    ("Ambienti", "Environments"),
    ("Ambienti lista", "List Environments"),
    ("Ambienti tabella", "Table Environments"),
    ("Ampiezza della zona di bordo che attiva lo split", "Width of the edge zone that triggers a split"),
    ("Analizza il codice alla ricerca di bug e propone
la versione corretta con spiegazione degli errori trovati.", "Analyzes the code for bugs and proposes
the corrected version with explanation of errors found."),
    ("Analizza log con AI", "Analyze log with AI"),
    ("Analizza questo log di compilazione, spiega gli errori e suggerisci come correggerli.", "Analyze this compilation log, explain the errors and suggest how to fix them."),
    ("Annulla modifiche…", "Discard changes…"),
    ("Annullare le modifiche a «{file}»?
L'operazione non è recuperabile.", "Discard changes to “{file}”?
This cannot be undone."),
    ("Annullata.", "Cancelled."),
    ("Anteprima", "Preview"),
    ("Anteprima (prime 5 righe):", "Preview (first 5 lines):"),
    ("Anteprima BibTeX", "BibTeX Preview"),
    ("Anteprima HTML", "HTML Preview"),
    ("Anteprima Markdown", "Markdown Preview"),
    ("Anteprima abilitata.", "Preview enabled."),
    ("Anteprima di stampa", "Print Preview"),
    ("Anteprima disabilitata.", "Preview disabled."),
    ("Anteprima log:", "Log preview:"),
    ("Anteprima tabella (prime 10 righe dati)", "Table preview (first 10 data rows)"),
    ("Anteprima testo grezzo (prime 15 righe)", "Raw text preview (first 15 rows)"),
    ("Applica", "Apply"),
    ("Applica a tutte le colonne", "Apply to all columns"),
    ("Applica a tutte le righe", "Apply to all rows"),
    ("Applica correzione", "Apply fix"),
    ("Applica font", "Apply font"),
    ("Appunti vuoti", "Empty clipboard"),
    ("Apre il terminale di sistema nella cartella del file corrente.
Se nessun file è aperto, usa la cartella di NotePadPQ.", "Opens the system terminal in the current file's folder.
If no file is open, uses the NotePadPQ folder."),
    ("Apre l'editor del tema selezionato per modificarne colori e stili.", "Opens the selected theme editor to change its colors and styles."),
    ("Apre l'ultima risposta AI in un nuovo tab vuoto.
Contiene il testo completo della risposta, inclusi spiegazione e codice.", "Opens the last AI response in a new empty tab.
Contains the full response text, including explanation and code."),
    ("Apre la pagina Wikipedia completa nel browser predefinito", "Open the full Wikipedia page in the default browser"),
    ("Apre un menu con altre azioni contestuali:
Ottimizza, Test unitari, Review, Traduci commenti…", "Opens a menu with more contextual actions:
Optimize, Unit tests, Review, Translate comments…"),
    ("Apri", "Open"),
    ("Apri PDF", "Open PDF"),
    ("Apri PDF…", "Open PDF…"),
    ("Apri come testo", "Open as text"),
    ("Apri come testo semplice", "Open as plain text"),
    ("Apri directory contenente", "Open Containing Folder"),
    ("Apri documento rich text", "Open rich text document"),
    ("Apri documento…", "Open document…"),
    ("Apri file", "Open file"),
    ("Apri file CSV", "Open CSV file"),
    ("Apri file selezionato", "Open Selected File"),
    ("Apri foglio di calcolo", "Open spreadsheet"),
    ("Apri foglio...", "Open spreadsheet..."),
    ("Apri il PDF con il visualizzatore esterno predefinito", "Open PDF with the default external viewer"),
    ("Apri il PDF generato nel pannello anteprima", "Open the generated PDF in the preview panel"),
    ("Apri il PDF nel pannello web Qt integrato (modalità browser)", "Open PDF in the built-in Qt web panel (browser mode)"),
    ("Apri le impostazioni per configurare le chiavi API.
Ogni provider (Anthropic, OpenAI, Gemini) richiede una chiave separata.
Per Ollama non serve nessuna chiave.", "Open settings to configure API keys.
Each provider (Anthropic, OpenAI, Gemini) requires a separate key.
Ollama requires no key."),
    ("Apri nel browser", "Open in browser"),
    ("Apri nell'editor", "Open in editor"),
    ("Apri progetto", "Open project"),
    ("Apri progetto…", "Open project…"),
    ("Apri su GitHub/GitLab", "Open on GitHub/GitLab"),
    ("Apri terminale qui", "Open Terminal Here"),
    ("Apri un file .bib per usare questo comando.", "Open a .bib file to use this command."),
    ("Apri un file in un repository Git oppure scegli una cartella.", "Open a file inside a Git repository or choose a folder."),
    ("Apri un file per attivare il profilo di compilazione", "Open a file to activate the build profile"),
    ("Apri un nuovo tab di query", "Open a new query tab"),
    ("Apri un terminale sotto l'output di compilazione", "Open a terminal below the compilation output"),
    ("Apri una cartella/repository Git…", "Open a Git folder/repository…"),
    ("Apri...", "Open..."),
    ("Apri/chiudi il campo System Prompt.

Il system prompt è una istruzione permanente che il modello segue
per tutta la conversazione, prima di qualsiasi messaggio dell'utente.

Esempi utili:
  • «Rispondi sempre in italiano»
  • «Sei un esperto di Python. Sii conciso.»
  • «Non usare mai elenchi puntati nelle risposte»", "Open/close the System Prompt field.

The system prompt is a permanent instruction the model follows
throughout the conversation, before any user message.

Useful examples:
  • «Always respond in English»
  • «You are a Python expert. Be concise.»
  • «Never use bullet points in responses»"),
    ("Apri: {name}", "Open: {name}"),
    ("Arabo", "Arabic"),
    ("Arancione", "Orange"),
    ("Aspetto", "Appearance"),
    ("Assegna", "Assign"),
    ("Attenua il testo fuori dal paragrafo corrente per aiutare la concentrazione", "Dim text outside the current paragraph to help concentration"),
    ("Attenua il testo fuori dal paragrafo corrente. Attivabile dal menu Documento.", "Dim text outside the current paragraph. Can be toggled from the Document menu."),
    ("Attesa dopo l'ultima modifica prima di aggiornare l'anteprima. Un valore maggiore riduce il carico durante la digitazione.", "Wait time after the last edit before updating the preview. A larger value reduces load while typing."),
    ("Attiva automaticamente", "Enable automatically"),
    ("Attiva dopo:", "Trigger after:"),
    ("Attiva il completamento automatico mentre scrivi. Puoi comunque richiamarlo manualmente con Ctrl+Spazio.", "Enables automatic completion while typing. You can still trigger it manually with Ctrl+Space."),
    ("Attiva tail mode: scorrimento automatico a fine output", "Toggle tail mode: auto-scroll to end of output"),
    ("Attiva/disattiva la sincronizzazione navigazione PDF ↔ TeX", "Enable/disable PDF ↔ TeX navigation sync"),
    ("Aumenta indentazione", "Increase Indent"),
    ("Aumenta zoom (+25%)", "Zoom in (+25%)"),
    ("Auto-chiusura parentesi/virgolette", "Auto-close Brackets/Quotes"),
    ("Auto-indenta su incolla", "Auto-indent on Paste"),
    ("Auto-salvataggio", "Auto-save"),
    ("Autobackup automatico", "Automatic backup"),
    ("Autocompletamento", "Autocomplete"),
    ("Automatico (rileva il terminale installato)", "Automatic (detects the installed terminal)"),
    ("Autore", "Author"),
    ("Avanti", "Forward"),
    ("Avanzate", "Advanced"),
    ("Avvia automaticamente il profilo di compilazione quando salvi il file corrente.", "Automatically starts the build profile when the current file is saved."),
    ("Avvia la ricerca nei file della cartella selezionata", "Start searching in files of the selected folder"),
    ("Avvia la ricerca nel documento aperto nell'editor corrente.
I risultati vengono aggiunti all'albero e sostituiscono quelli precedenti.
Funziona come il 'Trova tutto' ma integrato in questo pannello.", "Start searching in the currently open document.
Results replace the previous ones.
Works like 'Find all' but integrated in this panel."),
    ("Avvia la ricerca su Wikipedia", "Search on Wikipedia"),
    ("Avvio: {command}", "Starting: {command}"),
    ("Avvisi", "Warnings"),
    ("Avvolgi in Ambiente...", "Wrap in Environment..."),
    ("Avvolgi in ambiente", "Wrap in environment"),
    ("Avvolgi selezione", "Wrap selection"),
    ("Azione", "Action"),
    ("Backup automatico non riuscito per {path}: {error}", "Automatic backup failed for {path}: {error}"),
    ("Barra degli strumenti", "Toolbar"),
    ("Barra di ricerca rapida", "Quick Search Bar"),
    ("Barra di stato", "Status Bar"),
    ("Barra verticale  |", "Pipe  |"),
    ("Barrato", "Strikethrough"),
    ("Bibliografia", "Bibliography"),
    ("Binario", "Binary"),
    ("Binario:", "Binary:"),
    ("Blocco di codice", "Code block"),
    ("Blu", "Blue"),
    ("Bookmark precedente", "Previous Bookmark"),
    ("Bordo destro (ultima colonna):", "Right border (last column):"),
    ("Bordo inferiore (ultima riga)", "Bottom border (last row)"),
    ("Bordo sinistro:", "Left border:"),
    ("Bordo superiore", "Top border"),
    ("Branch: <b>{branch}</b> — {count} file modificati", "Branch: <b>{branch}</b> — {count} changed files"),
    ("C  —  centro adattivo  [tabulary]", "C  —  adaptive center  [tabulary]"),
    ("CARATTERI BASE
.       Qualsiasi carattere (tranne \\n)
\\d      Cifra [0-9]
\\D      Non-cifra
\\w      Parola [a-zA-Z0-9_]
\\W      Non-parola
\\s      Spazio bianco
\\S      Non-spazio
\\b      Confine di parola
\\B      Non-confine

QUANTIFICATORI
*       0 o più (greedy)
+       1 o più (greedy)
?       0 o 1 (greedy)
*?      0 o più (lazy)
+?      1 o più (lazy)
{n}     Esattamente n volte
{n,m}   Da n a m volte

ANCORE
^       Inizio riga/stringa
$       Fine riga/stringa
\\A      Inizio stringa
\\Z      Fine stringa

GRUPPI
(...)       Gruppo di cattura
(?:...)     Gruppo non catturante
(?P<n>...)  Gruppo con nome n
(?=...)     Lookahead positivo
(?!...)     Lookahead negativo
(?<=...)    Lookbehind positivo
(?<!...)    Lookbehind negativo

CLASSI
[abc]   a, b o c
[^abc]  Non a, b o c
[a-z]   Da a a z
[\\d\\w]  Cifre e parole

SOSTITUZIONE
\\1, \\2  Gruppo catturato per numero
\\g<n>   Gruppo catturato per nome n", "BASIC CHARACTERS
.       Any character (except \\n)
\\d      Digit [0-9]
\\D      Non-digit
\\w      Word char [a-zA-Z0-9_]
\\W      Non-word char
\\s      Whitespace
\\S      Non-whitespace
\\b      Word boundary
\\B      Non-boundary

QUANTIFIERS
*       0 or more (greedy)
+       1 or more (greedy)
?       0 or 1 (greedy)
*?      0 or more (lazy)
+?      1 or more (lazy)
{n}     Exactly n times
{n,m}   Between n and m times

ANCHORS
^       Line/string start
$       Line/string end
\\A      String start
\\Z      String end

GROUPS
(...)       Capturing group
(?:...)     Non-capturing group
(?P<n>...)  Named group n
(?=...)     Positive lookahead
(?!...)     Negative lookahead
(?<=...)    Positive lookbehind
(?<!...)    Negative lookbehind

CHARACTER CLASSES
[abc]   a, b or c
[^abc]  Not a, b or c
[a-z]   From a to z
[\\d\\w]  Digits and word chars

REPLACEMENT
\\1, \\2  Captured group by number
\\g<n>   Captured group by name n"),
    ("CJK (comuni)", "CJK (common)"),
    ("Campo di input del messaggio.
Puoi scrivere liberamente oppure usare i pulsanti sopra
per inserire automaticamente il codice come contesto.

Ctrl+Invio — invia il messaggio", "Message input field.
You can type freely or use the buttons above
to automatically insert code as context.

Ctrl+Enter — send the message"),
    ("Campo di ricerca. Inserisci il testo da cercare.
Puoi usare espressioni regolari se l'opzione è attiva.", "Search field. Enter the text to find.
Regular expressions are supported when the option is enabled."),
    ("Cancella cronologia", "Clear history"),
    ("Cancella tutta la cronologia della conversazione e riparte da zero.
L'AI non ricorderà i messaggi precedenti dopo questa azione.", "Clears the entire conversation history and starts fresh.
The AI will not remember previous messages after this action."),
    ("Capitolo", "Chapter"),
    ("Capitolo *", "Chapter *"),
    ("Caption tabella", "Table caption"),
    ("Carattere:", "Font:"),
    ("Carica macro...", "Load Macro..."),
    ("Carica su FTP", "Upload to FTP"),
    ("Caricamento documento…", "Loading document…"),
    ("Caricamento…", "Loading…"),
    ("Caricato solo il foglio attivo: «{sheet}».
Il supporto multi-foglio non è ancora disponibile.", "Only the active sheet was loaded: «{sheet}».
Multi-sheet support is not yet available."),
    ("Caricato solo il primo foglio: «{sheet}».
Il supporto multi-foglio non è ancora disponibile.", "Only the first sheet was loaded: «{sheet}».
Multi-sheet support is not yet available."),
    ("Cartella backup:", "Backup folder:"),
    ("Cartella in cui cercare i file", "Folder to search in"),
    ("Cartella in cui vengono salvate le copie create dal backup automatico.", "Folder where copies created by automatic backup are stored."),
    ("Cartella radice corrente", "Current root folder"),
    ("Cartella superiore", "Parent folder"),
    ("Centra", "Center"),
    ("Centra orizzontalmente", "Center horizontally"),
    ("Centro", "Center"),
    ("Cerca", "Search"),
    ("Cerca (es. 'arrow', 'euro', U+20AC)…", "Search (e.g. 'arrow', 'euro', U+20AC)…"),
    ("Cerca DOI", "Look up DOI"),
    ("Cerca PQ", "Search PQ"),
    ("Cerca anche nelle sottodirectory in modo ricorsivo", "Search recursively in subdirectories"),
    ("Cerca automaticamente mentre digiti (debounce 300 ms).
Disattiva per cercare solo con Invio / pulsante.", "Search automatically as you type (300 ms debounce).
Disable to search only on Enter / button click."),
    ("Cerca azione...", "Search action..."),
    ("Cerca circolare", "Wrap around"),
    ("Cerca comando…", "Search command…"),
    ("Cerca e Sostituisci nei documenti aperti", "Find  Replace in Open Documents"),
    ("Cerca e Sostituisci nella directory...", "Find  Replace in Directory..."),
    ("Cerca file aperto… (>comando  :riga  @simbolo)", "Search open file… (>command  :line  @symbol)"),
    ("Cerca il testo in tutti i documenti aperti", "Search the text in all open documents"),
    ("Cerca in più file in una directory.
Specifica la directory base, un pattern glob opzionale e le opzioni.", "Search across multiple files in a directory.
Specify a base directory, an optional glob pattern and the options."),
    ("Cerca in tutti i documenti aperti", "Find in All Open Documents"),
    ("Cerca in tutti i file che corrispondono al pattern glob nella directory specificata.", "Search all files matching the glob pattern in the specified directory."),
    ("Cerca nei file", "Search files"),
    ("Cerca nel documento (Ctrl+F)", "Find in document (Ctrl+F)"),
    ("Cerca precedente", "Find Previous"),
    ("Cerca ricorsivamente nelle sottodirectory.", "Search in subdirectories recursively."),
    ("Cerca solo nel testo attualmente selezionato nell'editor.", "Search only within the currently selected text in the editor."),
    ("Cerca solo parole intere (es: \"il\" non trova \"filo\")", "Match whole words only (e.g. \"the\" will not match \"there\")"),
    ("Cerca solo parole intere (word boundary).
Es: 'foo' non trova 'foobar' né 'barfoo', ma solo 'foo' come parola isolata.", "Search whole words only (word boundary).
Ex: 'foo' does not match 'foobar' or 'barfoo', only 'foo' as a standalone word."),
    ("Cerca su Wikipedia…", "Search on Wikipedia…"),
    ("Cerca successivo", "Find Next"),
    ("Cerca su…", "Search on…"),
    ("Cerca un argomento nel manuale…", "Search a topic in the manual…"),
    ("Cerca usando un'espressione regolare (regex Python)", "Search using a regular expression (Python regex)"),
    ("Cerca verso il basso (↓)", "Search forward (↓)"),
    ("Cerca verso l'alto (↑)", "Search backward (↑)"),
    ("Cerca...", "Find..."),
    ("Cerca:", "Find:"),
    ("Cerca: \"{query}\" — {total} occorrenz{suffix}  in {file_count} fil{file_suffix}", "Search: \"{query}\" — {total} occurrence{suffix}  in {file_count} file{file_suffix}"),
    ("Cerca…", "Search…"),
    ("Cerca… (>comandi  :riga  @simbolo)", "Search… (>commands  :line  @symbol)"),
    ("Checkout {branch}…", "Checking out {branch}…"),
    ("Chiave di citazione:", "Citation key:"),
    ("Chiave di riferimento:", "Reference key:"),
    ("Chiave label:", "Label key:"),
    ("Chiavi duplicate: {keys}", "Duplicate keys: {keys}"),
    ("Chiede all'AI di riscrivere il codice migliorando
leggibilità e struttura senza cambiare il comportamento.", "Asks the AI to rewrite the code improving
readability and structure without changing behavior."),
    ("Chiedi all'AI", "Ask AI"),
    ("Chiedi sul file corrente", "Ask about current file"),
    ("Chiedi sulla selezione", "Ask about selection"),
    ("Chiudere tutti i {count} file aperti?", "Close all {count} open files?"),
    ("Chiudi", "Close"),
    ("Chiudi (Esc)", "Close (Esc)"),
    ("Chiudi gli altri", "Close Others"),
    ("Chiudi il tab", "Close Tab"),
    ("Chiudi pannello", "Close Panel"),
    ("Chiudi tutto", "Close All"),
    ("ChkTeX automatico al salvataggio", "Automatic ChkTeX on save"),
    ("ChkTeX non disponibile: installa chktex per il linting automatico.", "ChkTeX is not available: install chktex for automatic linting."),
    ("ChkTeX: nessun avviso", "ChkTeX: no warnings"),
    ("ChkTeX: {count} avvisi ({errors} errori)", "ChkTeX: {count} warnings ({errors} errors)"),
    ("Ci sono modifiche non salvate al profilo corrente. Chiudere senza salvare?", "There are unsaved changes to the current profile. Close without saving?"),
    ("Cifra testo selezionato…", "Encrypt selected text…"),
    ("Cifra/Decifra", "Encrypt/Decrypt"),
    ("Cifratura", "Encrypt"),
    ("Cifratura AES-256-GCM, ChaCha20-Poly1305, AES-256/128-CBC, 3DES, DES, XOR e Caesar cipher sul testo selezionato.", "AES-256-GCM, ChaCha20-Poly1305, AES-256/128-CBC, 3DES, DES, XOR and Caesar cipher encryption on selected text."),
    ("Cirillico", "Cyrillic"),
    ("Cita / Bib", "Cite / Bib"),
    ("Citazione", "Blockquote"),
    ("Clona documento", "Clone Document"),
    ("Codice generato", "Generated Code"),
    ("Codice inline", "Inline code"),
    ("Codice sorgente su GitHub", "Source code on GitHub"),
    ("Codifica", "Encoding"),
    ("Codifica impostata a {encoding}.", "Encoding set to {encoding}."),
    ("Codifica predefinita", "Default encoding"),
    ("Codifica usata per i nuovi file e come scelta predefinita quando non ne viene rilevata una.", "Encoding used for new files and as the default when no encoding is detected."),
    ("Colonna (0 = disabilitata):", "Column (0 = disabled):"),
    ("Colonna:", "Column:"),
    ("Colonne", "Columns"),
    ("Colonne:", "Columns:"),
    ("Column editor…", "Column Editor…"),
    ("Comando", "Command"),
    ("Comando custom:", "Custom command:"),
    ("Comando da eseguire (es. make test, npm run build, pytest)", "Command to run (e.g. make test, npm run build, pytest)"),
    ("Comando per aprire il PDF in un visualizzatore esterno. Usa {PDF} come segnaposto per il percorso del file; lascia vuoto per il visualizzatore di sistema.", "Command to open the PDF in an external viewer. Use {PDF} as the file-path placeholder; leave empty to use the system viewer."),
    ("Comando personalizzato. {DIR} viene sostituito con la cartella del file corrente.
Esempio: xterm -e 'cd {DIR}; exec zsh'", "Custom command. {DIR} is replaced with the current file's folder.
Example: xterm -e 'cd {DIR}; exec zsh'"),
    ("Come vuoi aprire «{name}»?", "How do you want to open «{name}»?"),
    ("Commenta riga(e)", "Comment Line(s)"),
    ("Commenta/Decommenta riga", "Toggle Comment"),
    ("Commenti di revisione (changes)", "Review Comments (changes)"),
    ("Commit di {count} file in corso…", "Committing {count} files…"),
    ("Compila", "Compile"),
    ("Compila LaTeX nell'anteprima", "Compile LaTeX in preview"),
    ("Compila al salvataggio", "Build on Save"),
    ("Compila automaticamente al salvataggio", "Auto-build on file save"),
    ("Compila durante la modifica", "Build while editing"),
    ("Compila e mostra", "Build  View"),
    ("Compila quando cambiano file del progetto", "Build when project files change"),
    ("Compila/Esegui", "Build/Run"),
    ("Compilazione", "Build"),
    ("Compilazione LaTeX non riuscita:
{message}", "LaTeX compilation failed:
{message}"),
    ("Compilazione completata, ma il PDF non è stato trovato.", "Compilation finished, but the PDF was not found."),
    ("Completato con successo ({seconds}s).", "Completed successfully ({seconds}s)."),
    ("Comprimi tutto", "Collapse all"),
    ("Conferma chiusura di più file", "Confirm closing multiple files"),
    ("Conferma eliminazione", "Confirm deletion"),
    ("Conferma sostituzione globale", "Confirm replace all"),
    ("Conferma sostituzione in tutti i file", "Confirm replace in all files"),
    ("Configurazione profilo", "Profile configuration"),
    ("Confronta con file salvato", "Diff with saved file"),
    ("Confronta differenze", "Compare changes"),
    ("Confronta due testi con evidenziazione delle differenze e merge interattivo.", "Compare two texts with diff highlighting and interactive merge."),
    ("Confronta e unisci…", "Compare  Merge…"),
    ("Confronta file...", "Compare Files..."),
    ("Connessione a {host}…", "Connecting to {host}…"),
    ("Connessioni salvate", "Saved connections"),
    ("Connessioni salvate…", "Saved connections…"),
    ("Connetti", "Connect"),
    ("Conta le celle con valore numerico
Es: =COUNT(A1:A50)", "Count cells with numeric value
Ex: =COUNT(A1:A50)"),
    ("Conta righe", "Count rows"),
    ("Conteggio", "Count"),
    ("Conteggio parole", "Word Count"),
    ("Contesto", "Context"),
    ("Controlla aggiornamenti all'avvio", "Check for updates on startup"),
    ("Controlla aggiornamenti...", "Check for Updates..."),
    ("Controlla chiavi duplicate", "Check duplicate keys"),
    ("Controllo Ortografico", "Spell Check"),
    ("Controllo ortografico attivato", "Spell check enabled"),
    ("Controllo ortografico completato.", "Spell check complete."),
    ("Controllo ortografico disattivato", "Spell check disabled"),
    ("Controllo ortografico: {count} errori rimanenti.", "Spell check: {count} errors remaining."),
    ("Converte il foglio in tabella Markdown", "Convert sheet to Markdown table"),
    ("Converti automaticamente virgolette in tipografiche (“”), -- in — e ... in …", "Automatically convert quotes to typographic (“”), -- to — and ... to …"),
    ("Converti automaticamente virgolette in tipografiche, trattini doppi in em dash e tre punti in ellissi", "Auto-convert straight quotes to typographic, double hyphens to em dash and three dots to ellipsis"),
    ("Converti in tabella", "Convert to table"),
    ("Converti spazi in tab", "Convert Spaces to Tabs"),
    ("Converti tab in spazi", "Convert Tabs to Spaces"),
    ("Converti testo", "Convert text"),
    ("Converti testo…", "Convert Text…"),
    ("Convertitore numeri", "Number Converter"),
    ("Convertitore numeri...", "Number Converter..."),
    ("Copia", "Copy"),
    ("Copia A ➔ B", "Copy A ➔ B"),
    ("Copia B ➔ A", "Copy B ➔ A"),
    ("Copia nome", "Copy name"),
    ("Copia nome file", "Copy File Name"),
    ("Copia nome tabella", "Copy table name"),
    ("Copia pattern", "Copy pattern"),
    ("Copia percorso", "Copy path"),
    ("Copia percorso file", "Copy File Path"),
    ("Correggi bug", "Fix Bug"),
    ("Corsivo", "Italic"),
    ("Costo stimato per 1 milione di token in input e output.
Il costo effettivo dipende dalla lunghezza della conversazione.", "Estimated cost per 1 million input and output tokens.
Actual cost depends on conversation length."),
    ("Crea backup al salvataggio (.bak)", "Create backup on save (.bak)"),
    ("Crea backup prima del salvataggio", "Create backup before saving"),
    ("Crea grafico", "Create chart"),
    ("Crea periodicamente copie di backup con timestamp nella cartella specificata.
Le copie vengono nominate con data e ora per poter tornare a versioni precedenti.", "Periodically creates timestamped backup copies in the specified folder.
Copies are named with date and time so you can roll back to earlier versions."),
    ("Crea prima un gruppo con il pulsante '+Gruppo'.", "First create a group with the '+Group' button."),
    ("Crea un grafico dalla selezione corrente", "Create a chart from the current selection"),
    ("Creato:", "Created:"),
    ("Creazione branch {branch}…", "Creating branch {branch}…"),
    ("Creazione fallita:
{error}", "Folder creation failed:
{error}"),
    ("Creazione file fallita:
{error}", "File creation failed:
{error}"),
    ("Creazione wrapper Draft fallita: {error}", "Draft wrapper creation failed: {error}"),
    ("Cronologia", "History"),
    ("Cronologia appunti", "Clipboard History"),
    ("Cronologia appunti: mantiene gli ultimi 50 testi copiati con anteprima, ricerca e incolla rapido nell'editor.", "Clipboard history: keeps the last 50 copied texts with preview, search and quick paste into the editor."),
    ("Cronologia della conversazione con l'AI.", "Conversation history with the AI."),
    ("Da quale tema:", "From which theme:"),
    ("Data", "Date"),
    ("Decifra testo selezionato…", "Decrypt selected text…"),
    ("Decifratura", "Decrypt"),
    ("Decifratura fallita:
{error}

Verifica password e algoritmo.", "Decryption failed:
{error}

Check password and algorithm."),
    ("Decimale", "Decimal"),
    ("Decimale:", "Decimal:"),
    ("Decommenta riga(e)", "Uncomment Line(s)"),
    ("Descrivi la modifica (obbligatorio)…", "Describe the change (required)…"),
    ("Destra", "Right"),
    ("Destra:", "Right:"),
    ("Dettagli connessione", "Connection details"),
    ("Deviazione standard", "Standard deviation"),
    ("Diacritici", "Diacritics"),
    ("Diagnostica", "Diagnostics"),
    ("Didascalia (opzionale)", "Caption (optional)"),
    ("Didascalia breve (per il sommario figure)", "Short caption (for list of figures)"),
    ("Didascalia:", "Caption:"),
    ("Differenze", "Differences"),
    ("Dimensione", "Size"),
    ("Dimensione del carattere dell'editor in punti.", "Editor font size in points."),
    ("Dimensione font", "Font Size"),
    ("Dimensione tab", "Tab size"),
    ("Dimensione tab:", "Tab size:"),
    ("Dimensione testo", "Text size"),
    ("Dimensione:", "Size:"),
    ("Diminuisci indentazione", "Decrease Indent"),
    ("Directory aggiuntive contenenti file .cwl per il completamento LaTeX. Separa più percorsi con il separatore del sistema.", "Additional directories containing .cwl files for LaTeX completion. Separate multiple paths with the system path separator."),
    ("Directory base da cui partire con la ricerca.
Usa il pulsante … per sfogliare.", "Base directory to start the search from.
Use the … button to browse."),
    ("Directory di lavoro", "Working directory"),
    ("Directory padre", "Parent directory"),
    ("Directory remota:", "Remote directory:"),
    ("Disabilita", "Disable"),
    ("Disabilitata", "Disabled"),
    ("Disconnesso", "Disconnected"),
    ("Disconnetti", "Disconnect"),
    ("Disinstalla", "Uninstall"),
    ("Distingui maiuscole/minuscole", "Case sensitive"),
    ("Dividi l'editor trascinando i file sui bordi", "Split the editor by dragging files to the edges"),
    ("Dividi vista (sinistra/destra)", "Split View (Left/Right)"),
    ("Dividi vista (sopra/sotto)", "Split View (Top/Bottom)"),
    ("Dizionari API per linguaggio", "Language API dictionaries"),
    ("Documento", "Document"),
    ("Documento / Riga", "Document / Line"),
    ("Dominio/Workgroup:", "Domain/Workgroup:"),
    ("Doppio clic per incollare nell'editor", "Double-click to paste into editor"),
    ("Doppio clic su una cella per modificarla: verrà generato e applicato un UPDATE.", "Double-click a cell to edit it: an UPDATE will be generated and applied."),
    ("Download Jodit fallito:
{exc}

Controlla la connessione internet.", "Jodit download failed:
{exc}

Check your internet connection."),
    ("Download editor Jodit in corso…", "Downloading Jodit editor…"),
    ("Download fallito:
{error}", "Download failed:
{error}"),
    ("Download {path}…", "Downloading {path}…"),
    ("Driver mancante", "Missing driver"),
    ("Ebraico", "Hebrew"),
    ("Editor Rich Text", "Rich Text Editor"),
    ("Editor scorciatoie...", "Keyboard Shortcuts Editor..."),
    ("Editor tema non disponibile in questa versione.", "Theme editor not available in this version."),
    ("Elaborazione documento rich text…", "Processing rich text document…"),
    ("Elenco dei comandi...", "Command list..."),
    ("Elenco {path}…", "Listing {path}…"),
    ("Elimina", "Delete"),
    ("Elimina colonna", "Delete column"),
    ("Elimina i file ausiliari del progetto corrente", "Delete the auxiliary files of the current project"),
    ("Elimina le righe selezionate", "Delete selected rows"),
    ("Elimina profilo", "Delete profile"),
    ("Elimina riga", "Delete row"),
    ("Elimina sessione", "Delete session"),
    ("Eliminare definitivamente \"{name}\"?", "Permanently delete \"{name}\"?"),
    ("Eliminare il profilo «{name}»?", "Delete profile «{name}»?"),
    ("Eliminare la connessione \"{name}\"?", "Delete connection \"{name}\"?"),
    ("Eliminare la sessione '{name}'?", "Delete session '{name}'?"),
    ("Eliminare «{name}» dal server?", "Delete «{name}» from the server?"),
    ("Eliminazione fallita:
{error}", "Delete failed:
{error}"),
    ("Emoji comuni", "Common emoji"),
    ("Emoji viso/persone", "Face/people emoji"),
    ("Encoding e fine riga", "Encoding and line ending"),
    ("Encoding predefinito:", "Default encoding:"),
    ("Entità", "Entity"),
    ("Errore", "Error"),
    ("Errore caricamento foglio", "Sheet load error"),
    ("Errore caricamento plugin \"{name}\":
{error}", "Error loading plugin \"{name}\":
{error}"),
    ("Errore cifratura", "Encryption error"),
    ("Errore connessione", "Connection error"),
    ("Errore decifratura", "Decryption error"),
    ("Errore di connessione:
{error}", "Connection error:
{error}"),
    ("Errore di lettura: {error}", "Read error: {error}"),
    ("Errore download", "Download error"),
    ("Errore export", "Export error"),
    ("Errore lettura directory", "Directory read error"),
    ("Errore lettura file: {error}", "File read error: {error}"),
    ("Errore nel salvare {path}: {error}", "Error saving {path}: {error}"),
    ("Errore precedente", "Previous error"),
    ("Errore salvataggio", "Save error"),
    ("Errore scrittura file: {error}", "File write error: {error}"),
    ("Errore sincronizzazione: {error}", "Sync error: {error}"),
    ("Errore sostituzione: {error}", "Replacement error: {error}"),
    ("Errore successivo", "Next error"),
    ("Errore:", "Error:"),
    ("Errore: {error}", "Error: {error}"),
    ("Errori", "Errors"),
    ("Errori di compilazione", "Build Errors"),
    ("Errori rimanenti: {count}", "Remaining errors: {count}"),
    ("Errori unificati (LSP + Build)", "Unified Errors (LSP + Build)"),
    ("Es. «Mostra i 10 clienti con più ordini nell'ultimo mese»", "E.g. «Show the 10 customers with most orders in the last month»"),
    ("Esadecimale", "Hexadecimal"),
    ("Esadecimale:", "Hexadecimal:"),
    ("Esci", "Quit"),
    ("Esci senza distrazioni", "Exit Distraction-Free"),
    ("Esecuzione…", "Running…"),
    ("Esegue automaticamente makeindex, makeglossaries e nomencl durante Build", "Automatically run makeindex, makeglossaries and nomencl during Build"),
    ("Esegui", "Run"),
    ("Esegui (F5)", "Run (F5)"),
    ("Esegui automaticamente i tool ausiliari LaTeX", "Run LaTeX auxiliary tools automatically"),
    ("Esegui automaticamente il build al salvataggio del file", "Automatically run build command when saving a file"),
    ("Esegui il build LaTeX dopo una breve pausa nella digitazione", "Run the LaTeX build after a short pause while typing"),
    ("Esegui macro", "Play Macro"),
    ("Esegui macro N volte", "Run Macro N Times"),
    ("Esegui macro N volte...", "Run Macro N Times..."),
    ("Esegui prima una ricerca.", "Run a search first."),
    ("Esegui una ricerca nel documento aperto nell'editor corrente.
I risultati trovati vengono elencati nell'albero qui sotto.
Puoi scegliere la modalità: testo normale, espressione regolare (.*) o SQL LIKE (%LIKE%).
Premere Invio o il pulsante 'Cerca' per avviare la ricerca.", "Search the currently open document in the editor.
Results are listed in the tree below.
Choose the mode: plain text, regular expression (.*) or SQL LIKE (%LIKE%).
Press Enter or the 'Search' button to start."),
    ("Esporta PDF", "Export PDF"),
    ("Esporta anteprima come HTML...", "Export Preview as HTML..."),
    ("Esporta come HTML", "Export as HTML"),
    ("Esporta come PDF", "Export as PDF"),
    ("Esporta come PDF Formattato", "Export as Formatted PDF"),
    ("Esporta come…", "Export as…"),
    ("Esporta il foglio corrente come PDF", "Export current sheet as PDF"),
    ("Esporta il tema selezionato in un file JSON riutilizzabile.", "Exports the selected theme to a reusable JSON file."),
    ("Esporta risultati", "Export results"),
    ("Esporta tabella…", "Export table…"),
    ("Esporta tema JSON...", "Export JSON theme..."),
    ("Esportate {n} righe", "Exported {n} rows"),
    ("Esportazione PDF fallita.", "PDF export failed."),
    ("Esportazione come testo semplice, la formattazione andrà persa. Continuare?", "Export as plain text, formatting will be lost. Continue?"),
    ("Esportazione completata: {path}", "Export completed: {path}"),
    ("Espressione regolare", "Regular expression"),
    ("Espressione regolare (Python re):
  .       qualsiasi carattere
  \\d      cifra  |  \\w  parola  |  \\s  spazio
  *       0 o più  |  +  1 o più  |  ?  0 o 1
  ^       inizio riga  |  $  fine riga
  [abc]   classe caratteri  |  [^abc]  negazione
  (...)   gruppo  |  (?:...)  gruppo non catturante
  \\1      riferimento al gruppo 1
  a|b     alternativa (a oppure b)
  \\b      confine di parola

Nel campo Sostituisci: \\1 \\2 ... per i gruppi catturati", "Regular expression (Python re):
  .       any character
  \\d      digit  |  \\w  word char  |  \\s  space
  *       0 or more  |  +  1 or more  |  ?  0 or 1
  ^       line start  |  $  line end
  [abc]   character class  |  [^abc]  negation
  (...)   group  |  (?:...)  non-capturing group
  \\1      back-reference to group 1
  a|b     alternation (a or b)
  \\b      word boundary

In Replace field: \\1 \\2 ... for captured groups"),
    ("Espressione regolare non valida:
{error}", "Invalid regular expression:
{error}"),
    ("Espressione regolare per catturare errori dall'output del compilatore. Usa gruppi di cattura: il primo gruppo () deve essere il percorso del file, il secondo il numero di riga. Es: File \"([^\"]+)\", line (\\d+)", "Regular expression to capture errors from compiler output. Use capture groups: first group () must be the file path, second the line number. E.g.: File \"([^\"]+)\", line (\\d+)"),
    ("Estendi a coprire due colonne (figure*)", "Span two columns (figure*)"),
    ("Estensioni file:", "File extensions:"),
    ("Etichetta (\\label):", "Label (\\label):"),
    ("Evidenzia in {color} (Ctrl+{num})", "Highlight in {color} (Ctrl+{num})"),
    ("Evidenzia tutte le occorrenze nel documento", "Highlight all occurrences in the document"),
    ("Evidenziazione automatica parola", "Smart Highlight Word"),
    ("F5 = esegui  |  Ctrl+Enter = esegui selezione", "F5 = run  |  Ctrl+Enter = run selection"),
    ("Fallito", "Failed"),
    ("Famiglia di caratteri usata nell'editor. Puoi scegliere un font a larghezza fissa o inserire il nome di un font installato.", "Font family used in the editor. Choose a fixed-width font or enter the name of an installed font."),
    ("Famiglia:", "Family:"),
    ("Ferma", "Stop"),
    ("Ferma registrazione", "Stop Recording"),
    ("File", "Files"),
    ("File / Riga", "File / Line"),
    ("File BibTeX formattato.", "BibTeX file formatted."),
    ("File BibTeX ordinato.", "BibTeX file sorted."),
    ("File da includere:", "Files to include:"),
    ("File di stile Draft non trovato: {path}", "Draft style file not found: {path}"),
    ("File immagine:", "Image file:"),
    ("File non trovato: {path}", "File not found: {path}"),
    ("File ricaricato dal disco.", "File reloaded from disk."),
    ("Filtra chiavi…", "Filter keys…"),
    ("Filtra funzioni…", "Filter functions…"),
    ("Filtra live i risultati già presenti nell'albero, senza eseguire una nuova ricerca.
È un filtro secondario: mostra solo le righe che corrispondono al testo inserito.
Support modalità grep (AND/NOT), regexp Python e SQL LIKE.", "Live-filter the results already shown in the tree, without running a new search.
This is a secondary filter: shows only lines matching the entered text.
Supports grep (AND/NOT), Python regexp, and SQL LIKE modes."),
    ("Filtra usando espressione regolare (regex)", "Filter using regular expression (regex)"),
    ("Filtra:", "Filter:"),
    ("Filtra…", "Filter…"),
    ("Filtro file (es: *.py;*.txt). Separa più pattern con punto e virgola.", "File filter (e.g. *.py;*.txt). Separate multiple patterns with a semicolon."),
    ("Filtro file:", "File filter:"),
    ("Filtro rapido sui risultati già trovati (live, mentre digiti).

Modalità grep (default):
  Parole separate da spazio = AND (tutte devono essere presenti)
  -parola o !parola = NOT (esclude le righe con quella parola)
  Es: 'error -warning' → righe con 'error' ma senza 'warning'
  Es: 'foo bar' → righe che contengono sia 'foo' che 'bar'

Modalità .* (regexp Python):
  Usa espressioni regolari Python standard
  Es: '^def ' trova righe che iniziano con 'def '

Modalità %LIKE% (SQL LIKE):
  % = qualsiasi sequenza, _ = un carattere
  Es: '%Error%' trova tutto ciò che contiene 'Error'", "Quick filter on results already found (live, as you type).

grep mode (default):
  Space-separated words = AND (all must be present)
  -word or !word = NOT (excludes lines with that word)
  Ex: 'error -warning' → lines with 'error' but without 'warning'
  Ex: 'foo bar' → lines containing both 'foo' and 'bar'

.* mode (Python regexp):
  Use standard Python regular expressions
  Ex: '^def ' finds lines starting with 'def '

%LIKE% mode (SQL LIKE):
  % = any sequence, _ = one character
  Ex: '%Error%' finds everything containing 'Error'"),
    ("Fine", "End"),
    ("Fine ambiente", "End environment"),
    ("Fine riga", "Line Ending"),
    ("Fine riga predefinita", "Default line ending"),
    ("Fine riga predefinita:", "Default line ending:"),
    ("Fine riga usata per i nuovi file: LF per Unix, CRLF per Windows, CR per sistemi legacy.", "Line ending used for new files: LF for Unix, CRLF for Windows, CR for legacy systems."),
    ("Finestre", "Windows"),
    ("Fissa", "Pin"),
    ("Fissa questo file per mantenerlo nella lista dei file recenti", "Pin this file to keep it in the recent files list"),
    ("Focus paragrafo", "Paragraph focus"),
    ("Focus paragrafo corrente (attenua il resto)", "Paragraph focus (dim the rest)"),
    ("Foglio di calcolo", "Spreadsheet"),
    ("Formato", "Format"),
    ("Formato:", "Format:"),
    ("Formato: CHIAVE=valore, una per riga. Riga vuota = ignora.", "Format: KEY=value, one per line. Empty line = ignore."),
    ("Formatta", "Format"),
    ("Formatta Testo", "Format Text"),
    ("Formatta documento", "Format Document"),
    ("Formatta documento (LSP)", "Format Document (LSP)"),
    ("Formatta file .bib", "Format .bib file"),
    ("Formatta selezione", "Format Selection"),
    ("Formula LaTeX:", "LaTeX Formula:"),
    ("Formula matematica", "Math Formula"),
    ("Forza questo profilo come attivo per il file corrente,
indipendentemente dall'estensione.", "Force this profile as active for the current file,
regardless of its extension."),
    ("Frasi per paragrafo:", "Sentences per paragraph:"),
    ("Frecce", "Arrows"),
    ("Frequenza parole...", "Word Frequency..."),
    ("Genera", "Generate"),
    ("Genera DROP TABLE", "Generate DROP TABLE"),
    ("Genera INSERT", "Generate INSERT"),
    ("Genera PDF", "Generate PDF"),
    ("Genera chiave", "Generate Key"),
    ("Genera chiave da autore + anno (es. Einstein1905)", "Generate key from author + year (e.g. Einstein1905)"),
    ("Genera codice formula", "Generate formula code"),
    ("Genera codice tabella", "Generate table code"),
    ("Genera testo segnaposto (Lorem Ipsum)…", "Insert Placeholder Text (Lorem Ipsum)…"),
    ("Genera una docstring professionale (parametri, return,
esempi) per la funzione o classe selezionata.", "Generates a professional docstring (parameters, return,
examples) for the selected function or class."),
    ("Generatore testo segnaposto", "Placeholder text generator"),
    ("Generazione…", "Generating…"),
    ("Gestione driver", "Driver manager"),
    ("Gestione driver…", "Manage drivers…"),
    ("Gestione plugin...", "Plugin Manager..."),
    ("Gestione progetti", "Project Manager"),
    ("Gestione sessioni", "Session manager"),
    ("Gestione sessioni...", "Session Manager..."),
    ("Git Blame inline (autore per riga)", "Git Blame Inline (author per line)"),
    ("Giù", "Down"),
    ("Giù:", "Bottom:"),
    ("Gli appunti non contengono testo.", "Clipboard contains no text."),
    ("Grassetto", "Bold"),
    ("Greco e Copto", "Greek and Coptic"),
    ("Gruppi regex errori", "Error Regex Groups"),
    ("Gruppo file:", "File group:"),
    ("Gruppo riga:", "Line group:"),
    ("Hex MAIUSC:", "Hex UPPER:"),
    ("Hex minusc:", "Hex lower:"),
    ("Hook pre/post build", "Pre/Post Build Hooks"),
    ("I buffer sono identici.", "Buffers are identical."),
    ("I gruppi di cattura devono corrispondere a file e numero di riga.", "Capture groups must match file path and line number."),
    ("I risultati appariranno qui dopo l'esecuzione della query.", "Results will appear here after executing a query."),
    ("IPA / Fonetica", "IPA / Phonetics"),
    ("Ignora", "Ignore"),
    ("Ignora maiuscole (i)", "Ignore case (i)"),
    ("Ignora spazi", "Ignore whitespace"),
    ("Il PDF sembra vuoto o non creato:
{path}", "PDF seems empty or not created:
{path}"),
    ("Il cambio lingua sarà applicato al riavvio dell'applicazione.", "Language changes take effect after restarting the application."),
    ("Il cestino non è disponibile. L'elemento selezionato sarà eliminato definitivamente.", "Trash is unavailable. This permanently deletes the selected item."),
    ("Il documento non è stato modificato.", "The document was not modified."),
    ("Il file \"{name}\" ha modifiche non salvate.
Salvare prima di chiudere?", "File \"{name}\" has unsaved changes.
Save before closing?"),
    ("Il file \"{name}\" è stato eliminato dal disco. Cosa vuoi fare?", "File \"{name}\" was deleted from disk. What do you want to do?"),
    ("Il file \"{name}\" è stato modificato da un altro programma. Cosa vuoi fare?", "File \"{name}\" was modified by another program. What do you want to do?"),
    ("Il file \"{name}\" è stato modificato esternamente.
Ricaricare?", "File \"{name}\" was modified externally.
Reload?"),
    ("Il file '{name}' esiste già.", "File '{name}' already exists."),
    ("Il file PDF sembra vuoto o non è stato creato:
{path}", "The PDF file appears empty or was not created:
{path}"),
    ("Il file contiene {count} fogli.
Scegli il foglio da aprire:", "The file contains {count} sheets.
Choose the sheet to open:"),
    ("Il file corrente non è stato aperto tramite FTP Browser.", "The current file was not opened via FTP Browser."),
    ("Il file non è ancora salvato localmente.", "The file has not been saved locally yet."),
    ("Il file {name} è stato modificato. Salvarlo?", "File {name} has been modified. Save?"),
    ("Il file è in modalità sola lettura.", "File is in read-only mode."),
    ("Il foglio '{name}' ha modifiche non salvate.
Salvare prima di chiudere?", "Sheet '{name}' has unsaved changes.
Save before closing?"),
    ("Il formatter ha segnalato un errore:

{err}", "The formatter reported an error:

{err}"),
    ("Il profilo «{name}» è built-in e non può essere eliminato.", "Profile «{name}» is built-in and cannot be deleted."),
    ("Il progetto ha modifiche non salvate. Salvare?", "The project has unsaved changes. Save?"),
    ("Immagine", "Image"),
    ("Immagini (*.png *.jpg *.jpeg *.gif *.svg *.webp);;Tutti i file (*)", "Images (*.png *.jpg *.jpeg *.gif *.svg *.webp);;All files (*)"),
    ("Immagini (*.png *.jpg *.jpeg *.pdf *.eps *.svg *.gif);;Tutti i file (*)", "Images (*.png *.jpg *.jpeg *.pdf *.eps *.svg *.gif);;All files (*)"),
    ("Immagini PNG (*.png);;JPEG (*.jpg *.jpeg);;Tutti i file (*)", "PNG Images (*.png);;JPEG (*.jpg *.jpeg);;All files (*)"),
    ("Importa", "Import"),
    ("Importa colori", "Import colors"),
    ("Importa colori da...", "Import colors from..."),
    ("Importa tema JSON...", "Import JSON theme..."),
    ("Importa un tema da un file JSON e lo aggiunge ai temi disponibili.", "Imports a theme from a JSON file and adds it to the available themes."),
    ("Importa: {name}", "Import: {name}"),
    ("Impossibile aprire il file:
{error}", "Cannot open file:
{error}"),
    ("Impossibile aprire il file:
{err}", "Cannot open file:
{err}"),
    ("Impossibile aprire il progetto:
{error}", "Cannot open project:
{error}"),
    ("Impossibile aprire il terminale: {error}", "Cannot open terminal: {error}"),
    ("Impossibile avviare i giochi:", "Failed to launch games:"),
    ("Impossibile caricare la sessione '{name}'.", "Unable to load session '{name}'."),
    ("Impossibile controllare gli aggiornamenti al momento.
Verifica la tua connessione o riprova più tardi.

Dettaglio: {error}", "Unable to check for updates at this time.
Please check your connection or try again later.

Details: {error}"),
    ("Impossibile esportare il tema.", "Could not export theme."),
    ("Impossibile importare il tema.", "Could not import theme."),
    ("Impossibile leggere il file:
{path}

Errore: {error}", "Cannot read file:
{path}

Error: {error}"),
    ("Impossibile montare la share:

{error}

Suggerimenti:
• Linux: sudo apt install cifs-utils
• Verifica host, share, credenziali e firewall (porta 445)", "Unable to mount the share:

{error}

Hints:
• Linux: sudo apt install cifs-utils
• Check host, share, credentials and firewall (port 445)"),
    ("Impossibile ricaricare: {error}", "Cannot reload: {error}"),
    ("Impossibile rilevare la codifica del file. Verrà usato UTF-8.", "Cannot detect file encoding. UTF-8 will be used."),
    ("Impossibile salvare il file:
{path}

Errore: {error}", "Cannot save file:
{path}

Error: {error}"),
    ("Impossibile salvare l'immagine in: {path}", "Cannot save image to: {path}"),
    ("Impossibile salvare la sessione.", "Unable to save the session."),
    ("Impossibile salvare:
{error}", "Cannot save:
{error}"),
    ("Impossibile spostare la sezione.", "Cannot shift the section."),
    ("Imposta cartella di confronto", "Set comparison folder"),
    ("Imposta codifica", "Set Encoding"),
    ("Imposta come attivo", "Set as active"),
    ("Imposta come cartella radice", "Set as root folder"),
    ("Imposta fine riga", "Set Line Ending"),
    ("Imposta tipo di file", "Set File Type"),
    ("Impostazioni Ricerca Web", "Web Search Settings"),
    ("Impostazioni Ricerca Web…", "Web Search Settings…"),
    ("Impostazioni pagina", "Page Setup"),
    ("Include nel completamento le parole presenti negli altri documenti aperti.", "Includes words found in the other open documents in completion suggestions."),
    ("Includi file e directory nascosti (che iniziano con .).", "Include hidden files and directories (starting with .)."),
    ("Includi riga di intestazione", "Include header row"),
    ("Incolla", "Paste"),
    ("Incolla dagli appunti", "Paste from clipboard"),
    ("Incolla immagine in LaTeX…", "Paste image as LaTeX…"),
    ("Incolla qui il testo su cui testare la regex...", "Paste here the text to test the regex against..."),
    ("Indentazione", "Indentation"),
    ("Indentazione intelligente", "Smart Indent"),
    ("Indietro", "Backward"),
    ("Informazioni di sistema", "System Information"),
    ("Informazioni su NotePadPQ...", "About NotePadPQ..."),
    ("Informazioni su Qt...", "About Qt..."),
    ("Ingrandisci", "Zoom In"),
    ("Inizio", "Start"),
    ("Inizio ambiente", "Begin environment"),
    ("Inserire il nome della share SMB.", "Please enter the SMB share name."),
    ("Inserire l'host.", "Please enter the host."),
    ("Inserire una password.", "Please enter a password."),
    ("Inserisce caratteri di tabulazione per i rientri invece di spazi. Disattivalo per usare spazi secondo le convenzioni del progetto.", "Uses tab characters for indentation instead of spaces. Disable it to use spaces according to the project conventions."),
    ("Inserisce l'intero file aperto come contesto nel campo di input,
poi sposta il cursore alla fine così puoi scrivere la domanda.

Usa questo pulsante quando vuoi chiedere qualcosa sul file corrente,
ad esempio: «Spiega questa funzione» o «Ci sono bug qui?»", "Inserts the entire open file as context in the input field,
then moves the cursor to the end so you can write your question.

Use this button when you want to ask something about the current file,
for example: «Explain this function» or «Are there bugs here?»"),
    ("Inserisce solo il testo selezionato nell'editor come contesto.
Se non c'è nulla di selezionato, usa tutto il file.

Seleziona una funzione o un blocco, poi clicca qui
e scrivi la domanda specifica su quel frammento.", "Inserts only the selected text from the editor as context.
If nothing is selected, uses the entire file.

Select a function or block, then click here
and write the specific question about that fragment."),
    ("Inserisci", "Insert"),
    ("Inserisci \\bibliography{…}", "Insert \\bibliography{…}"),
    ("Inserisci colonna a destra", "Insert column right"),
    ("Inserisci colonna a sinistra", "Insert column left"),
    ("Inserisci colore:", "Enter color:"),
    ("Inserisci data/ora", "Insert Date/Time"),
    ("Inserisci file…", "Insert file…"),
    ("Inserisci funzione…
Mostra l'elenco delle funzioni disponibili", "Insert function…
Shows the list of available functions"),
    ("Inserisci il testo da cercare nel documento aperto nell'editor corrente.

In modalità TEXT la ricerca è intelligente (AND/NOT):
  jira prob        → righe con ENTRAMBE le parole (AND)
  jira -prob       → righe con 'jira' ma NON 'prob' (-parola o !parola = NOT)
  java error null  → righe con tutte e 3 le parole

Nota: usa .* per cercare letterali come '-v' o '!important'

Altre modalità (menu a discesa):
• .* — espressione regolare Python (es: \\bfoo\\b, [A-Z]+, foo.*bar)
• %LIKE% — sintassi SQL LIKE (% = qualsiasi sequenza, _ = un carattere; es: %foo%)

Opzioni:
• Aa — distingue maiuscole/minuscole
• \\b — solo parole intere

Premere Invio o il pulsante 'Cerca' per avviare.", "Enter the text to search in the currently open document.

In TEXT mode the search is smart (AND/NOT):
  jira prob        → lines with BOTH words (AND)
  jira -prob       → lines with 'jira' but NOT 'prob' (-word or !word = NOT)
  java error null  → lines containing all 3 words

Note: switch to .* mode to search for literals like '-v' or '!important'

Other modes (dropdown):
• .* — Python regular expression (e.g. \\bfoo\\b, [A-Z]+, foo.*bar)
• %LIKE% — SQL LIKE syntax (% = any sequence, _ = one character; e.g. %foo%)

Options:
• Aa — case-sensitive
• \\b — whole word only

Press Enter or the 'Search' button to start."),
    ("Inserisci il testo sostitutivo nel campo qui sopra.", "Enter the replacement text in the field above."),
    ("Inserisci immagine", "Insert image"),
    ("Inserisci in un ambiente figure", "Insert in a figure environment"),
    ("Inserisci link", "Insert link"),
    ("Inserisci nel documento", "Insert in document"),
    ("Inserisci nell'editor", "Insert in Editor"),
    ("Inserisci nome e URL. Usa {query} come segnaposto per la parola cercata.
Esempio: https://example.com/search?q={query}", "Enter name and URL. Use {query} as a placeholder for the searched word.
Example: https://example.com/search?q={query}"),
    ("Inserisci numeri incrementali", "Insert Incremental Numbers"),
    ("Inserisci prima un percorso di directory.", "Enter a directory path first."),
    ("Inserisci riferimento all'etichetta precedente", "Insert Reference to Previous Label"),
    ("Inserisci riferimento all'etichetta successiva", "Insert Reference to Next Label"),
    ("Inserisci riga sopra", "Insert row above"),
    ("Inserisci riga sotto", "Insert row below"),
    ("Inserisci tabella…", "Insert table…"),
    ("Inserisci un DOI (es. 10.1000/xyz) per caricare
automaticamente i dati bibliografici da Crossref.", "Enter a DOI (e.g. 10.1000/xyz) to automatically
fetch bibliographic data from Crossref."),
    ("Inserisci un nome per la connessione.", "Enter a name for the connection."),
    ("Inserisci un numero di riga", "Enter a line number"),
    ("Inserisci wikilink Markdown", "Insert Markdown wikilink"),
    ("Inserisci/aggiorna indice Markdown", "Insert/update Markdown table of contents"),
    ("Inserisci/includi File", "Insert/Include File"),
    ("Installa", "Install"),
    ("Installa driver selezionato", "Install selected driver"),
    ("Installa htmldocx o python-docx per salvare in DOCX:
pip install htmldocx", "Install htmldocx or python-docx to save as DOCX:
pip install htmldocx"),
    ("Intera pagina", "Full page"),
    ("Intero documento", "Entire document"),
    ("Interrompi", "Stop"),
    ("Interrotto", "Interrupted"),
    ("Interrotto dall'utente.", "Stopped by user."),
    ("Interruzione riga", "Insert Line Break"),
    ("Intervallo in minuti tra un backup automatico e il successivo.
Valori bassi aumentano la protezione ma producono più file.", "Interval in minutes between automatic backups.
Lower values increase protection but produce more files."),
    ("Intervallo:", "Interval:"),
    ("Intestazione", "Heading"),
    ("Intestazione (header)", "Header"),
    ("Intestazione 1", "Heading 1"),
    ("Intestazione 2", "Heading 2"),
    ("Intestazione 3", "Heading 3"),
    ("Invia", "Send"),
    ("Invia all'AI", "Send to AI"),
    ("Invia il codice selezionato (o il file) con la richiesta
di spiegarlo in modo chiaro e dettagliato.", "Sends the selected code (or the file) with a request
to explain it clearly and in detail."),
    ("Invia il log di compilazione all'AI per analisi", "Send compilation log to AI for analysis"),
    ("Invia il messaggio all'AI e attendi la risposta.
Scorciatoia: Ctrl+Invio dal campo di input.", "Send the message to the AI and wait for the response.
Shortcut: Ctrl+Enter from the input field."),
    ("Istruzione:", "Instruction:"),
    ("Italiano", "English"),
    ("Jodit non disponibile. Usa Plugin → Editor Rich Text → Scarica dipendenze.", "Jodit not available. Use Plugin → Rich Text Editor → Download dependencies."),
    ("Jodit scaricato con successo.", "Jodit downloaded successfully."),
    ("Jodit è già disponibile.", "Jodit is already available."),
    ("L  —  sinistra adattiva  [tabulary]", "L  —  adaptive left  [tabulary]"),
    ("L'UPDATE avrebbe modificato {n} righe (atteso 1); annullato.", "The UPDATE would have changed {n} rows (expected 1); aborted."),
    ("LSP (Language Server Protocol, se installato)", "LSP (Language Server Protocol, if installed)"),
    ("La cartella '{name}' esiste già.", "Folder '{name}' already exists."),
    ("La cartella non è un repository Git.
Vuoi inizializzarne uno qui?

{folder}", "This folder is not a Git repository.
Initialize one here?

{folder}"),
    ("La ricerca distingue maiuscole e minuscole (es: \"Ciao\" ≠ \"ciao\")", "Case-sensitive search (e.g. \"Hello\" ≠ \"hello\")"),
    ("La ricerca nei documenti aperti distingue maiuscole e minuscole", "Case-sensitive search across all open documents"),
    ("La ricerca nei file distingue maiuscole e minuscole", "Case-sensitive search in files"),
    ("La selezione non è stata modificata.", "The selection was not modified."),
    ("La share  \\\\{host}\\{share}  non risulta montata.

Vuoi montarla ora con le credenziali del profilo?
  Utente: {domain}\\{user}
  Host:   {host}", "The share  \\\\{host}\\{share}  is not mounted.

Do you want to mount it now using the profile credentials?
  User: {domain}\\{user}
  Host: {host}"),
    ("La share è già accessibile in:
{path}

Puoi aprire i file direttamente da quel percorso.", "The share is already accessible at:
{path}

You can open files directly from that location."),
    ("LaTeX — elementi visibili", "LaTeX — visible items"),
    ("Larghezza indentazione", "Indent Width"),
    ("Larghezza pagina", "Page width"),
    ("Larghezza tab:", "Tab width:"),
    ("Larghezza:", "Width:"),
    ("Latino base", "Basic Latin"),
    ("Latino esteso-A", "Latin Extended-A"),
    ("Latino esteso-B", "Latin Extended-B"),
    ("Lente di ingrandimento: clicca per attivare, passa il mouse sul PDF per zoommare sui dettagli. Clicca di nuovo o premi un tasto per disattivare.", "Magnifying glass: click to activate, hover over the PDF to zoom on details. Click again or press any key to deactivate."),
    ("Licenza EUPL 1.2", "EUPL 1.2 License"),
    ("Limita la ricerca al testo selezionato", "Restrict the search to the selected text"),
    ("Linea orizzontale", "Horizontal rule"),
    ("Linea separatrice sopra il piè di pagina", "Separator line above footer"),
    ("Linea separatrice sotto l'intestazione", "Separator line below header"),
    ("Lingua", "Language"),
    ("Lingua cambiata. Riavviare per applicare tutte le modifiche.", "Language changed. Restart to apply all changes."),
    ("Lingua del dizionario", "Dictionary language"),
    ("Lingua dell'interfaccia. La modifica viene applicata immediatamente.", "Interface language. The change is applied immediately."),
    ("Lingua dizionario", "Dictionary Language"),
    ("Lingua impostata a {lang}.", "Language set to {lang}."),
    ("Lingua interfaccia", "Interface language"),
    ("Lingua:", "Language:"),
    ("Linguaggio non riconosciuto o nessun formatter disponibile per questo file.", "Language not recognized or no formatter available for this file."),
    ("Lista attività", "Task list"),
    ("Lista degli include", "Include List"),
    ("Lista delle funzioni", "Function List"),
    ("Lista numerata", "Numbered list"),
    ("Lista puntata", "Bullet list"),
    ("Log troncato per la visualizzazione — verrà inviato intero all'AI", "Log truncated for display — the full log will be sent to AI"),
    ("MAIUSCOLO", "UPPERCASE"),
    ("Macro salvata in \"{name}\".", "Macro saved as \"{name}\"."),
    ("Maiuscole/minuscole", "Match case"),
    ("Mantiene allineate la posizione del cursore nell'editor e la posizione mostrata nell'anteprima quando supportato.", "Keeps the cursor location in the editor and the location shown in the preview aligned when supported."),
    ("Mantiene automaticamente il rientro della riga precedente quando premi Invio.", "Keeps the previous line's indentation automatically when you press Enter."),
    ("Mantiene visibile il pannello con output, errori e diagnostiche anche quando non è in corso una compilazione.", "Keeps the output, errors and diagnostics panel visible even when no build is running."),
    ("Mantieni aperto", "Keep Open"),
    ("Mantieni i file .synctex.gz durante la pulizia", "Keep .synctex.gz files when cleaning aux files"),
    ("Mantieni il file .synctex.gz", "Keep the .synctex.gz file"),
    ("Mantieni proporzioni (altezza automatica)", "Keep proportions (automatic height)"),
    ("Mantieni righe uniche", "Keep Unique Lines"),
    ("Manuale", "Manual"),
    ("Manuale non trovato.", "Manual not found."),
    ("Mappa del documento", "Document Map"),
    ("Margine code folding", "Fold margin"),
    ("Margine piega", "Fold Margin"),
    ("Massimo", "Maximum"),
    ("Match e gruppi", "Matches  groups"),
    ("Matematica inline  $…$", "Inline math  $…$"),
    ("Max righe output:", "Max output lines:"),
    ("Media", "Mean"),
    ("Media aritmetica dei valori
Es: =AVERAGE(B1:B5)", "Arithmetic mean of values
Ex: =AVERAGE(B1:B5)"),
    ("Media: {val}", "Mean: {val}"),
    ("Mediana", "Median"),
    ("Merge completato", "Merge complete"),
    ("Messaggio", "Message"),
    ("Messaggio di commit:", "Commit message:"),
    ("Minimap — clic per navigare", "Minimap — click to navigate"),
    ("Minimap: anteprima hover", "Minimap: hover preview"),
    ("Minimappa", "Minimap"),
    ("Minimo", "Minimum"),
    ("Moda", "Mode"),
    ("Modalità", "Mode"),
    ("Modalità Draft: compilazione LaTeX più veloce con output PDF. Disabilita protrusione/espansione microtype, spaziatura sloppy, immagini placeholder.", "Draft mode: faster LaTeX compilation with PDF output. Disables microtype protrusion/expansion, uses sloppy spacing, draft mode for images."),
    ("Modalità dattilografo (riga centrata)", "Typewriter Mode (centered line)"),
    ("Modalità del filtro sui risultati:
• grep — AND/NOT con parole separate da spazio (-parola = NOT)
• .* — espressione regolare Python
• %LIKE% — sintassi SQL LIKE (% = qualsiasi sequenza, _ = un carattere)", "Filter mode for results:
• grep — AND/NOT with space-separated words (-word = NOT)
• .* — Python regular expression
• %LIKE% — SQL LIKE syntax (% = any sequence, _ = one character)"),
    ("Modalità di ricerca nel documento:
• text — ricerca intelligente multi-parola:
   spazio = AND (tutte le parole devono essere presenti)
   -parola o !parola = NOT (la parola NON deve essere presente)
   Es: 'jira prob' → righe con jira E prob
   Es: 'jira -prob' → righe con jira ma NON prob
   (usa .* per cercare letterali come '-v' o '!important')
• .* — espressione regolare Python
   Es: \\bdef\\s+\\w+ trova tutte le definizioni di funzione
• %LIKE% — sintassi SQL LIKE
   % = qualsiasi sequenza di caratteri
   _ = esattamente un carattere
   Es: %Error% trova tutto ciò che contiene 'Error'", "Search mode in the document:
• text — smart multi-word search:
   space = AND (all words must be present)
   -word or !word = NOT (word must NOT be present)
   Ex: 'jira prob' → lines with jira AND prob
   Ex: 'jira -prob' → lines with jira but NOT prob
   (use .* mode to search for literals like '-v' or '!important')
• .* — Python regular expression
   Ex: \\bdef\\s+\\w+ finds all function definitions
• %LIKE% — SQL LIKE syntax
   % = any sequence of characters
   _ = exactly one character
   Ex: %Error% finds everything containing 'Error'"),
    ("Modalità inline edit: dopo l'invio, la risposta AI
sostituisce automaticamente la selezione corrente nell'editor
(o l'intero file se non c'è nulla di selezionato).

Se la risposta contiene un unico blocco codice, viene estratto automaticamente.", "Inline edit mode: after sending, the AI response
automatically replaces the current selection in the editor
(or the entire file if nothing is selected).

If the response contains exactly one code block, it is extracted automatically."),
    ("Modalità interattiva (PTY) — abilita l'input del processo", "Interactive mode (PTY) — enables process input"),
    ("Modalità scrittura (senza distrazioni)", "Focus Mode (Distraction-Free)"),
    ("Modalità testo semplice", "Plain Text Mode"),
    ("Modello da usare per la risposta.
I modelli più grandi (Opus, GPT-4o) sono più capaci ma più lenti e costosi.
I modelli flash/mini sono più veloci ed economici per compiti semplici.", "Model to use for the response.
Larger models (Opus, GPT-4o) are more capable but slower and more expensive.
Flash/mini models are faster and cheaper for simple tasks."),
    ("Modello:", "Model:"),
    ("Modifica", "Edit"),
    ("Modifica inline", "Inline edit"),
    ("Modifica non applicata:
{error}", "Change not applied:
{error}"),
    ("Modifica profilo", "Edit profile"),
    ("Modifica tabelle", "Edit Tables"),
    ("Modifica tema...", "Edit theme..."),
    ("Modificato:", "Modified:"),
    ("Modifiche Git a margine (gutter)", "Git Changes in Margin (gutter)"),
    ("Modifiche annullate: {file}", "Changes discarded: {file}"),
    ("Modifiche applicate a {count} tab.", "Changes applied to {count} tab(s)."),
    ("Modifiche non salvate", "Unsaved changes"),
    ("Mostra backlink Markdown", "Show Markdown backlinks"),
    ("Mostra diagnostici", "Show Diagnostics"),
    ("Mostra diff", "Show diff"),
    ("Mostra insieme nel pannello Errori le diagnostiche LSP e gli errori generati dalla compilazione.", "Shows LSP diagnostics and build errors together in the Errors panel."),
    ("Mostra la differenza rispetto all'area di stage", "Show the difference against the staging area"),
    ("Mostra le diagnostiche LSP insieme agli errori di build", "Show LSP diagnostics together with build errors"),
    ("Mostra modifiche Git a margine", "Show Git changes in margin"),
    ("Mostra password", "Show password"),
    ("Mostra riferimenti", "Find References"),
    ("Mostra spazi e tab", "Show Whitespace"),
    ("Mostra spazi/tab", "Show whitespace"),
    ("Mostra struttura", "Show structure"),
    ("Mostra una guida verticale alla colonna indicata. Imposta 0 per disattivarla.", "Shows a vertical guide at the selected column. Set it to 0 to disable it."),
    ("Mostra/Nascondi anteprima", "Show/Hide Preview"),
    ("Mostra/nascondi chiave", "Show/hide key"),
    ("Mostra/nascondi hyperlink nel PDF (🔗 attivo = link evidenziati in blu)", "Show/hide hyperlinks in PDF (🔗 active = links highlighted in blue)"),
    ("Mostra/nascondi hyperlink nel documento", "Show/hide hyperlinks in document"),
    ("Mostra/nascondi pannello miniature e segnalibri", "Show/hide thumbnails and bookmarks panel"),
    ("Motori integrati", "Built-in engines"),
    ("Motori personalizzati", "Custom engines"),
    ("Mount {host}/{share}…", "Mounting {host}/{share}…"),
    ("Multi-cursore", "Multi-cursor"),
    ("Multiriga (m)", "Multiline (m)"),
    ("Nascosti", "Hidden"),
    ("Navigatore FTP/SFTP/SMB", "FTP/SFTP/SMB Browser"),
    ("Nella selezione", "In selection"),
    ("Nessun dato", "No data"),
    ("Nessun dato numerico nella selezione", "No numeric data in selection"),
    ("Nessun delimitatore matematico sotto il cursore.", "No math delimiters under the cursor."),
    ("Nessun editor", "No editor"),
    ("Nessun editor aperto", "No editor open"),
    ("Nessun errore di compilazione.", "No compilation errors."),
    ("Nessun file ausiliario da eliminare.", "No auxiliary files to remove."),
    ("Nessun file corrisponde in {path} con glob '{glob}'.", "No files matched in {path} with glob '{glob}'."),
    ("Nessun foglio trovato", "No sheet found"),
    ("Nessun include trovato", "No includes found"),
    ("Nessun numero trovato", "No numbers found"),
    ("Nessun problema rilevato", "No problems detected"),
    ("Nessun repository", "No repository"),
    ("Nessun repository aperto. Usa 📂 per sceglierne uno.", "No repository open. Use 📂 to choose one."),
    ("Nessun riferimento trovato.", "No references found."),
    ("Nessun risultato", "No results"),
    ("Nessun risultato da esportare. Esegui prima una query che restituisca delle righe.", "No results to export. Run a query that returns some rows first."),
    ("Nessun risultato per \"{query}\" in {path}.", "No results for \"{query}\" in {path}."),
    ("Nessun risultato per \"{query}\" nel documento corrente.", "No results for \"{query}\" in the current document."),
    ("Nessun risultato per il file corrente. Esegui prima una ricerca.", "No results found for the current file. Run a search first."),
    ("Nessun risultato per «{query}»", "No results for «{query}»"),
    ("Nessun risultato trovato per \"{query}\".", "No results found for \"{query}\"."),
    ("Nessun risultato trovato.", "No results found."),
    ("Nessun risultato.", "No result."),
    ("Nessun terminale supportato trovato.", "No supported terminal found."),
    ("Nessun terminale supportato trovato.
Configurane uno in Preferenze → Build.", "No supported terminal found.
Configure one in Preferences → Build."),
    ("Nessuna anteprima disponibile per questo tipo di file.", "No preview available for this file type."),
    ("Nessuna cartella", "No folder set"),
    ("Nessuna cartella FTP aperta nel browser.", "No FTP folder open in the browser."),
    ("Nessuna chiave duplicata.", "No duplicate keys."),
    ("Nessuna connessione FTP attiva.", "No active FTP connection."),
    ("Nessuna corrispondenza — avvia prima la ricerca", "No matches — run the search first"),
    ("Nessuna differenza", "No differences"),
    ("Nessuna estensione file, impossibile rilevare il linguaggio.", "No file extension, cannot detect language."),
    ("Nessuna funzione trovata", "No functions found"),
    ("Nessuna macro registrata.", "No macro recorded."),
    ("Nessuna modifica", "No changes"),
    ("Nessuna modifica da committare.", "There are no changes to commit."),
    ("Nessuna modifica necessaria.", "Nothing to change."),
    ("Nessuna parentesi corrispondente trovata.", "No matching bracket found."),
    ("Nessuno", "None"),
    ("Nome", "Name"),
    ("Nome HTML/CSS:", "HTML/CSS name:"),
    ("Nome ambiente:", "Environment name:"),
    ("Nome branch:", "Branch name:"),
    ("Nome connessione:", "Connection name:"),
    ("Nome del file:", "File name:"),
    ("Nome del gruppo:", "Group name:"),
    ("Nome del progetto:", "Project name:"),
    ("Nome della cartella:", "Folder name:"),
    ("Nome file", "File name"),
    ("Nome file .bib (senza estensione):", ".bib file name (without extension):"),
    ("Nome file | Data | Pagina", "File name | Date | Page"),
    ("Nome file:", "File name:"),
    ("Nome macro:", "Macro name:"),
    ("Nome profilo", "Profile name"),
    ("Nome profilo:", "Profile name:"),
    ("Nome sessione:", "Session name:"),
    ("Nome:", "Name:"),
    ("Non connesso", "Not connected"),
    ("Non connesso.", "Not connected."),
    ("Non ignorare", "Don't ignore"),
    ("Non inclusi dalla cartella", "Not included from folder"),
    ("Non mostrare più", "Don't show again"),
    ("Non mostrare più questo avviso", "Do not show this warning again"),
    ("Non salvare", "Discard"),
    ("Nota a piè di pagina  \\footnote{}", "Footnote  \\footnote{}"),
    ("NotePadPQ {version}
Editor di testo avanzato per Linux, FreeBSD e Windows.

Basato su PyQt6 + QScintilla.", "NotePadPQ {version}
Advanced text editor for Linux, FreeBSD and Windows.

Based on PyQt6 + QScintilla."),
    ("NotePadPQ è aggiornato.", "NotePadPQ is up to date."),
    ("Numero del gruppo di cattura per il numero di riga nella regex errori", "Capture group number for the line number in the error regex"),
    ("Numero del gruppo di cattura per il percorso file nella regex errori", "Capture group number for the file path in the error regex"),
    ("Numero di caratteri della stringa
Es: =LEN(A1)", "Number of characters in string
Ex: =LEN(A1)"),
    ("Numero di colonne", "Number of columns"),
    ("Numero di colonne occupate da una tabulazione. Influisce anche sui rientri creati automaticamente.", "Number of columns occupied by a tab. It also affects automatically created indentation."),
    ("Numero di righe", "Number of rows"),
    ("Numero di righe entro cui il cursore non provoca uno scorrimento automatico in modalità dattilografo.", "Number of lines around the center within which the cursor does not trigger auto-scroll in typewriter mode."),
    ("Numero di ripetizioni:", "Number of repetitions:"),
    ("Numero massimo di file mantenuti nella lista dei file recenti.", "Maximum number of files kept in the recent-files list."),
    ("Numero massimo di righe di output da mantenere nel log di build (le righe più vecchie vengono rimosse)", "Maximum number of output lines to keep in the build log (oldest lines are removed)"),
    ("Numero massimo:", "Maximum count:"),
    ("Numero minimo di caratteri digitati prima di mostrare automaticamente i suggerimenti.", "Minimum number of typed characters before suggestions are shown automatically."),
    ("Numero pagina", "Page number"),
    ("Nuova branch", "New branch"),
    ("Nuova cartella", "New folder"),
    ("Nuova cartella…", "New folder..."),
    ("Nuova connessione", "New connection"),
    ("Nuova connessione…", "New connection…"),
    ("Nuova finestra", "New Window"),
    ("Nuova scorciatoia:", "New shortcut:"),
    ("Nuova voce", "New Entry"),
    ("Nuovo", "New"),
    ("Nuovo da modello", "New from Template"),
    ("Nuovo documento", "New document"),
    ("Nuovo file", "New file"),
    ("Nuovo file…", "New file..."),
    ("Nuovo nome:", "New name:"),
    ("Nuovo profilo", "New profile"),
    ("Nuovo progetto", "New project"),
    ("Nuovo tema", "New theme"),
    ("Obiettivo di scrittura...", "Writing Goal..."),
    ("Obiettivo in parole (0 = disabilitato):", "Word goal (0 = disabled):"),
    ("Operatori matematici", "Mathematical operators"),
    ("Operazioni sulle righe", "Line Operations"),
    ("Opzioni", "Options"),
    ("Opzioni aggiuntive", "Additional options"),
    ("Opzioni di stampa", "Print options"),
    ("Opzioni immagine", "Image options"),
    ("Opzioni numeri", "Number options"),
    ("Opzioni testo", "Text options"),
    ("Ora", "Time"),
    ("Ordina A-Z / per riga", "Sort A-Z / by line"),
    ("Ordina casualmente", "Sort Randomly"),
    ("Ordina per anno (discendente)", "Sort by year (descending)"),
    ("Ordina per chiave", "Sort by key"),
    ("Ordina per lunghezza (↑)", "Sort by Length (↑)"),
    ("Ordina per lunghezza (↓)", "Sort by Length (↓)"),
    ("Ordina righe crescente", "Sort Lines Ascending"),
    ("Ordina righe decrescente", "Sort Lines Descending"),
    ("Ordina righe...", "Sort Lines..."),
    ("Origine", "Source"),
    ("Ottale", "Octal"),
    ("Ottale:", "Octal:"),
    ("Ottimizza", "Optimize"),
    ("Output compilazione", "Build Output"),
    ("PDF esportato con successo:
{path}", "PDF exported successfully:
{path}"),
    ("PDF esportato:
{path}", "PDF exported:
{path}"),
    ("Pacchetti AMS", "AMS Packages"),
    ("Pagina corrente", "Current page"),
    ("Pagina non trovata su Wikipedia", "Page not found on Wikipedia"),
    ("Pagina precedente", "Previous page"),
    ("Pagina precedente  [PgUp]", "Previous page  [PgUp]"),
    ("Pagina successiva", "Next page"),
    ("Pagina successiva  [PgDn]", "Next page  [PgDn]"),
    ("Pagina {page} di {pages}", "Page {page} of {pages}"),
    ("Pandoc non trovato. Installa pandoc o mammoth per aprire questo formato.", "Pandoc not found. Install pandoc or mammoth to open this format."),
    ("Pandoc non trovato. Installalo per abilitare la conversione documenti.", "Pandoc not found. Install it to enable document conversion."),
    ("Pannello anteprima", "Preview panel"),
    ("Pannello compilazione e terminale", "Build  Terminal Panel"),
    ("Pannello di Compilazione", "Show always build panel"),
    ("Pannello di navigazione e trasferimento file FTP/SFTP; terminale SSH interattivo; helper mount SMB.", "Navigation and file transfer panel for FTP/SFTP; interactive SSH terminal; SMB mount helper."),
    ("Pannello dock con terminale integrato (xterm.js + shell).", "Dock panel with integrated terminal (xterm.js + shell)."),
    ("Pannello {n}", "Panel {n}"),
    ("Paragrafi:", "Paragraphs:"),
    ("Parola intera", "Whole word"),
    ("Parola non trovata nel dizionario", "Word not found in dictionary"),
    ("Parole da tutti i tab aperti", "Words from all open tabs"),
    ("Passa alla branch selezionata", "Switch to the selected branch"),
    ("Passa tra le schede aperte", "Switch between open tabs"),
    ("Passare alla branch «{branch}»?", "Switch to branch “{branch}”?"),
    ("Passo pipeline fallito: {name}", "Pipeline step failed: {name}"),
    ("Pattern glob per filtrare i file (es. *.py, **/*.txt).
Vuoto = tutti i file.", "Glob pattern to filter files (e.g. *.py, **/*.txt).
Empty = all files."),
    ("Pattern visibili", "Visible patterns"),
    ("Percentuale di zoom:", "Zoom percentage:"),
    ("Percorso a sinistra | Ora a destra", "Path left | Time right"),
    ("Percorso completo", "Full path"),
    ("Percorso directory…", "Directory path…"),
    ("Percorso immagine…", "Image path…"),
    ("Percorso non trovato:
{path}", "Path not found:
{path}"),
    ("Personalizza barra degli strumenti…", "Customize Toolbar…"),
    ("Personalizzato…", "Custom…"),
    ("Piega tutto", "Fold All"),
    ("Piega/Espandi", "Toggle Fold"),
    ("Pipeline completata con successo", "Pipeline completed successfully"),
    ("Pipeline: [{step}/{total}] {name} avviato", "Pipeline: [{step}/{total}] {name} started"),
    ("Pipeline: fermata per errore", "Pipeline: stopped due to error"),
    ("Pipeline: tutti i passi superati", "Pipeline: all steps passed"),
    ("Piè di pagina (footer)", "Footer"),
    ("Plugin", "Plugins"),
    ("Plugin \"{name}\" caricato.", "Plugin \"{name}\" loaded."),
    ("Plugin \"{name}\" disabilitato.", "Plugin \"{name}\" disabled."),
    ("Porta:", "Port:"),
    ("Posiziona il cursore all'interno di una tabella", "Place the cursor inside a table"),
    ("Posizione", "Position"),
    ("Posizione didascalia:", "Caption position:"),
    ("Posizione:", "Position:"),
    ("Potrà essere ripristinato dal cestino.", "It can be restored from the trash."),
    ("Pre-hook fallito", "Pre-hook failed"),
    ("Prec.", "Prev"),
    ("Precedente (Shift+F3)", "Previous (Shift+F3)"),
    ("Predefinite", "Defaults"),
    ("Preferenze", "Preferences"),
    ("Preferenze plugin...", "Plugin Preferences..."),
    ("Preferenze...", "Preferences..."),
    ("Premi Salva per applicarle.", "Press Save to apply."),
    ("Premi la combinazione di tasti...", "Press the key combination..."),
    ("Preset disponibili", "Available presets"),
    ("Prima Lettera Maiuscola", "Title Case"),
    ("Prima di ogni salvataggio crea una copia del file con estensione .bak nella stessa cartella.
Permette di recuperare la versione precedente in caso di errore.", "Creates a .bak copy of the file in the same folder before every save.
Allows recovering the previous version if something goes wrong."),
    ("Prima riga come intestazione", "First row as header"),
    ("Prime N righe:", "First N rows:"),
    ("Primi n caratteri da sinistra
Es: =LEFT(A1,3)", "First n characters from left
Ex: =LEFT(A1,3)"),
    ("Primo elemento", "First item"),
    ("Primo paragrafo classico", "Classic first paragraph"),
    ("Profili di compilazione...", "Build Profiles..."),
    ("Profili disponibili:", "Available profiles:"),
    ("Profilo automatico (da estensione file) o selezione manuale", "Automatic profile (from file extension) or manual selection"),
    ("Profilo built-in (non eliminabile)", "Built-in profile (cannot be deleted)"),
    ("Profilo connessione", "Connection Profile"),
    ("Profilo selezionato automaticamente dal tipo di file.
Puoi sovrascriverlo con il combo a destra.", "Profile selected automatically based on file type.
You can override it with the combo on the right."),
    ("Profilo selezionato automaticamente in base all'estensione del file aperto", "Profile selected automatically based on the open file's extension"),
    ("Profilo utente", "User profile"),
    ("Profilo:", "Profile:"),
    ("Progetti", "Projects"),
    ("Progetti LaTeX multi-file: usa il parser di progetto", "Multi-file LaTeX projects: use the project parser"),
    ("Promuovi sezione", "Promote section"),
    ("Pronto.", "Ready."),
    ("Propone gli snippet definiti per il linguaggio del file corrente.", "Suggests snippets defined for the current file's language."),
    ("Propone simboli dai dizionari API integrati per il linguaggio del file corrente.", "Suggests symbols from the built-in API dictionaries for the current file's language."),
    ("Proprietà", "Properties"),
    ("Prossimo bookmark", "Next Bookmark"),
    ("Protocollo:", "Protocol:"),
    ("Pulisci", "Clear"),
    ("Pulisci cronologia", "Clear history"),
    ("Pulisci e rilancia automaticamente se gli ausiliari LaTeX sono corrotti", "Auto-clean stale LaTeX auxiliary files and retry"),
    ("Pulisci file ausiliari LaTeX dopo la compilazione", "Clean LaTeX auxiliary files after compiling"),
    ("Pulisci file ausiliari LaTeX prima della compilazione", "Clean LaTeX auxiliary files before compiling"),
    ("Pulisci file ausiliari ora", "Clean auxiliary files now"),
    ("Pulisci i file ausiliari dopo una compilazione riuscita", "Clean auxiliary files after successful compilation"),
    ("Pulisci i file ausiliari prima della compilazione", "Clean auxiliary files before compilation"),
    ("Pulisci schermo", "Clear screen"),
    ("Pulisci tutti i risultati", "Clear all results"),
    ("Pulisci tutto", "Clear all"),
    ("Punteggiatura gen.", "General punctuation"),
    ("Punto e virgola  ;", "Semicolon  ;"),
    ("Punto=tutto (s)", "Dot matches all (s)"),
    ("PyQt6-WebEngine non è installato.
pip install PyQt6-WebEngine", "PyQt6-WebEngine is not installed.
pip install PyQt6-WebEngine"),
    ("Quando attivo, l'Outline di un progetto con \\input/\\include usa il parser multi-file invece del preset regex. Disattivalo per tornare al comportamento precedente.", "When enabled, the Outline of a project with \\input/\\include uses the multi-file parser instead of the regex preset. Disable it to restore the previous behavior."),
    ("Query eseguite di recente", "Recently executed queries"),
    ("Questa azione richiede risultati da più file.
Usa 'Cerca nei file' prima.", "This action requires results from multiple files.
Use 'Search in files' first."),
    ("R  —  destra adattiva  [tabulary]", "R  —  adaptive right  [tabulary]"),
    ("RGB decimale:", "RGB decimal:"),
    ("Regex errori:", "Error regex:"),
    ("Regex non valida: {error}", "Invalid regex: {error}"),
    ("Regex valida", "Valid regex"),
    ("Registra macro", "Record Macro"),
    ("Registrazione macro avviata.", "Macro recording started."),
    ("Registrazione macro fermata.", "Macro recording stopped."),
    ("Registrazione macro in corso...", "Macro recording..."),
    ("Regola il livello di opacità della finestra Cerca", "Adjust the opacity level of the Find window"),
    ("Rendering diagrammi Mermaid (```mermaid)", "Mermaid diagram rendering (```mermaid)"),
    ("Rendi la finestra Cerca semi-trasparente per vedere il testo sotto (torna opaca quando ci passi sopra col mouse)", "Make the Find window semi-transparent to see the text underneath (becomes opaque when you hover it with the mouse)"),
    ("Reset azione", "Reset action"),
    ("Reset tutti", "Reset all"),
    ("Review", "Code Review"),
    ("Revisione Ortografica", "Spelling Review"),
    ("Revisione ortografica...", "Spelling Review..."),
    ("Riavvia", "Restart"),
    ("Riavvia la sessione terminale", "Restart terminal session"),
    ("Ricarica automaticamente i file modificati esternamente (senza chiedere)", "Automatically reload files modified externally (without asking)"),
    ("Ricarica con codifica...", "Reload with Encoding..."),
    ("Ricarica configurazione", "Reload Configuration"),
    ("Ricarica dal disco", "Reload from Disk"),
    ("Ricarica task dal progetto", "Reload tasks from the project"),
    ("Ricerca Web", "Web Search"),
    ("Ricerca auto", "Auto-search"),
    ("Ricerca con distinzione maiuscole/minuscole (case sensitive).
Quando attivo: 'Foo' e 'foo' sono trattati come parole diverse.", "Case-sensitive search.
When active: 'Foo' and 'foo' are treated as different words."),
    ("Ricerca in corso...", "Searching..."),
    ("Ricerca in {count} file…", "Searching {count} files…"),
    ("Ricerca incrementale", "Incremental Search"),
    ("Ricerca intelligente", "Smart search"),
    ("Ricerca rapida...", "Quick Search..."),
    ("Ricerca rapida: trova i tab aperti per nome o cerca nel loro testo, poi premi Invio.
Prefissi: > comandi, : riga, @ simboli.", "Quick search: find open tabs by name or search their text, then press Enter.
Prefixes: > commands, : line, @ symbols."),
    ("Ricerche recenti", "Recent searches"),
    ("Richiede che tutti i termini compaiano sulla stessa riga, anche se separati da altro testo.", "Requires all search terms to appear on the same line, even when separated by other text."),
    ("Ricompila quando un file incluso (.tex, .bib, immagini) cambia fuori dall'editor. Dopo la prima compilazione i file realmente letti da TeX vengono scoperti dal .fls. Il salvataggio del file attivo è escluso.", "Rebuild when an included file (.tex, .bib, images) changes outside the editor. After the first build, the files actually read by TeX are discovered from the .fls. Saving the active file is excluded."),
    ("Riconnessione a {host}…", "Reconnecting to {host}…"),
    ("Ricorsivo", "Recursive"),
    ("Riduci zoom (−25%)", "Zoom out (−25%)"),
    ("Riferimenti", "References"),
    ("Riferimenti LaTeX", "LaTeX References"),
    ("Riferimenti LaTeX globali", "Global LaTeX References"),
    ("Riferimenti incrociati", "Cross References"),
    ("Riferimento sintassi", "Syntax reference"),
    ("Riflusso righe/blocco", "Wrap Lines/Block"),
    ("Riga 1, Col 1", "Line 1, Col 1"),
    ("Riga aggiornata", "Row updated"),
    ("Riga guida verticale", "Vertical guide line"),
    ("Riga vuota (\\n\\n)", "Blank line (\\n\\n)"),
    ("Riga {line} fuori intervallo (1 – {max}).", "Line {line} out of range (1 – {max})."),
    ("Riga {n}", "Line {n}"),
    ("Riga:", "Row:"),
    ("Righe da esportare", "Rows to export"),
    ("Righe:", "Rows:"),
    ("Rimossi file ausiliari LaTeX non più validi ({files}); rilancio la compilazione...", "Stale LaTeX auxiliary files removed ({files}); retrying compilation..."),
    ("Rimossi {n} file ausiliari.", "Removed {n} auxiliary files."),
    ("Rimosso dallo stage: {file}", "Unstaged: {file}"),
    ("Rimpicciolisci", "Zoom Out"),
    ("Rimuove automaticamente gli ausiliari .aux/.toc/.lot/.lof/.out corrotti e rilancia la compilazione una sola volta.", "Automatically removes corrupted .aux/.toc/.lot/.lof/.out files and retries compilation once."),
    ("Rimuove automaticamente spazi e tabulazioni superflue alla fine di ogni riga prima del salvataggio.
Raccomandato per mantenere il codice pulito e i diff leggibili.", "Automatically removes trailing spaces and tabs from every line before saving.
Recommended for clean code and readable diffs."),
    ("Rimuovi", "Remove"),
    ("Rimuovi cartella", "Remove folder"),
    ("Rimuovi cursori extra", "Remove Extra Cursors"),
    ("Rimuovi dalla toolbar", "Remove from toolbar"),
    ("Rimuovi dallo stage", "Unstage file"),
    ("Rimuovi il fissaggio di questo file", "Unpin this file"),
    ("Rimuovi indicatori di errore", "Remove Error Indicators"),
    ("Rimuovi marcatori", "Remove Markers"),
    ("Rimuovi ogni N-esima riga (N):", "Remove every N-th line (N):"),
    ("Rimuovi ogni N-esima riga...", "Remove Every Nth Line..."),
    ("Rimuovi righe duplicate (in ordine)", "Remove Duplicate Lines (Ordered)"),
    ("Rimuovi righe duplicate (ordinate)", "Remove Duplicate Lines (Sorted)"),
    ("Rimuovi righe solo spazi", "Remove Whitespace Lines"),
    ("Rimuovi righe uniche", "Remove Unique Lines"),
    ("Rimuovi righe vuote", "Remove Empty Lines"),
    ("Rimuovi selezionato", "Remove selected"),
    ("Rimuovi spazi finali", "Trim Trailing Whitespace"),
    ("Rimuovi spazi finali al salvataggio", "Trim trailing whitespace on save"),
    ("Rimuovi spazi in coda al salvataggio", "Trim trailing whitespace on save"),
    ("Rimuovi tutte le modifiche dall'area di stage", "Remove every change from the staging area"),
    ("Rimuovi tutti i bookmark", "Clear All Bookmarks"),
    ("Rimuovi tutti i mark", "Clear all marks"),
    ("Rinomina", "Rename"),
    ("Rinomina colonna", "Rename column"),
    ("Rinomina colonna…", "Rename column…"),
    ("Rinomina fallita:
{error}", "Rename failed:
{error}"),
    ("Rinomina simbolo", "Rename Symbol"),
    ("Rinomina…", "Rename..."),
    ("Riparte dall'inizio quando si raggiunge la fine del documento", "Wrap around to the beginning when the end of the document is reached"),
    ("Ripeti", "Redo"),
    ("Ripristina come", "Restore As"),
    ("Ripristina default", "Restore defaults"),
    ("Ripristina documenti non salvati all'avvio", "Restore unsaved documents on startup"),
    ("Ripristina sessione all'avvio", "Restore session on startup"),
    ("Ripristinare tutte le scorciatoie ai valori predefiniti?", "Reset all shortcuts to their default values?"),
    ("Risultati ricerca nei file", "Find in Files Results"),
    ("Risultato precedente", "Previous result"),
    ("Risultato precedente  (Shift+F4)", "Previous result  (Shift+F4)"),
    ("Risultato sostituzione:", "Replacement result:"),
    ("Risultato successivo", "Next result"),
    ("Risultato successivo  (F4)", "Next result  (F4)"),
    ("Risultato…", "Result…"),
    ("Ritardo aggiornamento (ms)", "Update delay (ms)"),
    ("Ritardo aggiornamento:", "Update delay:"),
    ("Rosso", "Red"),
    ("Ruota split view", "Rotate Split"),
    ("SELECT * (tutto)", "SELECT * (all)"),
    ("SMB — Errore mount", "SMB — Mount error"),
    ("SOLA LETTURA", "READ ONLY"),
    ("Salta", "Skip"),
    ("Salva", "Save"),
    ("Salva A su file", "Save A to file"),
    ("Salva B su file", "Save B to file"),
    ("Salva automaticamente ogni file modificato (già presente su disco) nel momento in cui l'applicazione perde il fuoco.
Non è necessario premere Ctrl+S per non perdere le modifiche.", "Automatically saves every modified file (already on disk) when the application loses focus.
Changes are never lost without needing to press Ctrl+S."),
    ("Salva automaticamente prima di compilare", "Auto-save before building"),
    ("Salva automaticamente quando la finestra perde il fuoco", "Auto-save when the window loses focus"),
    ("Salva come...", "Save As..."),
    ("Salva come…", "Save as…"),
    ("Salva file", "Save file"),
    ("Salva foglio come…", "Save sheet as…"),
    ("Salva grafico", "Save chart"),
    ("Salva i documenti modificati prima di avviare la compilazione, in modo che il comando usi l'ultima versione del file.", "Saves modified documents before starting the build so the command uses the latest version of the file."),
    ("Salva il foglio in un nuovo file scegliendo il formato", "Save the sheet to a new file choosing the format"),
    ("Salva il foglio sul disco (Ctrl+S)", "Save sheet to disk (Ctrl+S)"),
    ("Salva immagine clipboard", "Save clipboard image"),
    ("Salva macro...", "Save Macro..."),
    ("Salva prima il file per confrontarlo con la versione su disco.", "Save the file first to compare with disk version."),
    ("Salva progetto", "Save project"),
    ("Salva sessione", "Save session"),
    ("Salva subito una copia del file nella cartella backup quando viene aperto o salvato.
La copia viene aggiornata anche dal timer autobackup periodico.", "Immediately saves a copy of the file to the backup folder when opened or saved.
The copy is also updated by the periodic autobackup timer."),
    ("Salva tutto", "Save All"),
    ("Salvataggio", "Saving"),
    ("Salvataggio automatico nella cartella backup", "Auto-save to backup folder"),
    ("Salvataggio fallito:
{err}", "Save failed:
{err}"),
    ("Salvataggio in corso…", "Saving…"),
    ("Sblocca", "Unpin"),
    ("Scambia A/B", "Swap A/B"),
    ("Scarica dipendenze Jodit…", "Download Jodit dependencies…"),
    ("Scatole", "Boxes"),
    ("Scegli cartella di confronto", "Choose comparison folder"),
    ("Scegli cartella...", "Choose folder..."),
    ("Scegli colore", "Pick color"),
    ("Scegli colore…", "Pick color…"),
    ("Scegli file…", "Pick file…"),
    ("Scegli il servizio AI da usare.
Ogni provider richiede una propria chiave API (tranne Ollama, che è locale).", "Choose the AI service to use.
Each provider requires its own API key (except Ollama, which runs locally)."),
    ("Scegli la cartella in cui salvare le copie di backup automatiche.", "Choose the folder in which automatic backup copies are stored."),
    ("Scegli quali tipi di simbolo del preset selezionato mostrare nella Function List.", "Choose which symbol types from the selected preset are shown in the Function List."),
    ("Scegli una cartella Git", "Choose a Git folder"),
    ("Schede aperte", "Open tabs"),
    ("Schermo intero", "Full Screen"),
    ("Scorciatoia", "Shortcut"),
    ("Scorciatoie", "Shortcuts"),
    ("Scrittura", "Writing"),
    ("Scrivi BOM Unicode", "Write Unicode BOM"),
    ("Scrivi input per il processo...", "Write input for the process..."),
    ("Scroll continuo / Pagina singola — in modalità pagina singola la rotella del mouse cambia pagina", "Continuous scroll / Single page — in single-page mode the mouse wheel changes pages"),
    ("Scroll continuo / Pagina singola — in modalità scroll continuo tutte le pagine sono visibili e SyncTeX funziona in entrambe le modalità", "Continuous scroll / Single page — in continuous scroll mode all pages are visible and SyncTeX works in both modes"),
    ("Se attivo, i risultati della nuova ricerca vengono ACCODATI a quelli già presenti,
senza cancellare le ricerche precedenti.
Puoi così vedere la cronologia di tutte le ricerche fatte.
Clicca sul titolo di una ricerca precedente (riga in blu) per ripristinarne i parametri nei campi.", "If active, new search results are APPENDED to the existing ones,
without clearing previous searches.
You can see the history of all searches performed.
Click on a previous search title (blue row) to restore its parameters in the fields."),
    ("Se cond è vera restituisce vero, altrimenti falso", "If cond is true returns true_val, otherwise false_val"),
    ("Se configurata, la pipeline sostituisce compile/run/build.
Un passo per riga: nome | comando | stop_on_error (true/false)", "If configured, pipeline replaces compile/run/build.
One step per line: name | command | stop_on_error (true/false)"),
    ("Se il file non termina con una riga vuota, la aggiunge automaticamente al salvataggio.
Richiesto da molti tool Unix e standard come POSIX.", "Adds a final blank line if the file does not already end with one.
Required by many Unix tools and the POSIX standard."),
    ("Se un file aperto viene modificato da un altro programma, lo ricarica automaticamente senza chiedere conferma.
Attenzione: eventuali modifiche non salvate in NotePadPQ vengono perse.", "If an open file is modified by another program, reloads it automatically without asking.
Warning: unsaved changes in NotePadPQ will be lost."),
    ("Secondo elemento", "Second item"),
    ("Segna o deseleziona l'attività sulla riga corrente.
Funziona su righe con - [ ] o - [x].", "Toggle the task on the current line.
Works on lines with - [ ] or - [x]."),
    ("Segna tutto", "Mark All"),
    ("Segna/desegna attività", "Toggle task"),
    ("Segnate {count} occorrenze.", "Marked {count} occurrence(s)."),
    ("Segui il file (tail -f)", "Follow file (tail -f)"),
    ("Segui il file attivo: imposta la radice alla cartella del documento", "Follow the active file: set the root to the document folder"),
    ("Selettore colori...", "Color Picker..."),
    ("Selettore schede", "Tab switcher"),
    ("Seleziona almeno un file da includere nel commit.", "Select at least one file to include in the commit."),
    ("Seleziona colore", "Select color"),
    ("Seleziona directory", "Select directory"),
    ("Seleziona directory di ricerca", "Select search directory"),
    ("Seleziona foglio", "Select Sheet"),
    ("Seleziona i preset da usare nella lista delle funzioni. I preset abilitati sostituiscono i parser integrati per quel linguaggio.", "Select the presets to use in the function list. Enabled presets replace the built-in parsers for that language."),
    ("Seleziona immagine", "Select image"),
    ("Seleziona prima il testo da formattare.", "Please select text to format first."),
    ("Seleziona prima un risultato nell'elenco.", "Select a result from the list first."),
    ("Seleziona prossima occorrenza", "Select Next Occurrence"),
    ("Seleziona tutte le occorrenze", "Select All Occurrences"),
    ("Seleziona tutto", "Select All"),
    ("Seleziona un ambiente da inserire:", "Select an environment to insert:"),
    ("Seleziona un profilo.", "Please select a profile."),
    ("Seleziona una branch dall'elenco.", "Select a branch from the list."),
    ("Seleziona uno o più file dal disco (non serve che siano aperti come tab)
e ne aggiunge il contenuto come contesto nel campo di input.", "Selects one or more files from disk (they don't need to be open as tabs)
and adds their content as context in the input field."),
    ("Selezione: {n} caratteri", "Selection: {n} characters"),
    ("Selezione: {rows}r × {cols}c ({cells} celle)", "Selection: {rows}r × {cols}c ({cells} cells)"),
    ("Senza titolo", "Untitled"),
    ("Separatore", "Delimiter"),
    ("Separatore di colonna", "Column delimiter"),
    ("Separatore:", "Separator:"),
    ("Server LSP non disponibile.", "LSP server not available."),
    ("Sessioni salvate:", "Saved sessions:"),
    ("Sezionamento", "Sectioning"),
    ("Sezione", "Section"),
    ("Sezione *", "Section *"),
    ("Sfoglia directory", "Browse for a directory"),
    ("Sfoglia e seleziona la cartella di ricerca", "Browse and select the search folder"),
    ("Sfoglia...", "Browse..."),
    ("Sfoglia…", "Browse…"),
    ("Share SMB:", "SMB Share:"),
    ("Simboli folding", "Folding symbols"),
    ("Simboli letterali", "Letterlike symbols"),
    ("Simboli miscellanei", "Miscellaneous symbols"),
    ("Simboli rapidi:", "Quick symbols:"),
    ("Simboli valuta", "Currency symbols"),
    ("Sincronizza cursore", "Sync cursor"),
    ("Sincronizza cursore tra pannelli", "Sync Cursor Between Panels"),
    ("Sincronizza zoom tra pannelli", "Sync Zoom Between Panels"),
    ("Sincronizzazione FTP fallita — controlla il pannello FTP", "FTP sync failed — check the FTP panel"),
    ("Sincronizzazione cursore ↔ anteprima", "Cursor ↔ preview sync"),
    ("Singola riga (\\n)", "Single line (\\n)"),
    ("Sinistra", "Left"),
    ("Sinistra:", "Left:"),
    ("Sistema", "System"),
    ("Snippet per linguaggio", "Language snippets"),
    ("Sola lettura", "Read Only"),
    ("Solo pagina", "Page only"),
    ("Somma", "Sum"),
    ("Somma tutti i valori nel range
Es: =SUM(A1:A10)", "Sum all values in range
Ex: =SUM(A1:A10)"),
    ("Somma: {val}", "Sum: {val}"),
    ("Sopra", "Above"),
    ("Sostituire tutte le occorrenze di \"{query}\" in {count} file?

Verranno SCRITTI {count} file su disco.", "Replace all occurrences of \"{query}\" in {count} files?

This will WRITE {count} files to disk."),
    ("Sostituire {count} occorrenze di \"{query}\" in '{file}'?", "Replace {count} occurrences of \"{query}\" in '{file}'?"),
    ("Sostituisce \\hline con i comandi booktabs:
  riga 0 → \\toprule
  righe intermedie → \\midrule
  riga finale → \\bottomrule
Richiede \\usepackage{booktabs}", "Replaces \\hline with booktabs commands:
  row 0 → \\toprule
  middle rows → \\midrule
  last row → \\bottomrule
Requires \\usepackage{booktabs}"),
    ("Sostituisce il contenuto dell'editor attivo con l'ultima risposta AI.
Se la risposta contiene un unico blocco codice, viene estratto automaticamente;
altrimenti viene usato il testo completo.

L'operazione è annullabile con Ctrl+Z.", "Replaces the active editor content with the last AI response.
If the response contains exactly one code block, it is extracted automatically;
otherwise the full text is used.

The operation can be undone with Ctrl+Z."),
    ("Sostituisce il testo in tutti i documenti aperti", "Replace the text in all open documents"),
    ("Sostituisce la prossima occorrenza trovata", "Replace the next found occurrence"),
    ("Sostituisce la query trovata nel risultato selezionato con il testo del campo qui sopra", "Replaces the query found in the selected result with the text in the field above"),
    ("Sostituisce le corrispondenze una alla volta, con conferma per ciascuna", "Replace matches one at a time, with confirmation for each"),
    ("Sostituisce tutte le corrispondenze nei file su disco", "Replace all matches in files on disk"),
    ("Sostituisce tutte le occorrenze della query nell'editor corrente con il testo del campo qui sopra", "Replaces all occurrences of the query in the current editor with the text in the field above"),
    ("Sostituisce tutte le occorrenze nel documento", "Replace all occurrences in the document"),
    ("Sostituisci", "Replace"),
    ("Sostituisci con", "Replace with"),
    ("Sostituisci con:", "Replace with:"),
    ("Sostituisci in tutti i documenti aperti", "Replace in All Open Documents"),
    ("Sostituisci in tutti i file", "Replace in all files"),
    ("Sostituisci nei file", "Replace in Files"),
    ("Sostituisci questa corrispondenza", "Replace this match"),
    ("Sostituisci selezionato", "Replace selected"),
    ("Sostituisci tutte le corrispondenze in questo file", "Replace all matches in this file"),
    ("Sostituisci tutte le occorrenze in TUTTI i file dei risultati.
ATTENZIONE: scrive i file su disco.", "Replace all occurrences in ALL files of the results.
WARNING: writes files to disk."),
    ("Sostituisci tutti", "Replace all"),
    ("Sostituisci tutto", "Replace All"),
    ("Sostituisci uno per uno", "Replace One by One"),
    ("Sostituisci...", "Replace..."),
    ("Sostituite {count} occorrenze in {n_files} file.", "Replaced {count} occurrences in {n_files} files."),
    ("Sostituzione (backreference)", "Replacement (backreference)"),
    ("Sostituzione in corso...", "Replacing..."),
    ("Sotto", "Below"),
    ("Sotto-sottosezione", "Subsubsection"),
    ("Sotto-sottosezione *", "Subsubsection *"),
    ("Sottodirectory", "Subdirectories"),
    ("Sottolineato", "Underline"),
    ("Sottosezione", "Subsection"),
    ("Sottosezione *", "Subsection *"),
    ("Sottostringa: n caratteri da posizione start
Es: =MID(A1,2,5)", "Substring: n chars from position start
Ex: =MID(A1,2,5)"),
    ("Sovrascrivi", "Overwrite"),
    ("Spazi a fine riga", "Trailing spaces"),
    ("Spaziatura verticale", "Vertical Spacing"),
    ("Spazio Orizzontale", "Horizontal Spacing"),
    ("Spiega", "Explain"),
    ("Sposta giù", "Move down"),
    ("Sposta il mouse sulla griglia", "Move mouse over the grid"),
    ("Sposta minimap a sinistra/destra", "Move minimap left/right"),
    ("Sposta su", "Move up"),
    ("Sposta tab nell'altro pannello", "Move Tab to Other Panel"),
    ("Spostare il file '{name}' nel cestino?", "Move file '{name}' to the trash?"),
    ("Spostare la cartella '{name}' e tutto il suo contenuto nel cestino?", "Move folder '{name}' and all of its contents to the trash?"),
    ("Spunta = incluso nello stage. Doppio click = apri il file.", "Checked = staged. Double-click = open the file."),
    ("Spunta i file da includere nel prossimo commit", "Check the files to include in the next commit"),
    ("Stage di tutte le modifiche fallito", "Staging all changes failed"),
    ("Stage fallito: {file}", "Staging failed: {file}"),
    ("Stage svuotato", "Stage cleared"),
    ("Stai usando l'ultima versione disponibile ({current}).
Nessun aggiornamento necessario.", "You are using the latest version available ({current}).
No update required."),
    ("Stampa", "Print"),
    ("Stampa il documento PDF", "Print the PDF document"),
    ("Stampa...", "Print..."),
    ("Statistica", "Statistic"),
    ("Statistiche colonna…", "Column Statistics…"),
    ("Stato", "State"),
    ("Stile bibliografia", "Bibliography style"),
    ("Stile:", "Style:"),
    ("Stili di carattere", "Character Styles"),
    ("Strumenti", "Tools"),
    ("Struttura", "Structure"),
    ("Struttura JSON/XML", "JSON/XML Structure"),
    ("Struttura LaTeX", "LaTeX Structure"),
    ("Struttura documento", "Document Structure"),
    ("Struttura sezione", "Section level"),
    ("Su", "Up"),
    ("Su:", "Top:"),
    ("Succ.", "Next"),
    ("Successivo (F3)", "Next (F3)"),
    ("Suggerimenti", "Suggestions"),
    ("Supporta il progetto (PayPal)...", "Support the Project (PayPal)..."),
    ("Svuotamento dello stage fallito", "Clearing the stage failed"),
    ("SyncTeX attivo: clicca sul PDF per andare alla riga nel sorgente", "SyncTeX active: click the PDF to go to the source line"),
    ("Sì", "Yes"),
    ("Sì → git stash push  (salva le modifiche non committate)
No → git stash pop   (ripristina le modifiche salvate)", "Yes → git stash push  (save uncommitted changes)
No → git stash pop   (restore saved changes)"),
    ("Tabella", "Table"),
    ("Tabella Markdown", "Markdown table"),
    ("Tabella caricata: usa il pulsante 'Esporta' per salvarla su file.", "Table loaded: use the 'Export' button to save it to a file."),
    ("Tabella rapida", "Quick table"),
    ("Tabulazione  \\t", "Tab  \\t"),
    ("Taglia", "Cut"),
    ("Taglia margini bianchi", "Trim white margins"),
    ("Taglio a Destra (Right)", "Right crop"),
    ("Taglio a Sinistra (Left)", "Left crop"),
    ("Taglio in Alto (Top)", "Top crop"),
    ("Taglio in Basso (Bottom)", "Bottom crop"),
    ("Task completato", "Task completed"),
    ("Task fallito", "Task failed"),
    ("Tema", "Theme"),
    ("Tema applicato all'interfaccia e agli editor. La modifica viene mostrata subito in anteprima.", "Theme applied to the interface and editors. Changes are previewed immediately."),
    ("Tema attivo:", "Active theme:"),
    ("Tema esportato in {path}", "Theme exported to {path}"),
    ("Tema importato: {name}", "Theme imported: {name}"),
    ("Termina processo", "Terminate process"),
    ("Terminale", "Terminal"),
    ("Terminale di sistema da aprire nella cartella del file corrente. Scegli Personalizzato per specificare un comando manuale.", "System terminal to open in the current file's folder. Choose Custom to specify a command manually."),
    ("Terminale esterno", "External terminal"),
    ("Terminale non disponibile: inizializzazione OpenGL fallita (GLX/EGL).
Imposta LIBGL_ALWAYS_SOFTWARE=1 prima del lancio se mancano i driver GPU.", "Terminal not available: OpenGL initialization failed (GLX/EGL).
Set LIBGL_ALWAYS_SOFTWARE=1 before launching if your system lacks GPU drivers."),
    ("Terminale:", "Terminal:"),
    ("Terminato con errore (codice {code}).", "Finished with error (code {code})."),
    ("Terminatore di riga impostato a {ending}.", "Line ending set to {ending}."),
    ("Terzo elemento", "Third item"),
    ("Test unitari", "Unit Tests"),
    ("Testa", "Test"),
    ("Testa connessione", "Test connection"),
    ("Tester Espressioni Regolari", "Regular Expression Tester"),
    ("Tester espressioni regolari...", "Regular Expression Tester..."),
    ("Testo (smart)", "Text (smart)"),
    ("Testo alt:", "Alt text:"),
    ("Testo completo", "Full text"),
    ("Testo da cercare in tutti i documenti aperti", "Text to search across all open documents"),
    ("Testo da cercare nei file. Supporta espressioni regolari se l'opzione è attiva.", "Text to search in files. Supports regular expressions when enabled."),
    ("Testo da inserire su ogni riga…", "Text to insert on each line…"),
    ("Testo del link:", "Link text:"),
    ("Testo dell'abstract.", "Abstract text."),
    ("Testo di input…", "Input text…"),
    ("Testo di test", "Test text"),
    ("Testo esteso della didascalia (opzionale)", "Extended caption text (optional)"),
    ("Testo esteso:", "Extended text:"),
    ("Testo normale", "Plain Text"),
    ("Testo sostitutivo da applicare a tutti i documenti aperti", "Replacement text to apply across all open documents"),
    ("Testo sostitutivo. Lascia vuoto per eliminare le corrispondenze.", "Replacement text. Leave empty to delete matches."),
    ("Testo sostitutivo. Puoi usare \\1, \\2… per i gruppi regex.", "Replacement text. Use \\1, \\2… for regex group references."),
    ("Testo sostituzione…", "Replacement text…"),
    ("Testo su due colonne.", "Text on two columns."),
    ("Testo:", "Text:"),
    ("Tipo", "Type"),
    ("Tipo di indentazione", "Indent Type"),
    ("Tipo:", "Type:"),
    ("Tipografia intelligente", "Smart typography"),
    ("Tipografia intelligente (virgolette, em dash, ellissi)", "Smart typography (quotes, em dash, ellipsis)"),
    ("Token disponibili: {tokens}", "Available tokens: {tokens}"),
    ("Toolbar linguaggio (LaTeX/Markdown)", "Language Toolbar (LaTeX/Markdown)"),
    ("Totale pagine", "Total pages"),
    ("Traduci commenti", "Translate Comments"),
    ("Traduttore colori", "Color translator"),
    ("Trascina un file dal pannello file: al centro lo apri qui, su un bordo crei un nuovo pannello", "Drag a file from the file browser: centre opens it here, an edge creates a new panel"),
    ("Trascinare qui i file da aprire.", "Drop files here to open them."),
    ("Trasparente", "Transparent"),
    ("Trova l'occorrenza precedente (Shift+F3)", "Find previous occurrence (Shift+F3)"),
    ("Trova la prossima occorrenza (F3)", "Find next occurrence (F3)"),
    ("Trova precedente", "Find Previous"),
    ("Trova successivo", "Find Next"),
    ("Trova tutte le occorrenze e mostrale per la sostituzione selettiva", "Find all matches and list them for selective replacement"),
    ("Trova tutto", "Find All"),
    ("Trovate {count} corrispondenze in {files} file.
Sostituire tutte? I file su disco verranno modificati.", "Found {count} match(es) in {files} file(s).
Replace all? Files on disk will be modified."),
    ("Trovato! Compila i campi dalla scheda \"Nuova voce\".", "Found! Fill in fields from the \"New Entry\" tab."),
    ("Tu", "You"),
    ("Tutte le modifiche aggiunte allo stage", "All changes staged"),
    ("Tutte le righe (ri-esegue la query senza limite)", "All rows (re-runs the query without limit)"),
    ("Tutte le righe come dati", "All rows as data"),
    ("Tutti (*)", "All (*)"),
    ("Tutti gli spazi", "All whitespace"),
    ("Tutti i file (*)", "All files (*)"),
    ("URL del motore di ricerca. Usa {query} come segnaposto per la parola cercata.
Esempio: https://example.com/search?q={query}", "Search engine URL. Use {query} as a placeholder for the searched word.
Example: https://example.com/search?q={query}"),
    ("Ultimi n caratteri da destra
Es: =RIGHT(A1,4)", "Last n characters from right
Ex: =RIGHT(A1,4)"),
    ("Unisce due o più stringhe
Es: =CONCAT(A1,\" \",B1)", "Join two or more strings
Ex: =CONCAT(A1,\" \",B1)"),
    ("Unisci colonne:", "Merge columns:"),
    ("Unisci righe", "Join Lines"),
    ("Upload fallito — vedi barra di stato.", "Upload failed — see status bar."),
    ("Upload fallito: {error}", "Upload failed: {error}"),
    ("Usa booktabs  (\\toprule / \\midrule / \\bottomrule)", "Use booktabs  (\\toprule / \\midrule / \\bottomrule)"),
    ("Usa booktabs (\\toprule, \\midrule, \\bottomrule)", "Use booktabs (\\toprule, \\midrule, \\bottomrule)"),
    ("Usa espressioni regolari nella ricerca nei file", "Use regular expressions when searching in files"),
    ("Usa espressioni regolari nella ricerca su tutti i documenti aperti", "Use regular expressions when searching all open documents"),
    ("Usa il Language Server installato per ottenere completamenti, diagnostiche e navigazione del codice. Richiede un file salvato e un server compatibile nel PATH.", "Uses an installed Language Server for completions, diagnostics and code navigation. Requires a saved file and a compatible server in PATH."),
    ("Usa plugin foglio di calcolo", "Use spreadsheet plugin"),
    ("Usa spazi al posto di tab", "Use spaces instead of tabs"),
    ("Usa tabulazioni (invece di spazi)", "Use tabs (instead of spaces)"),
    ("Utente:", "User:"),
    ("Utilità", "Utilities"),
    ("Vai a pagina {n}", "Go to page {n}"),
    ("Vai a... (file, riga, simbolo)", "Go to... (file, line, symbol)"),
    ("Vai all'errore precedente", "Go to previous build error"),
    ("Vai all'errore successivo", "Go to next build error"),
    ("Vai alla corrispondenza (parentesi/ambiente)", "Go to Match (bracket/environment)"),
    ("Vai alla definizione", "Go to Definition"),
    ("Vai alla home", "Go to home directory"),
    ("Vai alla riga", "Go to line"),
    ("Vai alla riga (1 – {max}):", "Go to line (1 – {max}):"),
    ("Vai alla riga {line}", "Go to line {line}"),
    ("Vai alla riga...", "Go to Line..."),
    ("Valore", "Value"),
    ("Valore assoluto
Es: =ABS(A1)", "Absolute value
Ex: =ABS(A1)"),
    ("Valore attributo", "Attribute value"),
    ("Valore iniziale:", "Initial value:"),
    ("Valore massimo nel range
Es: =MAX(C1:C100)", "Maximum value in range
Ex: =MAX(C1:C100)"),
    ("Valore minimo nel range
Es: =MIN(C1:C100)", "Minimum value in range
Ex: =MIN(C1:C100)"),
    ("Valori tutti zero", "All values are zero"),
    ("Variabili d'ambiente", "Environment Variables"),
    ("Variabili disponibili", "Available variables"),
    ("Varianza", "Variance"),
    ("Varie tecniche", "Miscellaneous technical"),
    ("Verde", "Green"),
    ("Versione", "Version"),
    ("Versione su disco aperta per confronto.", "Disk version opened for comparison."),
    ("Versione {version} disponibile.", "Version {version} is available."),
    ("Viola", "Purple"),
    ("Virgola  ,", "Comma  ,"),
    ("Vista divisa", "Split View"),
    ("Visualizza", "View"),
    ("Visualizzatore Hex", "Hex Viewer"),
    ("Visualizzatore PDF", "PDF Viewer"),
    ("Visualizzazione", "Display"),
    ("Vuoto", "Empty"),
    ("WORKGROUP  oppure  DOMINIO.LOCAL", "WORKGROUP  or  DOMAIN.LOCAL"),
    ("Zona di split:", "Split zone width:"),
    ("Zona morta modalità dattilografo:", "Typewriter mode dead zone:"),
    ("Zoom avanti  [Ctrl++]", "Zoom in  [Ctrl++]"),
    ("Zoom indietro  [Ctrl+-]", "Zoom out  [Ctrl+-]"),
    ("Zoom personalizzato", "Custom Zoom"),
    ("Zoom personalizzato (percentuale)", "Custom zoom (percentage)"),
    ("Zoom predefinito", "Reset Zoom"),
    ("[Appunti]", "[Clipboard]"),
    ("[Errore] {error}", "[Error] {error}"),
    ("[Nessun comando '{action}' nel profilo {profile}]", "[No command '{action}' in profile {profile}]"),
    ("[Nessun profilo per {suffix}]", "[No profile for {suffix}]"),
    ("\\[…\\]  (blocco)", "\\[…\\]  (display)"),
    ("\\begin{align}  (allineata)", "\\begin{align}  (aligned)"),
    ("\\begin{equation}  (equazione numerata)", "\\begin{equation}  (numbered)"),
    ("\\begin{gather}  (raccolta)", "\\begin{gather}  (gather)"),
    ("\\label{}  (etichetta)", "\\label{}  (label)"),
    ("\\ref{}  (riferimento)", "\\ref{}  (reference)"),
    ("align (multi-riga numerata)", "align (multi-line numbered)"),
    ("align* (multi-riga non numerata)", "align* (multi-line unnumbered)"),
    ("c  —  centro", "c  —  center"),
    ("capitolo", "chapter"),
    ("caratteri", "chars"),
    ("centrato", "centered"),
    ("colonna corrente del cursore", "current cursor column"),
    ("destra", "right"),
    ("directory del file", "directory of the file"),
    ("eq:etichetta (opzionale)", "eq:label (optional)"),
    ("equation (numerata)", "equation (numbered)"),
    ("equation* (non numerata)", "equation* (unnumbered)"),
    ("es.  red   #FF5500   255,85,0   rgb(0,128,255)   hsl(200,80%,50%)", "e.g.  red   #FF5500   255,85,0   rgb(0,128,255)   hsl(200,80%,50%)"),
    ("es. (\\w+)\\s+(\\d+)", "e.g. (\\w+)\\s+(\\d+)"),
    ("es. 11111111", "e.g. 11111111"),
    ("es. 255", "e.g. 255"),
    ("es. 377", "e.g. 377"),
    ("es. 400 oppure 50%", "e.g. 400 or 50%"),
    ("es. E = mc^2  oppure  \\frac{a}{b} = \\sqrt{c^2 - d^2}", "e.g. E = mc^2  or  \\frac{a}{b} = \\sqrt{c^2 - d^2}"),
    ("es. FF", "e.g. FF"),
    ("es. \\1 - \\2  oppure  \\g<nome>", "e.g. \\1 - \\2  or  \\g<name>"),
    ("es. documents  oppure  homes", "e.g. documents  or  homes"),
    ("es. llr  o  l|c|r", "e.g. llr  or  l|c|r"),
    ("es. myterm --workdir {DIR}", "e.g. myterm --workdir {DIR}"),
    ("estensione con punto", "extension with dot"),
    ("file corrente", "current file"),
    ("file,riga,colonna,testo", "file,line,column,text"),
    ("git add . + git commit — Apre un dialog per scegliere
i file da includere e scrivere il messaggio di commit.", "git add . + git commit — Opens a dialog to choose
which files to include and write the commit message."),
    ("git pull — Scarica e integra le modifiche dal remote.
Mantiene il repo locale sincronizzato con il server.", "git pull — Download and integrate changes from remote.
Keeps the local repo in sync with the server."),
    ("git push — Carica i commit locali sul remote.
Richiede almeno un remote configurato (es. origin).", "git push — Upload local commits to remote.
Requires at least one configured remote (e.g. origin)."),
    ("gruppo {n}", "group {n}"),
    ("iNVERTI mAIUSCOLO/mINUSCOLO", "iNVERT cASE"),
    ("immagine", "image"),
    ("intero repository", "whole repository"),
    ("it", "en"),
    ("l  —  sinistra", "l  —  left"),
    ("minuscolo", "lowercase"),
    ("minuti", "minutes"),
    ("modificato", "modified"),
    ("mount.cifs non trovato.
Installa: sudo apt install cifs-utils", "mount.cifs not found.
Install: sudo apt install cifs-utils"),
    ("nessuno", "none"),
    ("nome file con estensione", "file name with extension"),
    ("nome file senza estensione", "file name without extension"),
    ("o", "or"),
    ("paragrafo", "paragraph"),
    ("paramiko non installato.
Esegui: pip install paramiko", "paramiko is not installed.
Run: pip install paramiko"),
    ("parole", "words"),
    ("parte", "part"),
    ("percorso completo del file", "full path of the file"),
    ("percorso completo senza estensione", "full path without extension"),
    ("piccola", "small"),
    ("p{3cm}  —  paragrafo", "p{3cm}  —  paragraph"),
    ("r  —  destra", "r  —  right"),
    ("riga corrente del cursore", "current cursor line"),
    ("riga {line:>5}  col {col}", "line {line:>5}  col {col}"),
    ("selezione", "selection"),
    ("senza_nome", "untitled"),
    ("sezione", "section"),
    ("sinistra", "left"),
    ("sintassi", "syntax"),
    ("sottoparagrafo", "subparagraph"),
    ("sottosezione", "subsection"),
    ("sottosottosezione", "subsubsection"),
    ("tab:etichetta", "tab:label"),
    ("tabularx  —  larghezza fissa (col X)", "tabularx  —  fixed width (X col)"),
    ("tabulary  —  colonne adattive (L/C/R)", "tabulary  —  adaptive columns (L/C/R)"),
    ("testo letterale qui", "literal text here"),
    ("vuoto = non applicabile", "empty = not applicable"),
    ("xltabular  —  multipage + larghezza fissa", "xltabular  —  multipage + fixed width"),
    ("{DIR} = cartella del file corrente", "{DIR} = current file's folder"),
    ("{count} elementi in {path}", "{count} items in {path}"),
    ("{count} file hanno modifiche non salvate.
Salvare tutto prima di chiudere?", "{count} files have unsaved changes.
Save all before closing?"),
    ("{count} parole", "{count} words"),
    ("{count} simboli trovati  {lang}", "{count} symbols found  {lang}"),
    ("{current} di {total}", "{current} of {total}"),
    ("{matches} corrispondenze", "{matches} matches"),
    ("{n} file ausiliari rimossi: {files}", "{n} auxiliary files removed: {files}"),
    ("{n} match trovati", "{n} matches found"),
    ("{n} numeri trovati", "{n} numbers found"),
    ("{n} pagine", "{n} pages"),
    ("{symbol} — riga {line}", "{symbol} — line {line}"),
    ("{total} file modificati · {staged} in stage", "{total} changed files · {staged} staged"),
    ("|  —  singolo", "|  —  single"),
    ("||  —  doppio", "||  —  double"),
    ("È disponibile una nuova versione!
Versione corrente: {current}
Nuova versione: {latest}

Vuoi aprire la pagina per scaricare l'aggiornamento?", "A new version is available!
Current version: {current}
New version: {latest}

Do you want to open the page to download the update?"),
    ("— Nessun profilo —", "— No profiles —"),
    ("— automatico —", "— automatic —"),
    ("… {n} problemi in altri file del workspace (non mostrati)", "… {n} problems in other workspace files (hidden)"),
    ("↗ Vai alla riga", "↗ Go to line"),
    ("↵ Enter o doppio click per aprire la sezione nel manuale", "↵ Enter or double-click to open the section in the manual"),
    ("⇄ Confronta", "⇄ Compare"),
    ("⇅ Scambia", "⇅ Swap"),
    ("− Righe sel.", "− Del. rows"),
    ("⌫ Pulisci", "⌫ Clear"),
    ("① Pannello 1", "① Panel 1"),
    ("② Pannello 2", "② Panel 2"),
    ("─────── Separatore ───────", "─────── Separator ───────"),
    ("▶  Profilo attivo:  <b>{name}</b>", "▶  Active profile:  <b>{name}</b>"),
    ("▶ Esegui", "▶ Run"),
    ("▶ {action} in corso — profilo: {profile} …", "▶ {action} running — profile: {profile} …"),
    ("● Modificato", "● Modified"),
    ("⚠  Modifiche non salvate", "⚠  Unsaved changes"),
    ("⚠ 'cryptography' non installata.
Solo XOR e Caesar disponibili.
Installa con: pip install cryptography", "⚠ 'cryptography' not installed.
Only XOR and Caesar available.
Install with: pip install cryptography"),
    ("⚠ Con dimensioni specificate viene inserito HTML (<img>): non tutti i renderer Markdown supportano questo formato.", "⚠ When dimensions are specified, HTML is inserted (<img>): not all Markdown renderers support this format."),
    ("⚠ Conflitto con: {action}", "⚠ Conflict with: {action}"),
    ("⚠ Directory non valida", "⚠ Invalid directory"),
    ("⚠ Inserisci il testo da cercare", "⚠ Enter the text to search"),
    ("⚠ Regex non valida: {error}", "⚠ Invalid regex: {error}"),
    ("⚠ ollama non raggiungibile", "⚠ ollama unreachable"),
    ("⚠️ [Magic Comment ignorato: il file root '{file}' non esiste in {dir}]", "[Magic Comment ignored: root file '{file}' not found in {dir}]"),
    ("⚠️ [Magic Comment richiede '{program}', ma nessun profilo di build corrisponde: uso il profilo configurato]", "⚠️ [Magic Comment requests '{program}', but no matching build profile was found: using the configured profile]"),
    ("⚡ Modalità Draft (nessun pdf prodotto)", "⚡ Draft Mode (no PDF)"),
    ("⚡ Modalità Draft: compilazione veloce con output PDF", "⚡ Draft mode: fast compilation with PDF output"),
    ("✅ Salva modifiche negli editor", "✅ Apply changes to editors"),
    ("✏ Chiedi sulla selezione", "✏ Ask about selection"),
    ("✏ Sostituisci questa occorrenza", "✏ Replace this occurrence"),
    ("✏ Sostituisci tutte le occorrenze", "✏ Replace all occurrences"),
    ("✓  Override salvato (sovrascrive il built-in)", "✓  Override saved (overwrites built-in)"),
    ("✓  Profilo salvato", "✓  Profile saved"),
    ("✓ Aperto: {path}", "✓ Opened: {path}"),
    ("✓ Caricato: {path}", "✓ Uploaded: {path}"),
    ("✓ Connesso a {user}@{host}:{port}", "✓ Connected to {user}@{host}:{port}"),
    ("✓ Creato: {path}", "✓ Created: {path}"),
    ("✓ Montata: {path}", "✓ Mounted: {path}"),
    ("✓ Risposta copiata negli appunti", "✓ Response copied to clipboard"),
    ("✓ Share montata con successo:
{path}", "✓ Share mounted successfully:
{path}"),
    ("✓ Share montata in:
{path}

Puoi aprire i file direttamente da quella cartella.", "✓ Share mounted at:
{path}

You can open files directly from that folder."),
    ("✓ Sostituite {count} occorrenze in {files} file", "✓ Replaced {count} occurrence(s) in {files} file(s)"),
    ("✓ {count} occorrenze", "✓ {count} occurrences"),
    ("✓ {matches} corrispondenze", "✓ {matches} matches"),
    ("✓ {matches} corrispondenze in {files} file", "✓ {matches} matches in {files} file(s)"),
    ("✔ Profilo attivo (impostato manualmente)", "✔ Active profile (set manually)"),
    ("✔ Profilo attivo per il file corrente", "✔ Active profile for the current file"),
    ("✕ Annulla", "✕ Cancel"),
    ("✗  Inserisci un nome per il profilo", "✗  Enter a name for the profile"),
    ("✗  PDF non trovato  — profilo: {profile}", "✗  PDF not found  — profile: {profile}"),
    ("✗ Pulisci", "✗ Clear"),
    ("✦ Installa ora", "✦ Install now"),
    ("✨ Genera SQL", "✨ Generate SQL"),
    ("⬇ Esporta…", "⬇ Export…"),
    ("🎨 Colore {color_num}: {count} occorrenze evidenziate", "🎨 Color {color_num}: {count} occurrences highlighted"),
    ("🎨 Tutti i mark rimossi", "🎨 All marks cleared"),
    ("💾  Salva corrente...", "💾  Save current..."),
    ("💾 Salva", "💾 Save"),
    ("💾 Salva immagine…", "💾 Save image…"),
    ("📁 Nuova cartella", "📁 New folder"),
    ("📂  Apri cartella repository", "📂  Open repository folder"),
    ("📂  Carica", "📂  Load"),
    ("📂 Cerca nei file", "📂 Search in files"),
    ("📄 Chiedi sul file", "📄 Ask about file"),
    ("📄 Nuovo file", "📄 New file"),
    ("📊 Column Statistics  (copiato)", "📊 Column Statistics  (copied)"),
    ("📋 Copia", "📋 Copy"),
    ("📋 Copia come CSV", "📋 Copy as CSV"),
    ("📋 Copia output", "📋 Copy output"),
    ("📋 Copia posizione (file:riga)", "📋 Copy position (file:line)"),
    ("📋 Copia testo riga", "📋 Copy line text"),
    ("📋 Copia tutti i risultati", "📋 Copy all results"),
    ("📋 Copia tutto", "📋 Copy all"),
    ("📤 Esporta/Salva come…", "📤 Export/Save as…"),
    ("🔍  Filtra oggetti…", "🔍  Filter objects…"),
    ("🔍 \"{query}\"  ({total} occorrenze in {n_files} file)", "🔍 \"{query}\"  ({total} occurrences in {n_files} files)"),
    ("🔍 \"{query}\" — 1 occorrenza in 1 file", "🔍 \"{query}\" — {total} occurrence in {n_files} file"),
    ("🔍 \"{query}\" — {total} occorrenz{s} in {n_files} file{fs}", "🔍 \"{query}\" — {total} occurrence{s} in {n_files} file{fs}"),
    ("🔍 Cerca nei risultati…", "🔍 Search in results…"),
    ("🔍 Cerca nel documento", "🔍 Search in document"),
    ("🔍 Cerca nel documento aperto…", "🔍 Search in the open document…"),
    ("🔍 Filtra nei risultati", "🔍 Filter results"),
    ("🔍 Filtra risultati…", "🔍 Filter results…"),
    ("🔍 Filtra:", "🔍 Filter:"),
    ("🔍 Ricerca in corso…", "🔍 Searching…"),
    ("🗑  Elimina", "🗑  Delete"),
    ("🗑 Pulisci", "🗑 Clear"),
    ("🗑 Pulisci tutti i risultati", "🗑 Clear all results"),
    ("🪄 [Magic Comment rilevato: compilo file root -> {root}]", "[Magic Comment detected: compiling root file -> {root}]"),
    ("🪄 [Magic Comment: compilo con {program} (profilo: {profile})]", "🪄 [Magic Comment: compiling with {program} (profile: {profile})]"),
];

pub const DE: &[(&str, &str)] = &[
    ("(apri un file per scoprire i task del progetto)", "(Datei öffnen, um Projektaufgaben zu entdecken)"),
    ("(cartella predefinita dati utente)", "(Standard-Benutzerdatenordner)"),
    ("(disabilitato)", "(deaktiviert)"),
    ("(in fondo se nessuna riga è selezionata)", "(at the end if no row is selected)"),
    ("(nessun comando build per questo profilo)", "(kein Build-Befehl für dieses Profil)"),
    ("(nessun comando compile per questo profilo)", "(kein Kompilierbefehl für dieses Profil)"),
    ("(nessun comando run per questo profilo)", "(kein Ausführungsbefehl für dieses Profil)"),
    ("(nessun file aperto — profilo non determinato)", "(keine Datei offen — Profil nicht bestimmt)"),
    ("(nessun profilo)", "(kein Profil)"),
    ("(nessun suggerimento)", "(keine Vorschläge)"),
    ("(nessun task trovato in {dir})", "(no task found in {dir})"),
    ("(nessuna query recente)", "(keine letzten Abfragen)"),
    ("(prime {max_items} righe mostrate)", "(erste {max_items} Zeilen)"),
    ("(solo LaTeX e Markdown)", "(Nur LaTeX und Markdown)"),
    ("(vuoto)", "(leer)"),
    ("+ Accoda", "+ Anhängen"),
    ("+ Nuova…", "+ Neu…"),
    ("+ Separatore", "+ Trennzeichen"),
    ("+Gruppo", "+Group"),
    ("0 match trovati", "0 Treffer gefunden"),
    ("0 risultati per «{query}»", "0 Ergebnisse für «{query}»"),
    ("1 match trovato", "1 Treffer gefunden"),
    ("A capo automatico", "Zeilenumbruch"),
    ("Abbassa sezione", "Abschnitt herabstufen"),
    ("Abilita", "Aktivieren"),
    ("Abilita autobackup periodico", "Periodisches Autobackup aktivieren"),
    ("Abilita autocompletamento", "Autovervollständigung aktivieren"),
    ("Abilita il ragionamento esteso di Claude (Opus 4.7 e Sonnet 4.5-thinking).

Con questa opzione attiva, il modello 'pensa' prima di rispondere:
analizza il problema da più angolazioni e produce risposte più accurate
su matematica, logica, codice complesso e pianificazione.

Svantaggio: usa molti più token e la risposta arriva più lentamente.", "Erweitertes Denken von Claude aktivieren (Opus 4.7 und Sonnet 4.5-thinking).

Mit dieser Option denkt das Modell vor der Antwort:
Es analysiert das Problem aus mehreren Blickwinkeln und liefert genauere Ergebnisse
bei Mathe, Logik, komplexem Code und Planung.

Nachteil: Verbraucht deutlich mehr Token, Antwort kommt langsamer."),
    ("Abilita il rendering di diagrammi Mermaid nei blocchi mermaid)", "Mermaid-Diagramme in mermaid)"),
    ("Abilita intestazione", "Kopfzeile aktivieren"),
    ("Abilita pannello anteprima laterale", "Seitliches Vorschau-Panel aktivieren"),
    ("Abilita piè di pagina", "Fußzeile aktivieren"),
    ("Abilitato", "Aktiviert"),
    ("Accenti internazionali", "Internationale Akzente"),
    ("Adatta alla larghezza", "An Breite anpassen"),
    ("Adatta alla pagina intera", "An ganze Seite anpassen"),
    ("Aggiorna", "Aktualisieren"),
    ("Aggiorna (F5)", "Aktualisieren (F5)"),
    ("Aggiorna albero", "Baum aktualisieren"),
    ("Aggiorna lista", "Liste aktualisieren"),
    ("Aggiorna lista file", "Dateiliste aktualisieren"),
    ("Aggiorna schema", "Schema aktualisieren"),
    ("Aggiunge il testo selezionato (o il file intero se nulla è selezionato)
direttamente nel punto in cui si trova il cursore nel campo di input.

Utile per aggiungere contesto in mezzo a un messaggio già scritto.", "Fügt den ausgewählten Text (oder die gesamte Datei, wenn nichts ausgewählt ist)
direkt an der Cursorposition im Eingabefeld ein.

Nützlich, um Kontext mitten in eine bereits geschriebene Nachricht einzufügen."),
    ("Aggiungi", "Hinzufügen"),
    ("Aggiungi al dizionario", "Zum Wörterbuch hinzufügen"),
    ("Aggiungi alla toolbar", "Add to toolbar"),
    ("Aggiungi commenti magici…", "Magische Kommentare hinzufügen…"),
    ("Aggiungi cursore sopra", "Cursor oben hinzufügen"),
    ("Aggiungi cursore sotto", "Cursor unten hinzufügen"),
    ("Aggiungi file", "Add file"),
    ("Aggiungi file al progetto", "Add file to project"),
    ("Aggiungi file…", "Add file…"),
    ("Aggiungi gruppo", "Add group"),
    ("Aggiungi gruppo…", "Add group…"),
    ("Aggiungi margine verticale per ogni riga", "Vertikalen Abstand pro Zeile hinzufügen"),
    ("Aggiungi nuova riga a fine file", "Neue Zeile am Dateiende hinzufügen"),
    ("Aggiungi riga vuota a fine file", "Neue Zeile am Dateiende hinzufügen"),
    ("Aggiungi/Rimuovi bookmark", "Lesezeichen umschalten"),
    ("Aiuto", "Hilfe"),
    ("Aiuto contestuale", "Kontexthilfe"),
    ("Algoritmo:", "Algorithmus:"),
    ("All'avvio recupera anche il contenuto dei documenti che non erano stati salvati (hot exit).
Il testo digitato non viene mai perso, anche senza Ctrl+S.", "Beim Start wird auch der Inhalt nicht gespeicherter Dokumente wiederhergestellt (Hot Exit).
Keine Arbeit geht verloren, auch ohne Strg+S."),
    ("All'avvio riapre tutti i file che erano aperti nell'ultima sessione.
Solo i file già presenti su disco vengono ripristinati.", "Beim Start werden alle Dateien der letzten Sitzung wieder geöffnet.
Nur Dateien, die noch auf der Festplatte vorhanden sind, werden wiederhergestellt."),
    ("Allinea Tabella", "Tabelle ausrichten"),
    ("Allinea a destra", "Rechtsbündig"),
    ("Allinea a sinistra", "Linksbündig"),
    ("Allineamento colonne:", "Spaltenausrichtung:"),
    ("Allineamento:", "Ausrichtung:"),
    ("Alterna delimitatori matematica", "Mathe-Delimitierer umschalten"),
    ("Altezza:", "Höhe:"),
    ("Altro ▾", "Mehr ▾"),
    ("Ambiente", "Umgebung"),
    ("Ambiente:", "Umgebung:"),
    ("Ambienti", "Umgebungen"),
    ("Ambienti lista", "Listenumgebungen"),
    ("Ambienti tabella", "Tabellenumgebungen"),
    ("Ampiezza della zona di bordo che attiva lo split", "Breite der Randzone, die einen Split auslöst"),
    ("Analizza il codice alla ricerca di bug e propone
la versione corretta con spiegazione degli errori trovati.", "Analysiert den Code auf Fehler und schlägt
die korrigierte Version mit Erklärung der gefundenen Fehler vor."),
    ("Analizza log con AI", "Log mit KI analysieren"),
    ("Analizza questo log di compilazione, spiega gli errori e suggerisci come correggerli.", "Analysiere dieses Kompilierungsprotokoll, erkläre die Fehler und schlage Korrekturen vor."),
    ("Annullata.", "Abgebrochen."),
    ("Anteprima", "Vorschau"),
    ("Anteprima (prime 5 righe):", "Vorschau (erste 5 Zeilen):"),
    ("Anteprima BibTeX", "BibTeX-Vorschau"),
    ("Anteprima HTML", "HTML-Vorschau"),
    ("Anteprima Markdown", "Markdown-Vorschau"),
    ("Anteprima abilitata.", "Vorschau aktiviert."),
    ("Anteprima di stampa", "Druckvorschau"),
    ("Anteprima disabilitata.", "Vorschau deaktiviert."),
    ("Anteprima log:", "Log-Vorschau:"),
    ("Anteprima tabella (prime 10 righe dati)", "Table preview (first 10 data rows)"),
    ("Anteprima testo grezzo (prime 15 righe)", "Raw text preview (first 15 rows)"),
    ("Applica", "Anwenden"),
    ("Applica a tutte le colonne", "Auf alle Spalten anwenden"),
    ("Applica a tutte le righe", "Auf alle Zeilen anwenden"),
    ("Applica font", "Schrift anwenden"),
    ("Apre il terminale di sistema nella cartella del file corrente.
Se nessun file è aperto, usa la cartella di NotePadPQ.", "Öffnet das Systemterminal im Ordner der aktuellen Datei.
Falls keine Datei geöffnet ist, wird der NotePadPQ-Ordner verwendet."),
    ("Apre l'ultima risposta AI in un nuovo tab vuoto.
Contiene il testo completo della risposta, inclusi spiegazione e codice.", "Öffnet die letzte KI-Antwort in einem neuen leeren Tab.
Enthält den vollständigen Antworttext einschließlich Erklärung und Code."),
    ("Apre la pagina Wikipedia completa nel browser predefinito", "Vollständige Wikipedia-Seite im Standardbrowser öffnen"),
    ("Apre un menu con altre azioni contestuali:
Ottimizza, Test unitari, Review, Traduci commenti…", "Öffnet ein Menü mit weiteren Kontextaktionen:
Optimieren, Unit-Tests, Review, Kommentare übersetzen…"),
    ("Apri", "Öffnen"),
    ("Apri PDF", "PDF öffnen"),
    ("Apri PDF…", "PDF öffnen…"),
    ("Apri come testo", "Als Text öffnen"),
    ("Apri directory contenente", "Enthaltenden Ordner öffnen"),
    ("Apri documento rich text", "Rich-Text-Dokument öffnen"),
    ("Apri documento…", "Dokument öffnen…"),
    ("Apri file selezionato", "Ausgewählte Datei öffnen"),
    ("Apri foglio di calcolo", "Tabelle öffnen"),
    ("Apri foglio...", "Tabelle öffnen..."),
    ("Apri il PDF generato nel pannello anteprima", "Erzeugtes PDF im Vorschaufenster öffnen"),
    ("Apri il PDF nel pannello web Qt integrato (modalità browser)", "PDF im eingebetteten Qt-Web-Panel öffnen (Browser-Modus)"),
    ("Apri le impostazioni per configurare le chiavi API.
Ogni provider (Anthropic, OpenAI, Gemini) richiede una chiave separata.
Per Ollama non serve nessuna chiave.", "Einstellungen für API-Schlüssel öffnen.
Jeder Anbieter (Anthropic, OpenAI, Gemini) benötigt einen separaten Schlüssel.
Für Ollama ist kein Schlüssel erforderlich."),
    ("Apri nel browser", "Im Browser öffnen"),
    ("Apri progetto", "Open project"),
    ("Apri progetto…", "Open project…"),
    ("Apri terminale qui", "Terminal hier öffnen"),
    ("Apri un file .bib per usare questo comando.", "Öffne eine .bib-Datei, um diesen Befehl zu verwenden."),
    ("Apri un file per attivare il profilo di compilazione", "Datei öffnen, um das Build-Profil zu aktivieren"),
    ("Apri un nuovo tab di query", "Open a new query tab"),
    ("Apri un terminale sotto l'output di compilazione", "Terminal unter der Kompilierungsausgabe öffnen"),
    ("Apri...", "Öffnen..."),
    ("Apri/chiudi il campo System Prompt.

Il system prompt è una istruzione permanente che il modello segue
per tutta la conversazione, prima di qualsiasi messaggio dell'utente.

Esempi utili:
  • «Rispondi sempre in italiano»
  • «Sei un esperto di Python. Sii conciso.»
  • «Non usare mai elenchi puntati nelle risposte»", "System-Prompt-Feld öffnen/schließen.

Der System-Prompt ist eine dauerhafte Anweisung, die das Modell
durch das gesamte Gespräch befolgt, vor jeder Benutzernachricht.

Nützliche Beispiele:
  • «Antworte immer auf Deutsch»
  • «Du bist ein Python-Experte. Sei prägnant.»
  • «Verwende niemals Aufzählungszeichen»"),
    ("Apri: {name}", "Open: {name}"),
    ("Arabo", "Arabic"),
    ("Arancione", "Orange"),
    ("Aspetto", "Erscheinungsbild"),
    ("Assegna", "Zuweisen"),
    ("Attenua il testo fuori dal paragrafo corrente per aiutare la concentrazione", "Text außerhalb des aktuellen Absatzes abdunkeln"),
    ("Attenua il testo fuori dal paragrafo corrente. Attivabile dal menu Documento.", "Text außerhalb des aktuellen Absatzes abdunkeln. Im Menü Dokument umschaltbar."),
    ("Attiva automaticamente", "Automatisch aktivieren"),
    ("Attiva dopo:", "Auslösen nach:"),
    ("Attiva tail mode: scorrimento automatico a fine output", "Tail-Modus: automatisch zum Ende der Ausgabe scrollen"),
    ("Attiva/disattiva la sincronizzazione navigazione PDF ↔ TeX", "PDF ↔ TeX-Navigationssynchronisierung ein-/ausschalten"),
    ("Aumenta indentazione", "Einzug vergrößern"),
    ("Aumenta zoom (+25%)", "Vergrößern (+25%)"),
    ("Auto-chiusura parentesi/virgolette", "Klammern/Anführungszeichen autom. schließen"),
    ("Auto-indenta su incolla", "Auto-Einrückung beim Einfügen"),
    ("Auto-salvataggio", "Auto-Speichern"),
    ("Autobackup automatico", "Automatisches Backup"),
    ("Autocompletamento", "Autovervollständigung"),
    ("Automatico (rileva il terminale installato)", "Automatisch (erkennt das installierte Terminal)"),
    ("Autore", "Autor"),
    ("Avanti", "Vorwärts"),
    ("Avanzate", "Erweitert"),
    ("Avvia la ricerca nei file della cartella selezionata", "Suche in Dateien des ausgewählten Ordners starten"),
    ("Avvia la ricerca nel documento aperto nell'editor corrente.
I risultati vengono aggiunti all'albero e sostituiscono quelli precedenti.
Funziona come il 'Trova tutto' ma integrato in questo pannello.", "Suche im aktuell geöffneten Dokument starten.
Ergebnisse ersetzen die vorherigen.
Funktioniert wie 'Alle suchen', aber in diesem Bereich integriert."),
    ("Avvia la ricerca su Wikipedia", "Auf Wikipedia suchen"),
    ("Avvio: {command}", "Startet: {command}"),
    ("Avvisi", "Warnungen"),
    ("Avviso formattazione", "Formatierungswarnung"),
    ("Avvolgi in Ambiente...", "In Umgebung einbetten..."),
    ("Avvolgi in ambiente", "In Umgebung einbetten"),
    ("Avvolgi selezione", "Auswahl umschließen"),
    ("Azione", "Aktion"),
    ("Backup automatico non riuscito per {path}: {error}", "Automatisches Backup fuer {path} fehlgeschlagen: {error}"),
    ("Barra degli strumenti", "Symbolleiste"),
    ("Barra di ricerca rapida", "Schnellsuche-Leiste"),
    ("Barra di stato", "Statusleiste"),
    ("Barra verticale  |", "Senkrechter Strich  |"),
    ("Barrato", "Durchgestrichen"),
    ("BibTeX Wizard", "BibTeX-Assistent"),
    ("BibTeX Wizard...", "BibTeX-Assistent..."),
    ("Bibliografia", "Bibliographie"),
    ("Binario", "Binär"),
    ("Binario:", "Binär:"),
    ("Blocco di codice", "Code-Block"),
    ("Blu", "Blau"),
    ("Bookmark precedente", "Vorheriges Lesezeichen"),
    ("Bordo destro (ultima colonna):", "Rechter Rand (letzte Spalte):"),
    ("Bordo inferiore (ultima riga)", "Unterer Rand (letzte Zeile)"),
    ("Bordo sinistro:", "Linker Rand:"),
    ("Bordo superiore", "Oberer Rand"),
    ("Build", "Erstellen"),
    ("C  —  centro adattivo  [tabulary]", "C  —  adaptiv zentriert  [tabulary]"),
    ("CARATTERI BASE
.       Qualsiasi carattere (tranne \\n)
\\d      Cifra [0-9]
\\D      Non-cifra
\\w      Parola [a-zA-Z0-9_]
\\W      Non-parola
\\s      Spazio bianco
\\S      Non-spazio
\\b      Confine di parola
\\B      Non-confine

QUANTIFICATORI
*       0 o più (greedy)
+       1 o più (greedy)
?       0 o 1 (greedy)
*?      0 o più (lazy)
+?      1 o più (lazy)
{n}     Esattamente n volte
{n,m}   Da n a m volte

ANCORE
^       Inizio riga/stringa
$       Fine riga/stringa
\\A      Inizio stringa
\\Z      Fine stringa

GRUPPI
(...)       Gruppo di cattura
(?:...)     Gruppo non catturante
(?P<n>...)  Gruppo con nome n
(?=...)     Lookahead positivo
(?!...)     Lookahead negativo
(?<=...)    Lookbehind positivo
(?<!...)    Lookbehind negativo

CLASSI
[abc]   a, b o c
[^abc]  Non a, b o c
[a-z]   Da a a z
[\\d\\w]  Cifre e parole

SOSTITUZIONE
\\1, \\2  Gruppo catturato per numero
\\g<n>   Gruppo catturato per nome n", "BASIC CHARACTERS
.       Any character (except \\n)
\\d      Digit [0-9]
\\D      Non-digit
\\w      Word char [a-zA-Z0-9_]
\\W      Non-word char
\\s      Whitespace
\\S      Non-whitespace
\\b      Word boundary
\\B      Non-boundary

QUANTIFIERS
*       0 or more (greedy)
+       1 or more (greedy)
?       0 or 1 (greedy)
*?      0 or more (lazy)
+?      1 or more (lazy)
{n}     Exactly n times
{n,m}   Between n and m times

ANCHORS
^       Line/string start
$       Line/string end
\\A      String start
\\Z      String end

GROUPS
(...)       Capturing group
(?:...)     Non-capturing group
(?P<n>...)  Named group n
(?=...)     Positive lookahead
(?!...)     Negative lookahead
(?<=...)    Positive lookbehind
(?<!...)    Negative lookbehind

CHARACTER CLASSES
[abc]   a, b or c
[^abc]  Not a, b or c
[a-z]   From a to z
[\\d\\w]  Digits and word chars

REPLACEMENT
\\1, \\2  Captured group by number
\\g<n>   Captured group by name n"),
    ("CJK (comuni)", "CJK (common)"),
    ("Campo di input del messaggio.
Puoi scrivere liberamente oppure usare i pulsanti sopra
per inserire automaticamente il codice come contesto.

Ctrl+Invio — invia il messaggio", "Nachrichten-Eingabefeld.
Sie können frei schreiben oder die Schaltflächen oben verwenden,
um Code automatisch als Kontext einzufügen.

Strg+Eingabe — Nachricht senden"),
    ("Campo di ricerca. Inserisci il testo da cercare.
Puoi usare espressioni regolari se l'opzione è attiva.", "Suchfeld. Geben Sie den zu suchenden Text ein.
Regulare Ausdrücke werden unterstützt, wenn die Option aktiviert ist."),
    ("Cancella cronologia", "Verlauf löschen"),
    ("Cancella tutta la cronologia della conversazione e riparte da zero.
L'AI non ricorderà i messaggi precedenti dopo questa azione.", "Löscht den gesamten Gesprächsverlauf und beginnt von vorne.
Die KI wird sich nach dieser Aktion nicht mehr an frühere Nachrichten erinnern."),
    ("Capitolo", "Kapitel"),
    ("Capitolo *", "Kapitel *"),
    ("Caption tabella", "Tabellenunterschrift"),
    ("Caption:", "Beschriftung:"),
    ("Carattere:", "Schriftart:"),
    ("Carica macro...", "Makro laden..."),
    ("Carica su FTP", "Auf FTP hochladen"),
    ("Caricamento…", "Wird geladen…"),
    ("Caricato solo il foglio attivo: «{sheet}».
Il supporto multi-foglio non è ancora disponibile.", "Only the active sheet was loaded: «{sheet}».
Multi-sheet support is not yet available."),
    ("Caricato solo il primo foglio: «{sheet}».
Il supporto multi-foglio non è ancora disponibile.", "Only the first sheet was loaded: «{sheet}».
Multi-sheet support is not yet available."),
    ("Cartella backup:", "Backup-Ordner:"),
    ("Cartella in cui cercare i file", "Ordner, in dem nach Dateien gesucht werden soll"),
    ("Cartella radice corrente", "Aktueller Wurzelordner"),
    ("Cartella superiore", "Übergeordneter Ordner"),
    ("Centra", "Zentrieren"),
    ("Centra orizzontalmente", "Horizontal zentrieren"),
    ("Centro", "Mitte"),
    ("Cerca", "Suchen"),
    ("Cerca (es. 'arrow', 'euro', U+20AC)…", "Search (e.g. 'arrow', 'euro', U+20AC)…"),
    ("Cerca DOI", "DOI suchen"),
    ("Cerca PQ", "Suche PQ"),
    ("Cerca anche nelle sottodirectory in modo ricorsivo", "Rekursiv in Unterordnern suchen"),
    ("Cerca automaticamente mentre digiti (debounce 300 ms).
Disattiva per cercare solo con Invio / pulsante.", "Automatisch suchen beim Tippen (300 ms Verzögerung).
Deaktivieren, um nur mit Enter / Schaltfläche zu suchen."),
    ("Cerca azione...", "Search action..."),
    ("Cerca circolare", "Am Anfang fortsetzen"),
    ("Cerca comando…", "Befehl suchen…"),
    ("Cerca e Sostituisci nei documenti aperti", "Suchen  Ersetzen in offenen Dokumenten"),
    ("Cerca e Sostituisci nella directory...", "Suchen  Ersetzen im Ordner..."),
    ("Cerca file aperto… (>comando  :riga  @simbolo)", "Search open file… (>command  :line  @symbol)"),
    ("Cerca il testo in tutti i documenti aperti", "Text in allen geöffneten Dokumenten suchen"),
    ("Cerca in più file in una directory.
Specifica la directory base, un pattern glob opzionale e le opzioni.", "In mehreren Dateien eines Verzeichnisses suchen."),
    ("Cerca in tutti i documenti aperti", "In allen offenen Dokumenten suchen"),
    ("Cerca in tutti i file che corrispondono al pattern glob nella directory specificata.", "In allen passenden Dateien suchen."),
    ("Cerca nei file", "Dateien durchsuchen"),
    ("Cerca nel documento (Ctrl+F)", "Im Dokument suchen (Strg+F)"),
    ("Cerca precedente", "Vorheriges suchen"),
    ("Cerca ricorsivamente nelle sottodirectory.", "In Unterverzeichnissen rekursiv suchen."),
    ("Cerca solo nel testo attualmente selezionato nell'editor.", "Nur im aktuell ausgewählten Text suchen."),
    ("Cerca solo parole intere (es: \"il\" non trova \"filo\")", "Nur ganze Wörter suchen (z.B. \"der\" nicht \"oder\")"),
    ("Cerca solo parole intere (word boundary).
Es: 'foo' non trova 'foobar' né 'barfoo', ma solo 'foo' come parola isolata.", "Nur ganze Wörter suchen (Wortgrenzen).
Bsp: 'foo' findet weder 'foobar' noch 'barfoo', nur 'foo' als eigenständiges Wort."),
    ("Cerca su Wikipedia…", "Auf Wikipedia suchen…"),
    ("Cerca successivo", "Weitersuchen"),
    ("Cerca su…", "Suchen auf…"),
    ("Cerca un argomento nel manuale…", "Thema im Handbuch suchen…"),
    ("Cerca usando un'espressione regolare (regex Python)", "Mit einem regulären Ausdruck suchen (Python-Regex)"),
    ("Cerca verso il basso (↓)", "Vorwärts suchen (↓)"),
    ("Cerca verso l'alto (↑)", "Rückwärts suchen (↑)"),
    ("Cerca...", "Suchen..."),
    ("Cerca:", "Suchen:"),
    ("Cerca: \"{query}\" — {total} occorrenz{suffix}  in {file_count} fil{file_suffix}", "Search: \"{query}\" — {total} occurrence{suffix}  in {file_count} file{file_suffix}"),
    ("Cerca…", "Search…"),
    ("Chiave di citazione:", "Zitierschlüssel:"),
    ("Chiave di riferimento:", "Referenzschlüssel:"),
    ("Chiave label:", "Label-Schlüssel:"),
    ("Chiavi duplicate: {keys}", "Doppelte Schlüssel: {keys}"),
    ("Chiede all'AI di riscrivere il codice migliorando
leggibilità e struttura senza cambiare il comportamento.", "Bittet die KI, den Code zu überarbeiten und
Lesbarkeit und Struktur zu verbessern, ohne das Verhalten zu ändern."),
    ("Chiedi all'AI", "KI fragen"),
    ("Chiedi sul file corrente", "Über aktuelle Datei fragen"),
    ("Chiedi sulla selezione", "Über Auswahl fragen"),
    ("Chiudere tutti i {count} file aperti?", "Alle {count} geöffneten Dateien schließen?"),
    ("Chiudi", "Schließen"),
    ("Chiudi (Esc)", "Schließen (Esc)"),
    ("Chiudi gli altri", "Andere schließen"),
    ("Chiudi il tab", "Tab schließen"),
    ("Chiudi pannello", "Bereich schließen"),
    ("Chiudi split view", "Geteilte Ansicht schließen"),
    ("Chiudi tutto", "Alle schließen"),
    ("ChkTeX automatico al salvataggio", "Automatisches ChkTeX beim Speichern"),
    ("ChkTeX non disponibile: installa chktex per il linting automatico.", "ChkTeX ist nicht verfügbar: chktex für das automatische Linting installieren."),
    ("ChkTeX: nessun avviso", "ChkTeX: keine Warnungen"),
    ("ChkTeX: {count} avvisi ({errors} errori)", "ChkTeX: {count} Warnungen ({errors} Fehler)"),
    ("Ci sono modifiche non salvate al profilo corrente. Chiudere senza salvare?", "Es gibt nicht gespeicherte Änderungen am aktuellen Profil. Ohne Speichern schließen?"),
    ("Cifra testo selezionato…", "Ausgewählten Text verschlüsseln…"),
    ("Cifra/Decifra", "Verschlüsseln/Entschlüsseln"),
    ("Cifratura", "Verschlüsselung"),
    ("Cifratura AES-256-GCM, ChaCha20-Poly1305, AES-256/128-CBC, 3DES, DES, XOR e Caesar cipher sul testo selezionato.", "AES-256-GCM, ChaCha20-Poly1305, AES-256/128-CBC, 3DES, DES, XOR und Caesar-Verschlüsselung für ausgewählten Text."),
    ("Cirillico", "Cyrillic"),
    ("Cita / Bib", "Zitieren / Bib"),
    ("Citazione", "Zitat"),
    ("Clona documento", "Dokument klonen"),
    ("Codice generato", "Generierter Code"),
    ("Codice inline", "Inline-Code"),
    ("Codice sorgente su GitHub", "Quellcode auf GitHub"),
    ("Codifica impostata a {encoding}.", "Kodierung auf {encoding} gesetzt."),
    ("Codifica predefinita", "Standardcodierung"),
    ("Col", "Sp"),
    ("Col {n}", "Sp. {n}"),
    ("Colonna (0 = disabilitata):", "Spalte (0 = deaktiviert):"),
    ("Colonna:", "Spalte:"),
    ("Colonne", "Spalten"),
    ("Colonne:", "Spalten:"),
    ("Column editor…", "Spalteneditor…"),
    ("Comando", "Befehl"),
    ("Comando custom:", "Benutzerdefinierter Befehl:"),
    ("Comando da eseguire (es. make test, npm run build, pytest)", "Befehl zum Ausführen (z.B. make test, npm run build, pytest)"),
    ("Comando personalizzato. {DIR} viene sostituito con la cartella del file corrente.
Esempio: xterm -e 'cd {DIR}; exec zsh'", "Benutzerdefinierter Befehl. {DIR} wird durch den Ordner der aktuellen Datei ersetzt.
Beispiel: xterm -e 'cd {DIR}; exec zsh'"),
    ("Commenta riga(e)", "Zeile(n) auskommentieren"),
    ("Commenta/Decommenta riga", "Kommentar umschalten"),
    ("Commenti di revisione (changes)", "Revisionskommentare (changes)"),
    ("Compila", "Kompilieren"),
    ("Compila LaTeX nell'anteprima", "LaTeX in der Vorschau kompilieren"),
    ("Compila al salvataggio", "Beim Speichern kompilieren"),
    ("Compila durante la modifica", "Beim Bearbeiten kompilieren"),
    ("Compila e mostra", "Erstellen und anzeigen"),
    ("Compila quando cambiano file del progetto", "Kompilieren bei Änderungen an Projektdateien"),
    ("Compila/Esegui", "Erstellen/Ausführen"),
    ("Compilazione", "Erstellen"),
    ("Compilazione LaTeX non riuscita:
{message}", "LaTeX-Kompilierung fehlgeschlagen:
{message}"),
    ("Compilazione completata, ma il PDF non è stato trovato.", "Kompilierung abgeschlossen, aber die PDF wurde nicht gefunden."),
    ("Completato con successo ({seconds}s).", "Erfolgreich abgeschlossen ({seconds}s)."),
    ("Conferma chiusura di più file", "Schließen mehrerer Dateien bestätigen"),
    ("Conferma eliminazione", "Confirm deletion"),
    ("Conferma sostituzione globale", "Alle ersetzen bestätigen"),
    ("Conferma sostituzione in tutti i file", "In allen Dateien ersetzen bestätigen"),
    ("Configurazione profilo", "Profilkonfiguration"),
    ("Confronta con file salvato", "Mit gespeicherter Datei vergleichen"),
    ("Confronta differenze", "Änderungen vergleichen"),
    ("Confronta due testi con evidenziazione delle differenze e merge interattivo.", "Vergleicht zwei Texte mit Unterschied-Hervorhebung und interaktivem Merge."),
    ("Confronta e unisci…", "Vergleichen  Zusammenführen…"),
    ("Confronta file...", "Dateien vergleichen..."),
    ("Connessione a {host}…", "Verbindung zu {host}…"),
    ("Connessioni salvate", "Gespeicherte Verbindungen"),
    ("Connessioni salvate…", "Gespeicherte Verbindungen…"),
    ("Connetti", "Verbinden"),
    ("Conta le celle con valore numerico
Es: =COUNT(A1:A50)", "Count cells with numeric value
Ex: =COUNT(A1:A50)"),
    ("Conta righe", "Zeilen zählen"),
    ("Conteggio", "Anzahl"),
    ("Conteggio parole", "Wortzahl"),
    ("Contesto", "Kontext"),
    ("Controlla aggiornamenti all'avvio", "Beim Start nach Updates suchen"),
    ("Controlla aggiornamenti...", "Nach Updates suchen..."),
    ("Controlla chiavi duplicate", "Doppelte Schlüssel prüfen"),
    ("Controllo Ortografico", "Rechtschreibprüfung"),
    ("Controllo ortografico attivato", "Rechtschreibprüfung aktiviert"),
    ("Controllo ortografico completato.", "Rechtschreibprüfung abgeschlossen."),
    ("Controllo ortografico disattivato", "Rechtschreibprüfung deaktiviert"),
    ("Controllo ortografico: {count} errori rimanenti.", "Rechtschreibprüfung: {count} Fehler verbleibend."),
    ("Converte il foglio in tabella Markdown", "Convert sheet to Markdown table"),
    ("Converti automaticamente virgolette in tipografiche (“”), -- in — e ... in …", "Anführungszeichen automatisch in typografische („“) umwandeln, -- in — und ... in …"),
    ("Converti automaticamente virgolette in tipografiche, trattini doppi in em dash e tre punti in ellissi", "Konvertiert automatisch Anführungszeichen, Bindestriche zu Gedankenstrich und Punkte zu Ellipse"),
    ("Converti in tabella", "In Tabelle umwandeln"),
    ("Converti spazi in tab", "Leerzeichen in Tabulatoren umwandeln"),
    ("Converti tab in spazi", "Tabulatoren in Leerzeichen umwandeln"),
    ("Converti testo", "Text konvertieren"),
    ("Converti testo…", "Text konvertieren…"),
    ("Convertitore numeri", "Zahlenkonverter"),
    ("Convertitore numeri...", "Zahlenkonverter..."),
    ("Copia", "Kopieren"),
    ("Copia a Destra ⮕", "Copy to Right ⮕"),
    ("Copia nome", "Name kopieren"),
    ("Copia nome file", "Dateinamen kopieren"),
    ("Copia nome tabella", "Tabellennamen kopieren"),
    ("Copia pattern", "Muster kopieren"),
    ("Copia percorso", "Pfad kopieren"),
    ("Copia percorso file", "Dateipfad kopieren"),
    ("Correggi bug", "Bug beheben"),
    ("Corsivo", "Kursiv"),
    ("Costo stimato per 1 milione di token in input e output.
Il costo effettivo dipende dalla lunghezza della conversazione.", "Geschätzte Kosten pro 1 Million Token (Eingabe und Ausgabe).
Die tatsächlichen Kosten hängen von der Gesprächslänge ab."),
    ("Crea backup al salvataggio (.bak)", "Backup beim Speichern erstellen (.bak)"),
    ("Crea backup prima del salvataggio", "Vor dem Speichern Backup erstellen"),
    ("Crea grafico", "Diagramm erstellen"),
    ("Crea periodicamente copie di backup con timestamp nella cartella specificata.
Le copie vengono nominate con data e ora per poter tornare a versioni precedenti.", "Erstellt periodisch Backup-Kopien mit Zeitstempel im angegebenen Ordner.
Kopien sind mit Datum und Uhrzeit benannt, um zu früheren Versionen zurückzukehren."),
    ("Crea prima un gruppo con il pulsante '+Gruppo'.", "First create a group with the '+Group' button."),
    ("Crea un grafico dalla selezione corrente", "Create a chart from the current selection"),
    ("Creato:", "Erstellt:"),
    ("Creazione fallita:
{error}", "Ordner erstellen fehlgeschlagen:
{error}"),
    ("Creazione file fallita:
{error}", "Datei erstellen fehlgeschlagen:
{error}"),
    ("Cronologia", "Verlauf"),
    ("Cronologia appunti", "Zwischenablage-Verlauf"),
    ("Cronologia appunti: mantiene gli ultimi 50 testi copiati con anteprima, ricerca e incolla rapido nell'editor.", "Verlauf der Zwischenablage: speichert die letzten 50 kopierten Texte mit Vorschau, Suche und schnellem Einfügen."),
    ("Cronologia della conversazione con l'AI.", "Gesprächsverlauf mit der KI."),
    ("Da quale tema:", "From which theme:"),
    ("Data", "Datum"),
    ("Database", "Datenbank"),
    ("Database:", "Datenbank:"),
    ("Decifra testo selezionato…", "Ausgewählten Text entschlüsseln…"),
    ("Decifratura", "Entschlüsselung"),
    ("Decifratura fallita:
{error}

Verifica password e algoritmo.", "Entschlüsselung fehlgeschlagen:
{error}

Passwort und Algorithmus prüfen."),
    ("Decimale", "Dezimal"),
    ("Decimale:", "Dezimal:"),
    ("Decommenta riga(e)", "Zeile(n) einkommentieren"),
    ("Destra", "Rechts"),
    ("Destra:", "Rechts:"),
    ("Dettagli connessione", "Verbindungsdetails"),
    ("Deviazione standard", "Standardabweichung"),
    ("Diacritici", "Diacritics"),
    ("Diagnostica", "Diagnose"),
    ("Didascalia (opzionale)", "Beschriftung (optional)"),
    ("Didascalia breve (per il sommario figure)", "Kurzbeschriftung (für Abbildungsverzeichnis)"),
    ("Didascalia:", "Beschriftung:"),
    ("Differenze trovate: {n}", "Unterschiede gefunden: {n}"),
    ("Dimensione", "Größe"),
    ("Dimensione font", "Schriftgröße"),
    ("Dimensione tab", "Tabulatorgröße"),
    ("Dimensione tab:", "Tab-Größe:"),
    ("Dimensione testo", "Textgröße"),
    ("Dimensione:", "Größe:"),
    ("Diminuisci indentazione", "Einzug verkleinern"),
    ("Directory base da cui partire con la ricerca.
Usa il pulsante … per sfogliare.", "Basisverzeichnis für die Suche."),
    ("Directory di lavoro", "Arbeitsverzeichnis"),
    ("Directory padre", "Übergeordnetes Verzeichnis"),
    ("Directory remota:", "Remote-Verzeichnis:"),
    ("Directory:", "Verzeichnis:"),
    ("Disabilita", "Deaktivieren"),
    ("Disabilitata", "Deaktiviert"),
    ("Disconnesso", "Getrennt"),
    ("Disconnetti", "Trennen"),
    ("Disinstalla", "Deinstallieren"),
    ("Distingui maiuscole/minuscole", "Groß-/Kleinschreibung beachten"),
    ("Dividi l'editor trascinando i file sui bordi", "Editor durch Ziehen von Dateien an Rändern teilen"),
    ("Dividi vista (sinistra/destra)", "Ansicht teilen (Links/Rechts)"),
    ("Dividi vista (sopra/sotto)", "Ansicht teilen (Oben/Unten)"),
    ("Dizionari API per linguaggio", "Sprach-API-Wörterbücher"),
    ("Documento", "Dokument"),
    ("Documento / Riga", "Dokument / Zeile"),
    ("Dominio/Workgroup:", "Domäne/Arbeitsgruppe:"),
    ("Doppio clic per incollare nell'editor", "Doppelklick zum Einfügen in den Editor"),
    ("Doppio clic su una cella per modificarla: verrà generato e applicato un UPDATE.", "Doppelklicken Sie auf eine Zelle, um sie zu bearbeiten: ein UPDATE wird erzeugt und angewendet."),
    ("Download Jodit fallito:
{exc}

Controlla la connessione internet.", "Jodit-Download fehlgeschlagen:
{exc}

Bitte Internetverbindung prüfen."),
    ("Download editor Jodit in corso…", "Jodit-Editor wird heruntergeladen…"),
    ("Download fallito:
{error}", "Download fehlgeschlagen:
{error}"),
    ("Download {path}…", "Herunterladen {path}…"),
    ("Driver mancante", "Fehlender Treiber"),
    ("Ebraico", "Hebrew"),
    ("Editor Rich Text", "Rich-Text-Editor"),
    ("Editor scorciatoie...", "Tastenkombinationen bearbeiten..."),
    ("Editor tema non disponibile in questa versione.", "Der Design-Editor ist in dieser Version nicht verfügbar."),
    ("Editor tiling", "Editor-Tiling"),
    ("Elenco dei comandi...", "Befehlsliste..."),
    ("Elenco {path}…", "Liste {path}…"),
    ("Elimina", "Löschen"),
    ("Elimina colonna", "Spalte löschen"),
    ("Elimina i file ausiliari del progetto corrente", "Löscht die Hilfsdateien des aktuellen Projekts"),
    ("Elimina le righe selezionate", "Delete selected rows"),
    ("Elimina profilo", "Profil löschen"),
    ("Elimina riga", "Zeile löschen"),
    ("Elimina sessione", "Sitzung löschen"),
    ("Eliminare definitivamente \"{name}\"?", "\"{name}\" unwiderruflich löschen?"),
    ("Eliminare la connessione \"{name}\"?", "Verbindung \"{name}\" löschen?"),
    ("Eliminare la sessione '{name}'?", "Sitzung '{name}' löschen?"),
    ("Eliminare {kind} '{name}'?
L'operazione non è reversibile.", "Delete {kind} '{name}'?
This operation cannot be undone."),
    ("Eliminare «{name}» dal server?", "«{name}» vom Server löschen?"),
    ("Eliminazione fallita:
{error}", "Löschen fehlgeschlagen:
{error}"),
    ("Emoji comuni", "Common emoji"),
    ("Emoji viso/persone", "Face/people emoji"),
    ("Encoding e fine riga", "Codierung und Zeilenende"),
    ("Encoding predefinito:", "Standardcodierung:"),
    ("Entità", "Entity"),
    ("Errore", "Fehler"),
    ("Errore caricamento foglio", "Sheet load error"),
    ("Errore caricamento plugin \"{name}\":
{error}", "Fehler beim Laden der Erweiterung \"{name}\":
{error}"),
    ("Errore cifratura", "Verschlüsselungsfehler"),
    ("Errore connessione", "Verbindungsfehler"),
    ("Errore decifratura", "Entschlüsselungsfehler"),
    ("Errore di connessione:
{error}", "Verbindungsfehler:
{error}"),
    ("Errore di lettura: {error}", "Lesefehler: {error}"),
    ("Errore download", "Download-Fehler"),
    ("Errore export", "Exportfehler"),
    ("Errore lettura directory", "Verzeichnis-Lesefehler"),
    ("Errore nel salvare {path}: {error}", "Fehler beim Speichern von {path}: {error}"),
    ("Errore precedente", "Vorheriger Fehler"),
    ("Errore salvataggio", "Save error"),
    ("Errore sincronizzazione: {error}", "Sync-Fehler: {error}"),
    ("Errore sostituzione: {error}", "Ersetzungsfehler: {error}"),
    ("Errore successivo", "Nächster Fehler"),
    ("Errore:", "Fehler:"),
    ("Errore: {error}", "Fehler: {error}"),
    ("Errori", "Fehler"),
    ("Errori di compilazione", "Kompilierfehler"),
    ("Errori rimanenti: {count}", "Verbleibende Fehler: {count}"),
    ("Errori unificati (LSP + Build)", "Vereinheitlichte Fehler (LSP + Build)"),
    ("Es. «Mostra i 10 clienti con più ordini nell'ultimo mese»", "E.g. «Show the 10 customers with most orders in the last month»"),
    ("Esadecimale", "Hexadezimal"),
    ("Esadecimale:", "Hexadezimal:"),
    ("Esci", "Beenden"),
    ("Esci senza distrazioni", "Ablenkungsfrei beenden"),
    ("Esecuzione…", "Wird ausgeführt…"),
    ("Esegue automaticamente makeindex, makeglossaries e nomencl durante Build", "Führt makeindex, makeglossaries und nomencl automatisch während des Builds aus"),
    ("Esegui", "Ausführen"),
    ("Esegui (F5)", "Ausführen (F5)"),
    ("Esegui automaticamente i tool ausiliari LaTeX", "LaTeX-Hilfsprogramme automatisch ausführen"),
    ("Esegui automaticamente il build al salvataggio del file", "Build-Befehl beim Speichern einer Datei automatisch ausführen"),
    ("Esegui il build LaTeX dopo una breve pausa nella digitazione", "LaTeX-Build nach einer kurzen Pause beim Tippen ausführen"),
    ("Esegui macro", "Makro abspielen"),
    ("Esegui macro N volte", "Makro N-mal ausführen"),
    ("Esegui macro N volte...", "Makro N-mal ausführen..."),
    ("Esegui prima una ricerca.", "Führen Sie zuerst eine Suche durch."),
    ("Esegui una ricerca nel documento aperto nell'editor corrente.
I risultati trovati vengono elencati nell'albero qui sotto.
Puoi scegliere la modalità: testo normale, espressione regolare (.*) o SQL LIKE (%LIKE%).
Premere Invio o il pulsante 'Cerca' per avviare la ricerca.", "Suche im aktuell geöffneten Dokument im Editor.
Ergebnisse werden in der Baumstruktur unten aufgelistet.
Modus wählen: einfacher Text, regulärer Ausdruck (.*) oder SQL LIKE (%LIKE%).
Eingabetaste oder Schaltfläche 'Suchen' drücken, um die Suche zu starten."),
    ("Esporta PDF", "Als PDF exportieren"),
    ("Esporta anteprima come HTML...", "Vorschau als HTML exportieren..."),
    ("Esporta come HTML", "Als HTML exportieren"),
    ("Esporta come PDF", "Export as PDF"),
    ("Esporta come PDF Formattato", "Als formatiertes PDF exportieren"),
    ("Esporta come…", "Exportieren als…"),
    ("Esporta il foglio corrente come PDF", "Export current sheet as PDF"),
    ("Esporta risultati", "Ergebnisse exportieren"),
    ("Esporta tabella…", "Tabelle exportieren…"),
    ("Esporta tema JSON...", "JSON-Design exportieren..."),
    ("Esportate {n} righe", "{n} Zeilen exportiert"),
    ("Esportazione PDF fallita.", "PDF-Export fehlgeschlagen."),
    ("Esportazione come testo semplice, la formattazione andrà persa. Continuare?", "Als reinen Text exportieren, Formatierung geht verloren. Fortfahren?"),
    ("Esportazione completata: {path}", "Export abgeschlossen: {path}"),
    ("Espressione regolare", "Regulärer Ausdruck"),
    ("Espressione regolare (Python re):
  .       qualsiasi carattere
  \\d      cifra  |  \\w  parola  |  \\s  spazio
  *       0 o più  |  +  1 o più  |  ?  0 o 1
  ^       inizio riga  |  $  fine riga
  [abc]   classe caratteri  |  [^abc]  negazione
  (...)   gruppo  |  (?:...)  gruppo non catturante
  \\1      riferimento al gruppo 1
  a|b     alternativa (a oppure b)
  \\b      confine di parola

Nel campo Sostituisci: \\1 \\2 ... per i gruppi catturati", "Regulärer Ausdruck (Python re):
  .       beliebiges Zeichen
  \\d      Ziffer  |  \\w  Wortzeichen  |  \\s  Leerzeichen
  *       0 oder mehr  |  +  1 oder mehr  |  ?  0 oder 1
  ^       Zeilenanfang  |  $  Zeilenende
  [abc]   Zeichenklasse  |  [^abc]  Negation
  (...)   Gruppe  |  (?:...)  nicht-erfassende Gruppe
  \\1      Rückreferenz auf Gruppe 1
  a|b     Alternation (a oder b)
  \\b      Wortgrenze

Im Ersetzen-Feld: \\1 \\2 ... für erfasste Gruppen"),
    ("Espressione regolare non valida:
{error}", "Ungültiger regulärer Ausdruck:
{error}"),
    ("Espressione regolare per catturare errori dall'output del compilatore. Usa gruppi di cattura: il primo gruppo () deve essere il percorso del file, il secondo il numero di riga. Es: File \"([^\"]+)\", line (\\d+)", "Regulärer Ausdruck zum Erfassen von Compiler-Fehlern. Gruppen: erste Gruppe () = Dateipfad, zweite = Zeilennummer. Bsp.: File \"([^\"]+)\", line (\\d+)"),
    ("Estendi a coprire due colonne (figure*)", "Zwei Spalten umfassen (figure*)"),
    ("Estensioni file:", "Dateiendungen:"),
    ("Etichetta (\\label):", "Bezeichnung (\\label):"),
    ("Evidenzia in {color} (Ctrl+{num})", "In {color} hervorheben (Strg+{num})"),
    ("Evidenzia tutte le occorrenze nel documento", "Alle Vorkommen im Dokument hervorheben"),
    ("Evidenziazione automatica parola", "Wort automatisch hervorheben"),
    ("F5 = esegui  |  Ctrl+Enter = esegui selezione", "F5 = ausführen  |  Strg+Enter = Auswahl ausführen"),
    ("Fallito", "Fehlgeschlagen"),
    ("Famiglia:", "Familie:"),
    ("Ferma", "Stopp"),
    ("Ferma registrazione", "Aufzeichnung beenden"),
    ("File / Riga", "Datei / Zeile"),
    ("File B (Destra / Modificato)", "File B (Right / Modified)"),
    ("File BibTeX formattato.", "BibTeX-Datei formatiert."),
    ("File BibTeX ordinato.", "BibTeX-Datei sortiert."),
    ("File Browser", "Dateibrowser"),
    ("File immagine:", "Bilddatei:"),
    ("File non trovato: {path}", "Datei nicht gefunden: {path}"),
    ("File recenti", "Zuletzt geöffnete Dateien"),
    ("File ricaricato dal disco.", "Datei von Festplatte neu geladen."),
    ("Filtra chiavi…", "Schlüssel filtern…"),
    ("Filtra funzioni…", "Funktionen filtern…"),
    ("Filtra live i risultati già presenti nell'albero, senza eseguire una nuova ricerca.
È un filtro secondario: mostra solo le righe che corrispondono al testo inserito.
Support modalità grep (AND/NOT), regexp Python e SQL LIKE.", "Ergebnisse in der Baumstruktur live filtern, ohne eine neue Suche zu starten.
Dies ist ein sekundärer Filter: zeigt nur Zeilen, die dem eingegebenen Text entsprechen.
Unterstützt grep (AND/NOT), Python-Regex und SQL LIKE."),
    ("Filtra usando espressione regolare (regex)", "Mit regulärem Ausdruck filtern (Regex)"),
    ("Filtra:", "Filtern:"),
    ("Filtra…", "Filtern…"),
    ("Filtro file (es: *.py;*.txt). Separa più pattern con punto e virgola.", "Dateifilter (z.B. *.py;*.txt). Mehrere Muster mit Semikolon trennen."),
    ("Filtro file:", "Dateifilter:"),
    ("Filtro rapido sui risultati già trovati (live, mentre digiti).

Modalità grep (default):
  Parole separate da spazio = AND (tutte devono essere presenti)
  -parola o !parola = NOT (esclude le righe con quella parola)
  Es: 'error -warning' → righe con 'error' ma senza 'warning'
  Es: 'foo bar' → righe che contengono sia 'foo' che 'bar'

Modalità .* (regexp Python):
  Usa espressioni regolari Python standard
  Es: '^def ' trova righe che iniziano con 'def '

Modalità %LIKE% (SQL LIKE):
  % = qualsiasi sequenza, _ = un carattere
  Es: '%Error%' trova tutto ciò che contiene 'Error'", "Schnellfilter auf bereits gefundene Ergebnisse (live, beim Tippen).

grep-Modus (Standard):
  Leerzeichen-getrennte Wörter = AND (alle müssen vorhanden sein)
  -wort oder !wort = NOT (schließt Zeilen mit diesem Wort aus)
  Bsp: 'error -warning' → Zeilen mit 'error', aber ohne 'warning'
  Bsp: 'foo bar' → Zeilen, die sowohl 'foo' als auch 'bar' enthalten

.* Modus (Python-Regex):
  Standard-Python-Regulärausdrücke verwenden
  Bsp: '^def ' findet Zeilen, die mit 'def ' beginnen

%LIKE% Modus (SQL LIKE):
  % = beliebige Zeichenfolge, _ = ein Zeichen
  Bsp: '%Error%' findet alles, was 'Error' enthält"),
    ("Fine", "End"),
    ("Fine ambiente", "Umgebung beenden"),
    ("Fine riga", "Zeilenende"),
    ("Fine riga predefinita", "Standard-Zeilenende"),
    ("Fine riga predefinita:", "Standard-Zeilenende:"),
    ("Finestre", "Fenster"),
    ("Fissa", "Anheften"),
    ("Fissa questo file per mantenerlo nella lista dei file recenti", "Diese Datei anheften, um sie in der Liste zuletzt geöffneter Dateien zu behalten"),
    ("Focus paragrafo", "Absatz-Fokus"),
    ("Focus paragrafo corrente (attenua il resto)", "Absatz-Fokus (Rest abdunkeln)"),
    ("Foglio di calcolo", "Tabellenkalkulation"),
    ("Font", "Schriftart"),
    ("Formato", "Format"),
    ("Formato:", "Format:"),
    ("Formatta", "Formatieren"),
    ("Formatta Testo", "Text formatieren"),
    ("Formatta documento", "Dokument formatieren"),
    ("Formatta documento (LSP)", "Dokument formatieren (LSP)"),
    ("Formatta file .bib", "Bib-Datei formatieren"),
    ("Formatta selezione", "Auswahl formatieren"),
    ("Formula LaTeX:", "LaTeX-Formel:"),
    ("Formula matematica", "Mathematische Formel"),
    ("Forza questo profilo come attivo per il file corrente,
indipendentemente dall'estensione.", "Dieses Profil für die aktuelle Datei als aktiv erzwingen,
unabhängig von der Dateiendung."),
    ("Frasi per paragrafo:", "Sätze pro Absatz:"),
    ("Frecce", "Pfeile"),
    ("Frequenza parole...", "Worthäufigkeit..."),
    ("Function List", "Funktionsliste"),
    ("Genera", "Generieren"),
    ("Genera DROP TABLE", "DROP TABLE erzeugen"),
    ("Genera INSERT", "INSERT erzeugen"),
    ("Genera PDF", "PDF generieren"),
    ("Genera chiave", "Schlüssel generieren"),
    ("Genera chiave da autore + anno (es. Einstein1905)", "Schlüssel aus Autor + Jahr generieren (z.B. Einstein1905)"),
    ("Genera codice formula", "Formelcode generieren"),
    ("Genera codice tabella", "Tabellencode generieren"),
    ("Genera testo segnaposto (Lorem Ipsum)…", "Platzhaltertext einfügen (Lorem Ipsum)…"),
    ("Genera una docstring professionale (parametri, return,
esempi) per la funzione o classe selezionata.", "Generiert einen professionellen Docstring (Parameter, Rückgabe,
Beispiele) für die ausgewählte Funktion oder Klasse."),
    ("Generatore testo segnaposto", "Platzhaltertextgenerator"),
    ("Generazione…", "Generierung…"),
    ("Gestione driver", "Treiberverwaltung"),
    ("Gestione driver…", "Treiberverwaltung…"),
    ("Gestione plugin...", "Erweiterungsverwaltung..."),
    ("Gestione progetti", "Projektverwaltung"),
    ("Gestione sessioni", "Sitzungsverwaltung"),
    ("Gestione sessioni...", "Sitzungsverwaltung..."),
    ("Git Blame inline (autore per riga)", "Git Blame Inline (Autor pro Zeile)"),
    ("Giù:", "Unten:"),
    ("Grassetto", "Fett"),
    ("Greco e Copto", "Greek and Coptic"),
    ("Hex MAIUSC:", "Hex UPPER:"),
    ("Hex minusc:", "Hex lower:"),
    ("I buffer sono identici.", "Puffer sind identisch."),
    ("I risultati appariranno qui dopo l'esecuzione della query.", "Ergebnisse erscheinen hier nach der Ausführung der Abfrage."),
    ("INS", "EIN"),
    ("IPA / Fonetica", "IPA / Phonetics"),
    ("Ignora", "Ignorieren"),
    ("Ignora maiuscole (i)", "Groß-/Kleinschreibung ignorieren (i)"),
    ("Ignora tutto", "Alle ignorieren"),
    ("Il PDF sembra vuoto o non creato:
{path}", "PDF seems empty or not created:
{path}"),
    ("Il cambio lingua sarà applicato al riavvio dell'applicazione.", "Die Sprachänderung wird nach einem Neustart der Anwendung übernommen."),
    ("Il cestino non è disponibile. L'elemento selezionato sarà eliminato definitivamente.", "Der Papierkorb ist nicht verfügbar. Das ausgewählte Element wird dauerhaft gelöscht."),
    ("Il documento non è stato modificato.", "Das Dokument wurde nicht geändert."),
    ("Il file \"{name}\" ha modifiche non salvate.
Salvare prima di chiudere?", "Die Datei \"{name}\" enthält nicht gespeicherte Änderungen.
Vor dem Schließen speichern?"),
    ("Il file \"{name}\" è stato eliminato dal disco. Cosa vuoi fare?", "Die Datei \"{name}\" wurde vom Datenträger gelöscht. Was möchten Sie tun?"),
    ("Il file \"{name}\" è stato modificato da un altro programma. Cosa vuoi fare?", "Die Datei \"{name}\" wurde von einem anderen Programm geändert. Was möchten Sie tun?"),
    ("Il file \"{name}\" è stato modificato esternamente.
Ricaricare?", "Die Datei \"{name}\" wurde extern geändert.
Neu laden?"),
    ("Il file '{name}' esiste già.", "File '{name}' already exists."),
    ("Il file PDF sembra vuoto o non è stato creato:
{path}", "Die PDF-Datei scheint leer zu sein oder wurde nicht erstellt:
{path}"),
    ("Il file contiene {count} fogli.
Scegli il foglio da aprire:", "Die Datei enthält {count} Tabellen.
Wählen Sie die zu öffnende Tabelle:"),
    ("Il file corrente non è stato aperto tramite FTP Browser.", "Die aktuelle Datei wurde nicht über den FTP-Browser geöffnet."),
    ("Il file non è ancora salvato localmente.", "Die Datei wurde noch nicht lokal gespeichert."),
    ("Il file è in modalità sola lettura.", "Die Datei ist schreibgeschützt."),
    ("Il foglio '{name}' ha modifiche non salvate.
Salvare prima di chiudere?", "Das Blatt '{name}' enthält nicht gespeicherte Änderungen.
Vor dem Schließen speichern?"),
    ("Il formatter ha segnalato un errore:

{err}", "Der Formatter hat einen Fehler gemeldet:

{err}"),
    ("Il profilo «{name}» è built-in e non può essere eliminato.", "Profile «{name}» is built-in and cannot be deleted."),
    ("Il progetto ha modifiche non salvate. Salvare?", "The project has unsaved changes. Save?"),
    ("Immagine", "Bild"),
    ("Immagini (*.png *.jpg *.jpeg *.gif *.svg *.webp);;Tutti i file (*)", "Bilder (*.png *.jpg *.jpeg *.gif *.svg *.webp);;Alle Dateien (*)"),
    ("Immagini (*.png *.jpg *.jpeg *.pdf *.eps *.svg *.gif);;Tutti i file (*)", "Bilder (*.png *.jpg *.jpeg *.pdf *.eps *.svg *.gif);;Alle Dateien (*)"),
    ("Immagini PNG (*.png);;JPEG (*.jpg *.jpeg);;Tutti i file (*)", "PNG-Bilder (*.png);;JPEG (*.jpg *.jpeg);;Alle Dateien (*)"),
    ("Importa", "Importieren"),
    ("Importa colori", "Farben importieren"),
    ("Importa colori da...", "Farben importieren von..."),
    ("Importa tema JSON...", "JSON-Design importieren..."),
    ("Importa: {name}", "Import: {name}"),
    ("Impossibile aprire il file:
{error}", "Datei kann nicht geöffnet werden:
{error}"),
    ("Impossibile aprire il file:
{err}", "Datei kann nicht geöffnet werden:
{err}"),
    ("Impossibile aprire il progetto:
{error}", "Cannot open project:
{error}"),
    ("Impossibile aprire il terminale: {error}", "Terminal kann nicht geöffnet werden: {error}"),
    ("Impossibile avviare i giochi:", "Spiele konnten nicht gestartet werden:"),
    ("Impossibile caricare la sessione '{name}'.", "Sitzung '{name}' konnte nicht geladen werden."),
    ("Impossibile controllare gli aggiornamenti al momento.
Verifica la tua connessione o riprova più tardi.

Dettaglio: {error}", "Nach Updates kann derzeit nicht gesucht werden.
Bitte überprüfen Sie Ihre Verbindung oder versuchen Sie es später noch einmal.

Details: {error}"),
    ("Impossibile esportare il tema.", "Design konnte nicht exportiert werden."),
    ("Impossibile importare il tema.", "Design konnte nicht importiert werden."),
    ("Impossibile leggere il file:
{path}

Errore: {error}", "Datei kann nicht gelesen werden:
{path}

Fehler: {error}"),
    ("Impossibile montare la share:

{error}

Suggerimenti:
• Linux: sudo apt install cifs-utils
• Verifica host, share, credenziali e firewall (porta 445)", "Freigabe konnte nicht eingebunden werden:

{error}

Hinweise:
• Linux: sudo apt install cifs-utils
• Host, Freigabe, Anmeldedaten und Firewall (Port 445) prüfen"),
    ("Impossibile ricaricare: {error}", "Neuladen fehlgeschlagen: {error}"),
    ("Impossibile rilevare la codifica del file. Verrà usato UTF-8.", "Dateicodierung kann nicht erkannt werden. UTF-8 wird verwendet."),
    ("Impossibile salvare il file:
{path}

Errore: {error}", "Datei kann nicht gespeichert werden:
{path}

Fehler: {error}"),
    ("Impossibile salvare l'immagine in: {path}", "Bild kann nicht gespeichert werden nach: {path}"),
    ("Impossibile salvare la sessione.", "Sitzung konnte nicht gespeichert werden."),
    ("Impossibile salvare:
{error}", "Cannot save:
{error}"),
    ("Impossibile spostare la sezione.", "Abschnitt kann nicht verschoben werden."),
    ("Imposta cartella di confronto", "Vergleichsordner festlegen"),
    ("Imposta codifica", "Codierung festlegen"),
    ("Imposta come attivo", "Als aktiv setzen"),
    ("Imposta come cartella radice", "Set as root folder"),
    ("Imposta fine riga", "Zeilenende festlegen"),
    ("Imposta tipo di file", "Dateityp festlegen"),
    ("Impostazioni Ricerca Web", "Websuche-Einstellungen"),
    ("Impostazioni Ricerca Web…", "Websuche-Einstellungen…"),
    ("Impostazioni pagina", "Seite einrichten"),
    ("Includi file e directory nascosti (che iniziano con .).", "Versteckte Dateien und Verzeichnisse einbeziehen."),
    ("Includi riga di intestazione", "Kopfzeile einschließen"),
    ("Incolla", "Einfügen"),
    ("Incolla immagine in LaTeX…", "Bild als LaTeX einfügen…"),
    ("Incolla qui il testo su cui testare la regex...", "Paste here the text to test the regex against..."),
    ("Indentazione", "Einzug"),
    ("Indentazione automatica", "Automatischer Einzug"),
    ("Indentazione intelligente", "Intelligenter Einzug"),
    ("Indietro", "Rückwärts"),
    ("Informazioni di sistema", "Systeminformationen"),
    ("Informazioni su NotePadPQ...", "Über NotePadPQ..."),
    ("Informazioni su Qt...", "Über Qt..."),
    ("Ingrandisci", "Vergrößern"),
    ("Inizio", "Start"),
    ("Inizio ambiente", "Umgebung beginnen"),
    ("Input:", "Eingabe:"),
    ("Inserire il nome della share SMB.", "Bitte SMB-Freigabename eingeben."),
    ("Inserire l'host.", "Bitte Host eingeben."),
    ("Inserire una password.", "Bitte ein Passwort eingeben."),
    ("Inserisce l'intero file aperto come contesto nel campo di input,
poi sposta il cursore alla fine così puoi scrivere la domanda.

Usa questo pulsante quando vuoi chiedere qualcosa sul file corrente,
ad esempio: «Spiega questa funzione» o «Ci sono bug qui?»", "Fügt die gesamte geöffnete Datei als Kontext in das Eingabefeld ein
und bewegt den Cursor ans Ende, damit Sie Ihre Frage schreiben können.

Verwenden Sie diese Schaltfläche, wenn Sie etwas über die aktuelle Datei fragen möchten,
z.B.: «Erkläre diese Funktion» oder «Gibt es Fehler hier?»"),
    ("Inserisce solo il testo selezionato nell'editor come contesto.
Se non c'è nulla di selezionato, usa tutto il file.

Seleziona una funzione o un blocco, poi clicca qui
e scrivi la domanda specifica su quel frammento.", "Fügt nur den ausgewählten Text aus dem Editor als Kontext ein.
Wenn nichts ausgewählt ist, wird die gesamte Datei verwendet.

Wählen Sie eine Funktion oder einen Block aus, klicken Sie hier
und schreiben Sie die spezifische Frage zu diesem Ausschnitt."),
    ("Inserisci", "Einfügen"),
    ("Inserisci \\bibliography{…}", "\\bibliography{…} einfügen"),
    ("Inserisci colonna a destra", "Spalte rechts einfügen"),
    ("Inserisci colonna a sinistra", "Spalte links einfügen"),
    ("Inserisci colore:", "Farbe eingeben:"),
    ("Inserisci data/ora", "Datum/Uhrzeit einfügen"),
    ("Inserisci file…", "Datei einfügen…"),
    ("Inserisci funzione…
Mostra l'elenco delle funzioni disponibili", "Insert function…
Shows the list of available functions"),
    ("Inserisci il testo da cercare nel documento aperto nell'editor corrente.

In modalità TEXT la ricerca è intelligente (AND/NOT):
  jira prob        → righe con ENTRAMBE le parole (AND)
  jira -prob       → righe con 'jira' ma NON 'prob' (-parola o !parola = NOT)
  java error null  → righe con tutte e 3 le parole

Nota: usa .* per cercare letterali come '-v' o '!important'

Altre modalità (menu a discesa):
• .* — espressione regolare Python (es: \\bfoo\\b, [A-Z]+, foo.*bar)
• %LIKE% — sintassi SQL LIKE (% = qualsiasi sequenza, _ = un carattere; es: %foo%)

Opzioni:
• Aa — distingue maiuscole/minuscole
• \\b — solo parole intere

Premere Invio o il pulsante 'Cerca' per avviare.", "Text eingeben, der im aktuell geöffneten Dokument gesucht werden soll.

Im TEXT-Modus ist die Suche intelligent (AND/NOT):
  jira prob        → Zeilen mit BEIDEN Wörtern (AND)
  jira -prob       → Zeilen mit 'jira' aber NICHT 'prob' (-wort oder !wort = NOT)
  java error null  → Zeilen mit allen 3 Wörtern

Hinweis: .* verwenden, um Literale wie '-v' oder '!important' zu suchen

Weitere Modi (Dropdown):
• .* — Python-Regex (z.B. \\bfoo\\b, [A-Z]+, foo.*bar)
• %LIKE% — SQL-LIKE-Syntax (% = beliebige Zeichenfolge, _ = ein Zeichen)

Optionen:
• Aa — Groß-/Kleinschreibung beachten
• \\b — nur ganze Wörter

Eingabetaste oder 'Suchen' drücken, um zu starten."),
    ("Inserisci il testo sostitutivo nel campo qui sopra.", "Geben Sie den Ersatztext im obigen Feld ein."),
    ("Inserisci immagine", "Bild einfügen"),
    ("Inserisci immagine…", "Bild einfügen…"),
    ("Inserisci in un ambiente figure", "In einer figure-Umgebung einfügen"),
    ("Inserisci link", "Link einfügen"),
    ("Inserisci nel documento", "In Dokument einfügen"),
    ("Inserisci nell'editor", "In Editor einfügen"),
    ("Inserisci nome e URL. Usa {query} come segnaposto per la parola cercata.
Esempio: https://example.com/search?q={query}", "Name und URL eingeben. Verwende {query} als Platzhalter für das gesuchte Wort.
Beispiel: https://example.com/search?q={query}"),
    ("Inserisci numeri incrementali", "Aufsteigende Zahlen einfügen"),
    ("Inserisci prima un percorso di directory.", "Zuerst einen Verzeichnispfad eingeben."),
    ("Inserisci riferimento all'etichetta precedente", "Verweis auf vorherige Marke einfügen"),
    ("Inserisci riferimento all'etichetta successiva", "Verweis auf nächste Marke einfügen"),
    ("Inserisci riga sopra", "Zeile darüber einfügen"),
    ("Inserisci riga sotto", "Zeile darunter einfügen"),
    ("Inserisci tabella…", "Tabelle einfügen…"),
    ("Inserisci un DOI (es. 10.1000/xyz) per caricare
automaticamente i dati bibliografici da Crossref.", "DOI eingeben (z.B. 10.1000/xyz) um bibliografische
Daten von Crossref abzurufen."),
    ("Inserisci un nome per la connessione.", "Enter a name for the connection."),
    ("Inserisci un numero di riga", "Zeilennummer eingeben"),
    ("Inserisci wikilink Markdown", "Markdown-Wikilink einfügen"),
    ("Inserisci/aggiorna indice Markdown", "Markdown-Inhaltsverzeichnis einfügen/aktualisieren"),
    ("Inserisci/includi File", "Datei einfügen/einbinden"),
    ("Installa", "Installieren"),
    ("Installa driver selezionato", "Ausgewählten Treiber installieren"),
    ("Installa htmldocx o python-docx per salvare in DOCX:
pip install htmldocx", "Installiere htmldocx oder python-docx für DOCX-Export:
pip install htmldocx"),
    ("Intera pagina", "Ganze Seite"),
    ("Intero documento", "Gesamtes Dokument"),
    ("Interrompi", "Stopp"),
    ("Interrotto", "Unterbrochen"),
    ("Interrotto dall'utente.", "Vom Benutzer abgebrochen."),
    ("Interruzione riga", "Zeilenumbruch einfügen"),
    ("Intervallo in minuti tra un backup automatico e il successivo.
Valori bassi aumentano la protezione ma producono più file.", "Intervall in Minuten zwischen automatischen Backups.
Niedrigere Werte erhöhen den Schutz, erzeugen aber mehr Dateien."),
    ("Intervallo:", "Intervall:"),
    ("Intestazione", "Überschrift"),
    ("Intestazione (header)", "Kopfzeile"),
    ("Intestazione 1", "Überschrift 1"),
    ("Intestazione 2", "Überschrift 2"),
    ("Intestazione 3", "Überschrift 3"),
    ("Invia all'AI", "An KI senden"),
    ("Invia il codice selezionato (o il file) con la richiesta
di spiegarlo in modo chiaro e dettagliato.", "Sendet den ausgewählten Code (oder die Datei) mit der Bitte,
ihn klar und ausführlich zu erklären."),
    ("Invia il log di compilazione all'AI per analisi", "Kompilierungsprotokoll zur KI-Analyse senden"),
    ("Invia il messaggio all'AI e attendi la risposta.
Scorciatoia: Ctrl+Invio dal campo di input.", "Nachricht an die KI senden und auf die Antwort warten.
Kürzel: Strg+Eingabe aus dem Eingabefeld."),
    ("Istruzione:", "Anweisung:"),
    ("Italiano", "Deutsch"),
    ("Jodit non disponibile. Usa Plugin → Editor Rich Text → Scarica dipendenze.", "Jodit nicht verfügbar. Plugin → Rich-Text-Editor → Abhängigkeiten herunterladen."),
    ("Jodit scaricato con successo.", "Jodit erfolgreich heruntergeladen."),
    ("Jodit è già disponibile.", "Jodit ist bereits verfügbar."),
    ("L  —  sinistra adattiva  [tabulary]", "L  —  adaptiv links  [tabulary]"),
    ("L'UPDATE avrebbe modificato {n} righe (atteso 1); annullato.", "Das UPDATE hätte {n} Zeilen geändert (erwartet 1); abgebrochen."),
    ("L'apertura di file .doc, .docx e .odt potrebbe non preservare tutta la formattazione originale.
Tabelle complesse, stili, immagini e altre strutture potrebbero essere alterate o perdute.
Lo stesso vale per il salvataggio.", "Das Öffnen von .doc-, .docx- und .odt-Dateien kann die ursprüngliche Formatierung nicht vollständig erhalten.
Komplexe Tabellen, Stile, Bilder und andere Strukturen können verändert oder verloren gehen.
Dasselbe gilt beim Speichern."),
    ("LSP (Language Server Protocol, se installato)", "LSP (Language Server Protocol, falls installiert)"),
    ("La cartella '{name}' esiste già.", "Folder '{name}' already exists."),
    ("La ricerca distingue maiuscole e minuscole (es: \"Ciao\" ≠ \"ciao\")", "Groß-/Kleinschreibung beachten (z.B. \"Hallo\" ≠ \"hallo\")"),
    ("La ricerca nei documenti aperti distingue maiuscole e minuscole", "Groß-/Kleinschreibung bei der Suche in allen Dokumenten beachten"),
    ("La ricerca nei file distingue maiuscole e minuscole", "Groß-/Kleinschreibung bei der Dateisuche beachten"),
    ("La selezione non è stata modificata.", "Die Auswahl wurde nicht geändert."),
    ("La share  \\\\{host}\\{share}  non risulta montata.

Vuoi montarla ora con le credenziali del profilo?
  Utente: {domain}\\{user}
  Host:   {host}", "Die Freigabe  \\\\{host}\\{share}  ist nicht eingebunden.

Jetzt mit den Profilanmeldedaten einbinden?
  Benutzer: {domain}\\{user}
  Host: {host}"),
    ("La share è già accessibile in:
{path}

Puoi aprire i file direttamente da quel percorso.", "Die Freigabe ist bereits zugänglich unter:
{path}

Sie können Dateien direkt von dort öffnen."),
    ("LaTeX — elementi visibili", "LaTeX — sichtbare Elemente"),
    ("Larghezza indentazione", "Einzugsbreite"),
    ("Larghezza pagina", "Seitenbreite"),
    ("Larghezza tab:", "Tabulatorbreite:"),
    ("Larghezza:", "Breite:"),
    ("Latino base", "Basis-Latein"),
    ("Latino esteso-A", "Latin Extended-A"),
    ("Latino esteso-B", "Latin Extended-B"),
    ("Lente di ingrandimento: clicca per attivare, passa il mouse sul PDF per zoommare sui dettagli. Clicca di nuovo o premi un tasto per disattivare.", "Lupe: Klicken zum Aktivieren, über das PDF bewegen zum Vergrößern."),
    ("Licenza EUPL 1.2", "EUPL-1.2-Lizenz"),
    ("Limita la ricerca al testo selezionato", "Suche auf den markierten Text einschränken"),
    ("Linea orizzontale", "Horizontale Linie"),
    ("Linea separatrice sopra il piè di pagina", "Trennlinie über der Fußzeile"),
    ("Linea separatrice sotto l'intestazione", "Trennlinie unter der Kopfzeile"),
    ("Lingua", "Sprache"),
    ("Lingua cambiata. Riavviare per applicare tutte le modifiche.", "Sprache geändert. Starten Sie neu, um alle Änderungen anzuwenden."),
    ("Lingua del dizionario", "Wörterbuchsprache"),
    ("Lingua dizionario", "Wörterbuchsprache"),
    ("Lingua impostata a {lang}.", "Sprache auf {lang} gesetzt."),
    ("Lingua interfaccia", "Schnittstellensprache"),
    ("Lingua:", "Sprache:"),
    ("Linguaggio non riconosciuto o nessun formatter disponibile per questo file.", "Sprache nicht erkannt oder kein Formatter für diese Datei verfügbar."),
    ("Lista attività", "Aufgabenliste"),
    ("Lista degli include", "Include List"),
    ("Lista delle funzioni", "Funktionsliste"),
    ("Lista numerata", "Nummerierte Liste"),
    ("Lista puntata", "Aufzählungsliste"),
    ("Log", "Protokoll"),
    ("Log troncato per la visualizzazione — verrà inviato intero all'AI", "Log für die Anzeige gekürzt — das vollständige Log wird an die KI gesendet"),
    ("MAIUSCOLO", "GROSSBUCHSTABEN"),
    ("Macro", "Makro"),
    ("Macro salvata in \"{name}\".", "Makro als \"{name}\" gespeichert."),
    ("Maiuscole/minuscole", "Groß-/Kleinschreibung beachten"),
    ("Mantieni aperto", "Geöffnet lassen"),
    ("Mantieni i file .synctex.gz durante la pulizia", ".synctex.gz-Dateien beim Löschen behalten"),
    ("Mantieni il file .synctex.gz", "Die Datei .synctex.gz behalten"),
    ("Mantieni proporzioni (altezza automatica)", "Proportionen beibehalten (automatische Höhe)"),
    ("Mantieni righe uniche", "Eindeutige Zeilen behalten"),
    ("Manuale", "Handbuch"),
    ("Manuale non trovato.", "Handbuch nicht gefunden."),
    ("Mappa del documento", "Dokumentkarte"),
    ("Margine code folding", "Faltungsrand"),
    ("Margine piega", "Faltungsrand"),
    ("Massimo", "Maximum"),
    ("Match e gruppi", "Treffer  Gruppen"),
    ("Matematica inline  $…$", "Inline-Mathematik  $…$"),
    ("Media", "Mittelwert"),
    ("Media aritmetica dei valori
Es: =AVERAGE(B1:B5)", "Arithmetic mean of values
Ex: =AVERAGE(B1:B5)"),
    ("Media: {val}", "Mean: {val}"),
    ("Mediana", "Median"),
    ("Messaggio", "Nachricht"),
    ("Minimap — clic per navigare", "Minimap — klicken zum Navigieren"),
    ("Minimap: anteprima hover", "Minimap: Hover-Vorschau"),
    ("Minimappa", "Minimap"),
    ("Minimo", "Minimum"),
    ("Moda", "Modus"),
    ("Modalità", "Modus"),
    ("Modalità Draft: compilazione LaTeX più veloce con output PDF. Disabilita protrusione/espansione microtype, spaziatura sloppy, immagini placeholder.", "Draft-Modus: schnellere Syntaxprüfung ohne PDF-Ausgabe."),
    ("Modalità dattilografo (riga centrata)", "Schreibmaschinenmodus (zentrierte Zeile)"),
    ("Modalità del filtro sui risultati:
• grep — AND/NOT con parole separate da spazio (-parola = NOT)
• .* — espressione regolare Python
• %LIKE% — sintassi SQL LIKE (% = qualsiasi sequenza, _ = un carattere)", "Filtermodus für Ergebnisse:
• grep — AND/NOT mit Leerzeichen-getrennten Wörtern (-wort = NOT)
• .* — Python-Regex
• %LIKE% — SQL-LIKE-Syntax (% = beliebige Zeichenfolge, _ = ein Zeichen)"),
    ("Modalità di ricerca nel documento:
• text — ricerca intelligente multi-parola:
   spazio = AND (tutte le parole devono essere presenti)
   -parola o !parola = NOT (la parola NON deve essere presente)
   Es: 'jira prob' → righe con jira E prob
   Es: 'jira -prob' → righe con jira ma NON prob
   (usa .* per cercare letterali come '-v' o '!important')
• .* — espressione regolare Python
   Es: \\bdef\\s+\\w+ trova tutte le definizioni di funzione
• %LIKE% — sintassi SQL LIKE
   % = qualsiasi sequenza di caratteri
   _ = esattamente un carattere
   Es: %Error% trova tutto ciò che contiene 'Error'", "Suchmodus im Dokument:
• text — intelligente Mehrwortsuche:
   Leerzeichen = AND (alle Wörter müssen vorhanden sein)
   -wort oder !wort = NOT (Wort darf NICHT vorhanden sein)
   Bsp: 'jira prob' → Zeilen mit jira UND prob
   Bsp: 'jira -prob' → Zeilen mit jira aber NICHT prob
   (.* verwenden für Literale wie '-v' oder '!important')
• .* — Python-Regex
   Bsp: \\bdef\\s+\\w+ findet alle Funktionsdefinitionen
• %LIKE% — SQL-LIKE-Syntax
   % = beliebige Zeichenfolge
   _ = genau ein Zeichen
   Bsp: %Error% findet alles, was 'Error' enthält"),
    ("Modalità inline edit: dopo l'invio, la risposta AI
sostituisce automaticamente la selezione corrente nell'editor
(o l'intero file se non c'è nulla di selezionato).

Se la risposta contiene un unico blocco codice, viene estratto automaticamente.", "Inline-Bearbeitungsmodus: nach dem Senden ersetzt die KI-Antwort
automatisch die aktuelle Auswahl im Editor
(oder die gesamte Datei, wenn nichts ausgewählt ist).

Wenn die Antwort genau einen Codeblock enthält, wird er automatisch extrahiert."),
    ("Modalità scrittura (senza distrazioni)", "Fokusmodus (ablenkungsfrei)"),
    ("Modalità testo semplice", "Nur-Text-Modus"),
    ("Modello da usare per la risposta.
I modelli più grandi (Opus, GPT-4o) sono più capaci ma più lenti e costosi.
I modelli flash/mini sono più veloci ed economici per compiti semplici.", "Modell für die Antwort.
Größere Modelle (Opus, GPT-4o) sind leistungsfähiger, aber langsamer und teurer.
Flash/Mini-Modelle sind schneller und günstiger für einfache Aufgaben."),
    ("Modello:", "Modell:"),
    ("Modifica", "Bearbeiten"),
    ("Modifica non applicata:
{error}", "Änderung nicht angewendet:
{error}"),
    ("Modifica profilo", "Profil bearbeiten"),
    ("Modifica tabelle", "Tabellen bearbeiten"),
    ("Modifica tema...", "Design bearbeiten..."),
    ("Modificato:", "Geändert:"),
    ("Modifiche Git a margine (gutter)", "Git-Änderungen am Rand (Gutter)"),
    ("Modifiche non salvate", "Nicht gespeicherte Änderungen"),
    ("Mostra backlink Markdown", "Markdown-Rückverweise anzeigen"),
    ("Mostra diagnostici", "Diagnostik anzeigen"),
    ("Mostra fine riga", "Zeilenende anzeigen"),
    ("Mostra le diagnostiche LSP insieme agli errori di build", "LSP-Diagnosen zusammen mit Build-Fehlern anzeigen"),
    ("Mostra modifiche Git a margine", "Git-Änderungen am Rand anzeigen"),
    ("Mostra password", "Passwort anzeigen"),
    ("Mostra riferimenti", "Referenzen suchen"),
    ("Mostra spazi e tab", "Leerzeichen anzeigen"),
    ("Mostra spazi/tab", "Leerzeichen anzeigen"),
    ("Mostra struttura", "Struktur anzeigen"),
    ("Mostra/Nascondi anteprima", "Vorschau ein-/ausblenden"),
    ("Mostra/nascondi chiave", "Schlüssel anzeigen/verbergen"),
    ("Mostra/nascondi hyperlink nel PDF (🔗 attivo = link evidenziati in blu)", "Hyperlinks im PDF anzeigen/verbergen (🔗 aktiv = Links blau hervorgehoben)"),
    ("Mostra/nascondi hyperlink nel documento", "Hyperlinks im Dokument anzeigen/ausblenden"),
    ("Mostra/nascondi pannello miniature e segnalibri", "Miniaturen- und Lesezeichen-Panel anzeigen/ausblenden"),
    ("Motori integrati", "Integrierte Suchmaschinen"),
    ("Motori personalizzati", "Benutzerdefinierte Suchmaschinen"),
    ("Mount {host}/{share}…", "Einbinden {host}/{share}…"),
    ("Multi-cursore", "Mehrzeiliger Cursor"),
    ("Multiriga (m)", "Mehrzeilig (m)"),
    ("Nascosti", "Versteckt"),
    ("Navigatore FTP/SFTP/SMB", "FTP/SFTP/SMB-Browser"),
    ("Nella selezione", "In Auswahl"),
    ("Nessun dato", "Keine Daten"),
    ("Nessun dato numerico nella selezione", "No numeric data in selection"),
    ("Nessun delimitatore matematico sotto il cursore.", "Keine Mathe-Delimitierer unter dem Cursor."),
    ("Nessun editor", "Kein Editor"),
    ("Nessun editor aperto", "Kein Editor geöffnet"),
    ("Nessun errore di compilazione.", "Keine Kompilierungsfehler."),
    ("Nessun file ausiliario da eliminare.", "Keine Hilfsdateien zum Löschen."),
    ("Nessun file corrisponde in {path} con glob '{glob}'.", "Keine Dateien in {path} mit Glob '{glob}' gefunden."),
    ("Nessun foglio trovato", "No sheet found"),
    ("Nessun include trovato", "Keine Includes gefunden"),
    ("Nessun numero trovato", "Keine Zahlen gefunden"),
    ("Nessun problema rilevato", "Keine Probleme erkannt"),
    ("Nessun riferimento trovato.", "Keine Referenzen gefunden."),
    ("Nessun risultato", "Keine Treffer"),
    ("Nessun risultato da esportare. Esegui prima una query che restituisca delle righe.", "Keine Ergebnisse zum Exportieren. Führen Sie zuerst eine Abfrage aus, die Zeilen zurückgibt."),
    ("Nessun risultato per \"{query}\" in {path}.", "Keine Ergebnisse für \"{query}\" in {path}."),
    ("Nessun risultato per \"{query}\" nel documento corrente.", "Keine Ergebnisse für \"{query}\" im aktuellen Dokument."),
    ("Nessun risultato per il file corrente. Esegui prima una ricerca.", "Keine Ergebnisse für die aktuelle Datei."),
    ("Nessun risultato per «{query}»", "Keine Ergebnisse für «{query}»"),
    ("Nessun risultato trovato per \"{query}\".", "Keine Ergebnisse für \"{query}\" gefunden."),
    ("Nessun risultato trovato.", "Keine Ergebnisse gefunden."),
    ("Nessun risultato.", "Kein Ergebnis."),
    ("Nessun terminale supportato trovato.", "Kein unterstütztes Terminal gefunden."),
    ("Nessun terminale supportato trovato.
Configurane uno in Preferenze → Build.", "Kein unterstütztes Terminal gefunden.
Konfigurieren Sie eines in Einstellungen → Build."),
    ("Nessuna anteprima disponibile per questo tipo di file.", "Für diesen Dateityp ist keine Vorschau verfügbar."),
    ("Nessuna cartella", "Kein Ordner festgelegt"),
    ("Nessuna cartella FTP aperta nel browser.", "Kein FTP-Ordner im Browser geöffnet."),
    ("Nessuna chiave duplicata.", "Keine doppelten Schlüssel."),
    ("Nessuna connessione FTP attiva.", "Keine aktive FTP-Verbindung."),
    ("Nessuna corrispondenza — avvia prima la ricerca", "Keine Treffer — zuerst suchen"),
    ("Nessuna estensione file, impossibile rilevare il linguaggio.", "Keine Dateierweiterung, Sprache kann nicht erkannt werden."),
    ("Nessuna funzione trovata", "Keine Funktionen gefunden"),
    ("Nessuna macro registrata.", "Kein Makro aufgezeichnet."),
    ("Nessuna modifica necessaria.", "Keine Änderung nötig."),
    ("Nessuna parentesi corrispondente trovata.", "Keine passende Klammer gefunden."),
    ("Nessuno", "Keins"),
    ("No", "Nein"),
    ("Nome", "Name"),
    ("Nome HTML/CSS:", "HTML/CSS name:"),
    ("Nome ambiente:", "Umgebungsname:"),
    ("Nome connessione:", "Verbindungsname:"),
    ("Nome del file:", "File name:"),
    ("Nome del gruppo:", "Group name:"),
    ("Nome del progetto:", "Project name:"),
    ("Nome della cartella:", "Folder name:"),
    ("Nome file", "Dateiname"),
    ("Nome file .bib (senza estensione):", ".bib-Dateiname (ohne Erweiterung):"),
    ("Nome file | Data | Pagina", "Dateiname | Datum | Seite"),
    ("Nome file:", "Dateiname:"),
    ("Nome macro:", "Makroname:"),
    ("Nome profilo", "Profilname"),
    ("Nome profilo:", "Profilname:"),
    ("Nome sessione:", "Sitzungsname:"),
    ("Nome:", "Name:"),
    ("Non connesso", "Nicht verbunden"),
    ("Non connesso.", "Nicht verbunden."),
    ("Non inclusi dalla cartella", "Nicht aus Ordner eingebunden"),
    ("Non mostrare più questo avviso", "Diese Warnung nicht mehr anzeigen"),
    ("Non salvare", "Verwerfen"),
    ("Nota a piè di pagina  \\footnote{}", "Fußnote  \\footnote{}"),
    ("NotePadPQ {version}
Editor di testo avanzato per Linux, FreeBSD e Windows.

Basato su PyQt6 + QScintilla.", "NotePadPQ {version}
Erweiterter Texteditor für Linux, FreeBSD und Windows.

Basiert auf PyQt6 + QScintilla."),
    ("NotePadPQ è aggiornato.", "NotePadPQ ist auf dem neuesten Stand."),
    ("Numeri di riga", "Zeilennummern"),
    ("Numero di caratteri della stringa
Es: =LEN(A1)", "Number of characters in string
Ex: =LEN(A1)"),
    ("Numero di colonne", "Anzahl Spalten"),
    ("Numero di righe", "Anzahl Zeilen"),
    ("Numero di righe entro cui il cursore non provoca uno scorrimento automatico in modalità dattilografo.", "Anzahl Zeilen um die Mitte, innerhalb derer kein automatisches Scrollen im Schreibmaschinenmodus ausgelöst wird."),
    ("Numero di ripetizioni:", "Anzahl der Wiederholungen:"),
    ("Numero massimo:", "Maximale Anzahl:"),
    ("Numero pagina", "Seitenzahl"),
    ("Nuova cartella…", "Neuer Ordner…"),
    ("Nuova connessione", "Neue Verbindung"),
    ("Nuova connessione…", "Neue Verbindung…"),
    ("Nuova finestra", "Neues Fenster"),
    ("Nuova scorciatoia:", "New shortcut:"),
    ("Nuova voce", "Neuer Eintrag"),
    ("Nuovo", "Neu"),
    ("Nuovo da modello", "Neu aus Vorlage"),
    ("Nuovo documento", "Neues Dokument"),
    ("Nuovo file…", "Neue Datei…"),
    ("Nuovo profilo", "Neues Profil"),
    ("Nuovo progetto", "New project"),
    ("Nuovo tema", "Neues Thema"),
    ("OVR", "ÜBER"),
    ("Obiettivo di scrittura...", "Schreibziel..."),
    ("Obiettivo in parole (0 = disabilitato):", "Wortziel (0 = deaktiviert):"),
    ("Operatori matematici", "Mathematische Operatoren"),
    ("Operazioni sulle righe", "Zeilenoperationen"),
    ("Opzioni", "Optionen"),
    ("Opzioni aggiuntive", "Additional options"),
    ("Opzioni di stampa", "Druckoptionen"),
    ("Opzioni immagine", "Bildoptionen"),
    ("Opzioni numeri", "Number options"),
    ("Opzioni testo", "Text options"),
    ("Ora", "Uhrzeit"),
    ("Ordina A-Z / per riga", "A-Z / nach Zeile sortieren"),
    ("Ordina casualmente", "Zufällig sortieren"),
    ("Ordina per anno (discendente)", "Nach Jahr sortieren (absteigend)"),
    ("Ordina per chiave", "Nach Schlüssel sortieren"),
    ("Ordina per lunghezza (↑)", "Nach Länge sortieren (↑)"),
    ("Ordina per lunghezza (↓)", "Nach Länge sortieren (↓)"),
    ("Ordina righe crescente", "Zeilen aufsteigend sortieren"),
    ("Ordina righe decrescente", "Zeilen absteigend sortieren"),
    ("Ordina righe...", "Zeilen sortieren..."),
    ("Ottale", "Oktal"),
    ("Ottale:", "Oktal:"),
    ("Ottimizza", "Optimieren"),
    ("Output", "Ausgabe"),
    ("Output compilazione", "Erstellungsausgabe"),
    ("Output:", "Ausgabe:"),
    ("Override:", "Überschreiben:"),
    ("PDF esportato con successo:
{path}", "PDF erfolgreich exportiert:
{path}"),
    ("PDF esportato:
{path}", "PDF exported:
{path}"),
    ("Pacchetti AMS", "AMS-Pakete"),
    ("Pagina corrente", "Aktuelle Seite"),
    ("Pagina non trovata su Wikipedia", "Seite auf Wikipedia nicht gefunden"),
    ("Pagina precedente", "Vorherige Seite"),
    ("Pagina precedente  [PgUp]", "Vorherige Seite  [BildAuf]"),
    ("Pagina successiva", "Nächste Seite"),
    ("Pagina successiva  [PgDn]", "Nächste Seite  [BildAb]"),
    ("Pagina {page} di {pages}", "Seite {page} von {pages}"),
    ("Pandoc non trovato. Installa pandoc o mammoth per aprire questo formato.", "Pandoc nicht gefunden. Installiere pandoc oder mammoth für dieses Format."),
    ("Pandoc non trovato. Installalo per abilitare la conversione documenti.", "Pandoc nicht gefunden. Installieren, um Dokumentkonvertierung zu aktivieren."),
    ("Pannello anteprima", "Vorschau-Panel"),
    ("Pannello compilazione e terminale", "Build- und Terminalfenster"),
    ("Pannello di Compilazione", "Kompilierungspanel immer anzeigen"),
    ("Pannello di navigazione e trasferimento file FTP/SFTP; terminale SSH interattivo; helper mount SMB.", "Navigations- und Dateiübertragungspanel für FTP/SFTP; interaktives SSH-Terminal; SMB-Mount-Helfer."),
    ("Pannello dock con terminale integrato (xterm.js + shell).", "Dock-Panel mit integriertem Terminal (xterm.js + Shell)."),
    ("Pannello {n}", "Bereich {n}"),
    ("Paragrafi:", "Absätze:"),
    ("Parola intera", "Ganzes Wort"),
    ("Parola non trovata nel dizionario", "Wort nicht im Wörterbuch gefunden"),
    ("Parole da tutti i tab aperti", "Wörter aus allen geöffneten Tabs"),
    ("Part", "Teil"),
    ("Passa tra le schede aperte", "Zwischen offenen Tabs wechseln"),
    ("Password:", "Passwort:"),
    ("Pattern glob per filtrare i file (es. *.py, **/*.txt).
Vuoto = tutti i file.", "Glob-Muster zum Filtern von Dateien (z.B. *.py, **/*.txt)."),
    ("Pattern visibili", "Sichtbare Muster"),
    ("Percorso a sinistra | Ora a destra", "Pfad links | Uhrzeit rechts"),
    ("Percorso completo", "Vollständiger Pfad"),
    ("Percorso directory…", "Verzeichnispfad…"),
    ("Percorso immagine…", "Bildpfad…"),
    ("Percorso non trovato:
{path}", "Pfad nicht gefunden:
{path}"),
    ("Personalizza barra degli strumenti…", "Symbolleiste anpassen…"),
    ("Personalizzato…", "Benutzerdefiniert…"),
    ("Piega tutto", "Alle falten"),
    ("Piega/Espandi", "Faltung umschalten"),
    ("Piè di pagina (footer)", "Fußzeile"),
    ("Plugin \"{name}\" caricato.", "Erweiterung \"{name}\" geladen."),
    ("Plugin \"{name}\" disabilitato.", "Erweiterung \"{name}\" deaktiviert."),
    ("Porta:", "Port:"),
    ("Posiziona il cursore all'interno di una tabella", "Cursor innerhalb einer Tabelle platzieren"),
    ("Posizione", "Position"),
    ("Posizione didascalia:", "Beschriftungsposition:"),
    ("Posizione:", "Position:"),
    ("Potrà essere ripristinato dal cestino.", "Er kann aus dem Papierkorb wiederhergestellt werden."),
    ("Precedente (Shift+F3)", "Vorheriges (Shift+F3)"),
    ("Predefinite", "Standard"),
    ("Preferenze", "Einstellungen"),
    ("Preferenze plugin...", "Erweiterungseinstellungen..."),
    ("Preferenze...", "Einstellungen..."),
    ("Premi Salva per applicarle.", "Press Save to apply."),
    ("Premi la combinazione di tasti...", "Press the key combination..."),
    ("Preset disponibili", "Verfügbare Presets"),
    ("Preset:", "Voreinstellung:"),
    ("Prima Lettera Maiuscola", "Erster Buchstabe Groß"),
    ("Prima di ogni salvataggio crea una copia del file con estensione .bak nella stessa cartella.
Permette di recuperare la versione precedente in caso di errore.", "Erstellt vor jedem Speichern eine .bak-Kopie im selben Ordner.
Ermöglicht die Wiederherstellung der vorherigen Version bei Fehlern."),
    ("Prima riga come intestazione", "Erste Zeile als Kopfzeile"),
    ("Prime N righe:", "Erste N Zeilen:"),
    ("Primi n caratteri da sinistra
Es: =LEFT(A1,3)", "First n characters from left
Ex: =LEFT(A1,3)"),
    ("Primo elemento", "Erstes Element"),
    ("Primo paragrafo classico", "Klassischer erster Absatz"),
    ("Profili di compilazione...", "Erstellungsprofile..."),
    ("Profili disponibili:", "Verfügbare Profile:"),
    ("Profilo automatico (da estensione file) o selezione manuale", "Automatisches Profil (nach Dateiendung) oder manuelle Auswahl"),
    ("Profilo built-in (non eliminabile)", "Eingebautes Profil (nicht löschbar)"),
    ("Profilo connessione", "Verbindungsprofil"),
    ("Profilo selezionato automaticamente dal tipo di file.
Puoi sovrascriverlo con il combo a destra.", "Profil automatisch nach Dateityp ausgewählt.
Sie können es mit dem Auswahlfeld rechts überschreiben."),
    ("Profilo selezionato automaticamente in base all'estensione del file aperto", "Profil automatisch anhand der Erweiterung der geöffneten Datei ausgewählt"),
    ("Profilo utente", "Benutzerprofil"),
    ("Profilo:", "Profil:"),
    ("Progetti", "Projekte"),
    ("Progetti LaTeX multi-file: usa il parser di progetto", "Mehrteilige LaTeX-Projekte: Projektparser verwenden"),
    ("Promuovi sezione", "Abschnitt hochstufen"),
    ("Pronto.", "Bereit."),
    ("Proprietà", "Eigenschaften"),
    ("Prossimo bookmark", "Nächstes Lesezeichen"),
    ("Protocollo:", "Protokoll:"),
    ("Provider:", "Anbieter:"),
    ("Pulisci", "Löschen"),
    ("Pulisci cronologia", "Verlauf löschen"),
    ("Pulisci e rilancia automaticamente se gli ausiliari LaTeX sono corrotti", "Veraltete LaTeX-Hilfsdateien automatisch bereinigen und erneut versuchen"),
    ("Pulisci file ausiliari LaTeX dopo la compilazione", "LaTeX-Hilfsdateien nach dem Kompilieren löschen"),
    ("Pulisci file ausiliari LaTeX prima della compilazione", "LaTeX-Hilfsdateien vor dem Kompilieren löschen"),
    ("Pulisci file ausiliari ora", "Hilfsdateien jetzt löschen"),
    ("Pulisci i file ausiliari dopo una compilazione riuscita", "Hilfsdateien nach erfolgreicher Kompilierung löschen"),
    ("Pulisci i file ausiliari prima della compilazione", "Hilfsdateien vor der Kompilierung löschen"),
    ("Pulisci schermo", "Bildschirm leeren"),
    ("Pulisci tutti i risultati", "Alle Ergebnisse löschen"),
    ("Pulisci tutto", "Alles löschen"),
    ("Punteggiatura gen.", "General punctuation"),
    ("Punto e virgola  ;", "Semikolon  ;"),
    ("Punto=tutto (s)", "Punkt = alles (s)"),
    ("PyQt6-WebEngine non è installato.
pip install PyQt6-WebEngine", "PyQt6-WebEngine ist nicht installiert.
pip install PyQt6-WebEngine"),
    ("Quando attivo, l'Outline di un progetto con \\input/\\include usa il parser multi-file invece del preset regex. Disattivalo per tornare al comportamento precedente.", "Wenn aktiviert, verwendet die Gliederung eines Projekts mit \\input/\\include den Mehrdatei-Parser statt des Regex-Presets. Deaktivieren stellt das vorherige Verhalten wieder her."),
    ("Query eseguite di recente", "Kürzlich ausgeführte Abfragen"),
    ("Questa azione richiede risultati da più file.
Usa 'Cerca nei file' prima.", "Diese Aktion erfordert Ergebnisse aus mehreren Dateien."),
    ("R  —  destra adattiva  [tabulary]", "R  —  adaptiv rechts  [tabulary]"),
    ("RGB decimale:", "RGB decimal:"),
    ("Regex errori:", "Fehler-Regex:"),
    ("Regex non valida: {error}", "Ungültiger Regex: {error}"),
    ("Regex valida", "Gültiger Regex"),
    ("Registra macro", "Makro aufzeichnen"),
    ("Registrazione macro avviata.", "Makro-Aufnahme gestartet."),
    ("Registrazione macro fermata.", "Makro-Aufnahme gestoppt."),
    ("Registrazione macro in corso...", "Makro wird aufgezeichnet..."),
    ("Regola il livello di opacità della finestra Cerca", "Deckkraft des Suchfensters anpassen"),
    ("Rendering diagrammi Mermaid (```mermaid)", "Mermaid-Diagramme rendern (```mermaid)"),
    ("Rendi la finestra Cerca semi-trasparente per vedere il testo sotto (torna opaca quando ci passi sopra col mouse)", "Das Suchfenster halbtransparent machen, um den Text darunter zu sehen (wird wieder undurchsichtig, wenn die Maus darüber ist)"),
    ("Reset azione", "Aktion zurücksetzen"),
    ("Reset tutti", "Alle zurücksetzen"),
    ("Review", "Code-Review"),
    ("Revisione Ortografica", "Rechtschreibkorrektur"),
    ("Revisione ortografica...", "Rechtschreibkorrektur..."),
    ("Riavvia", "Neustart"),
    ("Riavvia la sessione terminale", "Terminalsitzung neu starten"),
    ("Ricarica automaticamente i file modificati esternamente (senza chiedere)", "Extern geänderte Dateien automatisch neu laden (ohne Nachfrage)"),
    ("Ricarica con codifica...", "Mit Codierung neu laden..."),
    ("Ricarica configurazione", "Konfiguration neu laden"),
    ("Ricarica dal disco", "Vom Datenträger neu laden"),
    ("Ricarica task dal progetto", "Aufgaben aus dem Projekt neu laden"),
    ("Ricerca Web", "Websuche"),
    ("Ricerca auto", "Auto-Suche"),
    ("Ricerca con distinzione maiuscole/minuscole (case sensitive).
Quando attivo: 'Foo' e 'foo' sono trattati come parole diverse.", "Groß-/Kleinschreibung beachten (case-sensitive).
Aktiviert: 'Foo' und 'foo' werden als verschiedene Wörter behandelt."),
    ("Ricerca in corso...", "Suche..."),
    ("Ricerca in {count} file…", "Suche in {count} Dateien…"),
    ("Ricerca incrementale", "Inkrementelle Suche"),
    ("Ricerca intelligente", "Intelligente Suche"),
    ("Ricerca rapida...", "Schnellsuche..."),
    ("Ricerche recenti", "Letzte Suchen"),
    ("Richiede che tutti i termini compaiano sulla stessa riga, anche se separati da altro testo.", "Alle Suchbegriffe müssen in derselben Zeile vorkommen, auch wenn anderer Text dazwischen steht."),
    ("Ricompila quando un file incluso (.tex, .bib, immagini) cambia fuori dall'editor. Dopo la prima compilazione i file realmente letti da TeX vengono scoperti dal .fls. Il salvataggio del file attivo è escluso.", "Neu kompilieren, wenn sich eine eingebundene Datei (.tex, .bib, Bilder) außerhalb des Editors ändert. Nach dem ersten Build werden die tatsächlich von TeX gelesenen Dateien aus der .fls ermittelt. Das Speichern der aktiven Datei ist ausgenommen."),
    ("Riconnessione a {host}…", "Wiederverbindung zu {host}…"),
    ("Ricorsivo", "Rekursiv"),
    ("Riduci zoom (−25%)", "Verkleinern (−25%)"),
    ("Riferimenti", "Referenzen"),
    ("Riferimenti LaTeX", "LaTeX-Referenzen"),
    ("Riferimenti LaTeX globali", "Globale LaTeX-Referenzen"),
    ("Riferimenti incrociati", "Querverweise"),
    ("Riferimento sintassi", "Syntaxreferenz"),
    ("Riflusso righe/blocco", "Zeilen/Block umbrechen"),
    ("Riga 1, Col 1", "Zeile 1, Sp. 1"),
    ("Riga aggiornata", "Zeile aktualisiert"),
    ("Riga guida verticale", "Vertikale Führungslinie"),
    ("Riga vuota (\\n\\n)", "Blank line (\\n\\n)"),
    ("Riga {line} fuori intervallo (1 – {max}).", "Zeile {line} außerhalb des Bereichs (1 – {max})."),
    ("Riga {n}", "Zeile {n}"),
    ("Riga:", "Zeile:"),
    ("Righe", "Zeilen"),
    ("Righe da esportare", "Zu exportierende Zeilen"),
    ("Righe:", "Zeilen:"),
    ("Rimossi {n} file ausiliari.", "Entfernt: {n} Hilfsdateien."),
    ("Rimpicciolisci", "Verkleinern"),
    ("Rimuove automaticamente gli ausiliari .aux/.toc/.lot/.lof/.out corrotti e rilancia la compilazione una sola volta.", "Entfernt beschädigte .aux/.toc/.lot/.lof/.out-Dateien automatisch und versucht die Kompilierung einmal erneut."),
    ("Rimuove automaticamente spazi e tabulazioni superflue alla fine di ogni riga prima del salvataggio.
Raccomandato per mantenere il codice pulito e i diff leggibili.", "Entfernt beim Speichern automatisch Leerzeichen und Tabulatoren am Zeilenende.
Empfohlen für sauberen Code und lesbare Diffs."),
    ("Rimuovi cartella", "Ordner entfernen"),
    ("Rimuovi cursori extra", "Zusätzliche Cursor entfernen"),
    ("Rimuovi dalla toolbar", "Remove from toolbar"),
    ("Rimuovi indicatori di errore", "Fehlerindikatoren entfernen"),
    ("Rimuovi marcatori", "Markierungen entfernen"),
    ("Rimuovi ogni N-esima riga (N):", "Jede N-te Zeile entfernen (N):"),
    ("Rimuovi ogni N-esima riga...", "Jede N-te Zeile entfernen..."),
    ("Rimuovi righe duplicate (in ordine)", "Doppelte Zeilen entfernen (geordnet)"),
    ("Rimuovi righe duplicate (ordinate)", "Doppelte Zeilen entfernen (sortiert)"),
    ("Rimuovi righe solo spazi", "Leerzeichen-Zeilen entfernen"),
    ("Rimuovi righe uniche", "Eindeutige Zeilen entfernen"),
    ("Rimuovi righe vuote", "Leere Zeilen entfernen"),
    ("Rimuovi selezionato", "Remove selected"),
    ("Rimuovi spazi finali", "Nachgestellte Leerzeichen entfernen"),
    ("Rimuovi spazi finali al salvataggio", "Nachgestellte Leerzeichen beim Speichern entfernen"),
    ("Rimuovi spazi in coda al salvataggio", "Nachgestellte Leerzeichen beim Speichern entfernen"),
    ("Rimuovi tutti i bookmark", "Alle Lesezeichen löschen"),
    ("Rimuovi tutti i mark", "Alle Markierungen entfernen"),
    ("Rinomina colonna", "Rename column"),
    ("Rinomina colonna…", "Rename column…"),
    ("Rinomina fallita:
{error}", "Umbenennen fehlgeschlagen:
{error}"),
    ("Rinomina simbolo", "Symbol umbenennen"),
    ("Rinomina…", "Umbenennen…"),
    ("Riparte dall'inizio quando si raggiunge la fine del documento", "Am Anfang neu beginnen, wenn das Dokumentende erreicht wurde"),
    ("Ripeti", "Wiederholen"),
    ("Ripristina come", "Wiederherstellen als"),
    ("Ripristina default", "Standard wiederherstellen"),
    ("Ripristina documenti non salvati all'avvio", "Nicht gespeicherte Dokumente beim Start wiederherstellen"),
    ("Ripristina sessione all'avvio", "Sitzung beim Start wiederherstellen"),
    ("Ripristinare tutte le scorciatoie ai valori predefiniti?", "Alle Tastenkürzel auf Standardwerte zurücksetzen?"),
    ("Risultati ricerca nei file", "Suchergebnisse in Dateien"),
    ("Risultato precedente", "Vorheriges Ergebnis"),
    ("Risultato precedente  (Shift+F4)", "Vorheriges Ergebnis  (Shift+F4)"),
    ("Risultato sostituzione:", "Ersetzungsergebnis:"),
    ("Risultato successivo", "Nächstes Ergebnis"),
    ("Risultato successivo  (F4)", "Nächstes Ergebnis  (F4)"),
    ("Risultato…", "Result…"),
    ("Ritardo aggiornamento (ms)", "Aktualisierungsverzögerung (ms)"),
    ("Ritardo aggiornamento:", "Aktualisierungsverzögerung:"),
    ("Rosso", "Rot"),
    ("Ruota split view", "Geteilte Ansicht drehen"),
    ("SELECT * (tutto)", "SELECT * (alle)"),
    ("SMB — Errore mount", "SMB — Einbindefehler"),
    ("SMB — Mount share", "SMB — Freigabe einbinden"),
    ("SOLA LETTURA", "SCHREIBGESCHÜTZT"),
    ("Salta", "Überspringen"),
    ("Salva", "Speichern"),
    ("Salva automaticamente ogni file modificato (già presente su disco) nel momento in cui l'applicazione perde il fuoco.
Non è necessario premere Ctrl+S per non perdere le modifiche.", "Speichert automatisch jede geänderte Datei (bereits auf der Festplatte), wenn die Anwendung den Fokus verliert.
Änderungen gehen nie verloren, ohne Strg+S drücken zu müssen."),
    ("Salva automaticamente prima di compilare", "Vor dem Erstellen automatisch speichern"),
    ("Salva automaticamente quando la finestra perde il fuoco", "Automatisch speichern, wenn das Fenster den Fokus verliert"),
    ("Salva come...", "Speichern unter..."),
    ("Salva come…", "Speichern unter…"),
    ("Salva foglio come…", "Save sheet as…"),
    ("Salva grafico", "Save chart"),
    ("Salva il foglio in un nuovo file scegliendo il formato", "Save the sheet to a new file choosing the format"),
    ("Salva il foglio sul disco (Ctrl+S)", "Save sheet to disk (Ctrl+S)"),
    ("Salva immagine clipboard", "Zwischenablage-Bild speichern"),
    ("Salva macro...", "Makro speichern..."),
    ("Salva prima il file per confrontarlo con la versione su disco.", "Datei zuerst speichern, um mit Disk-Version zu vergleichen."),
    ("Salva progetto", "Save project"),
    ("Salva sessione", "Sitzung speichern"),
    ("Salva subito una copia del file nella cartella backup quando viene aperto o salvato.
La copia viene aggiornata anche dal timer autobackup periodico.", "Speichert sofort eine Kopie der Datei im Backup-Ordner, wenn sie geöffnet oder gespeichert wird.
Die Kopie wird auch durch den periodischen Autobackup-Timer aktualisiert."),
    ("Salva tutto", "Alle speichern"),
    ("Salvataggio", "Speichern"),
    ("Salvataggio automatico nella cartella backup", "Automatisch im Backup-Ordner speichern"),
    ("Salvataggio fallito:
{err}", "Speichern fehlgeschlagen:
{err}"),
    ("Sblocca", "Lösen"),
    ("Scarica dipendenze Jodit…", "Jodit-Abhängigkeiten herunterladen…"),
    ("Scatole", "Boxen"),
    ("Scegli cartella di confronto", "Vergleichsordner wählen"),
    ("Scegli cartella...", "Ordner wählen..."),
    ("Scegli colore", "Farbe wählen"),
    ("Scegli colore…", "Farbe wählen…"),
    ("Scegli il servizio AI da usare.
Ogni provider richiede una propria chiave API (tranne Ollama, che è locale).", "KI-Dienst auswählen.
Jeder Anbieter benötigt einen eigenen API-Schlüssel (außer Ollama, das lokal läuft)."),
    ("Schede aperte", "Offene Tabs"),
    ("Schermo intero", "Vollbild"),
    ("Scorciatoia", "Tastenkürzel"),
    ("Scorciatoie", "Tastenkombinationen"),
    ("Scrittura", "Schreiben"),
    ("Scrivi BOM Unicode", "Unicode-BOM schreiben"),
    ("Scroll continuo / Pagina singola — in modalità pagina singola la rotella del mouse cambia pagina", "Endlos-Scroll / Einzelseite — im Einzelseitenmodus wechselt das Mausrad die Seiten"),
    ("Scroll continuo / Pagina singola — in modalità scroll continuo tutte le pagine sono visibili e SyncTeX funziona in entrambe le modalità", "Endlos-Scroll / Einzelseite — im Endlos-Scroll-Modus sind alle Seiten sichtbar und SyncTeX funktioniert in beiden Modi"),
    ("Se attivo, i risultati della nuova ricerca vengono ACCODATI a quelli già presenti,
senza cancellare le ricerche precedenti.
Puoi così vedere la cronologia di tutte le ricerche fatte.
Clicca sul titolo di una ricerca precedente (riga in blu) per ripristinarne i parametri nei campi.", "Wenn aktiv, werden neue Suchergebnisse an die vorhandenen ANGEHÄNGT,
ohne frühere Suchen zu löschen.
So sehen Sie den Verlauf aller durchgeführten Suchen.
Klicken Sie auf einen früheren Suchtitel (blaue Zeile), um dessen Parameter in die Felder wiederherzustellen."),
    ("Se cond è vera restituisce vero, altrimenti falso", "If cond is true returns true_val, otherwise false_val"),
    ("Se il file non termina con una riga vuota, la aggiunge automaticamente al salvataggio.
Richiesto da molti tool Unix e standard come POSIX.", "Fügt am Ende eine Leerzeile hinzu, falls die Datei noch keine hat.
Von vielen Unix-Tools und dem POSIX-Standard gefordert."),
    ("Se un file aperto viene modificato da un altro programma, lo ricarica automaticamente senza chiedere conferma.
Attenzione: eventuali modifiche non salvate in NotePadPQ vengono perse.", "Wenn eine geöffnete Datei von einem anderen Programm geändert wird, wird sie automatisch neu geladen.
Achtung: Nicht gespeicherte Änderungen in NotePadPQ gehen verloren."),
    ("Secondo elemento", "Zweites Element"),
    ("Segna o deseleziona l'attività sulla riga corrente.
Funziona su righe con - [ ] o - [x].", "Aufgabe in der aktuellen Zeile umschalten.
Funktioniert bei Zeilen mit - [ ] oder - [x]."),
    ("Segna tutto", "Alle markieren"),
    ("Segna/desegna attività", "Aufgabe umschalten"),
    ("Segnate {count} occorrenze.", "{count} Vorkommen markiert."),
    ("Segui il file (tail -f)", "Datei folgen (tail -f)"),
    ("Selettore colori...", "Farbwähler..."),
    ("Selettore schede", "Tab-Wechsler"),
    ("Seleziona colore", "Farbe auswählen"),
    ("Seleziona directory", "Verzeichnis auswählen"),
    ("Seleziona directory di ricerca", "Suchverzeichnis auswählen"),
    ("Seleziona foglio", "Tabelle auswählen"),
    ("Seleziona i preset da usare nella lista delle funzioni. I preset abilitati sostituiscono i parser integrati per quel linguaggio.", "Presets für die Funktionsliste auswählen. Aktivierte Presets ersetzen die eingebauten Parser für die jeweilige Sprache."),
    ("Seleziona immagine", "Bild auswählen"),
    ("Seleziona prima il testo da formattare.", "Bitte zuerst den zu formatierenden Text auswählen."),
    ("Seleziona prima un risultato nell'elenco.", "Wählen Sie zunächst ein Ergebnis aus der Liste."),
    ("Seleziona prossima occorrenza", "Nächstes Vorkommen auswählen"),
    ("Seleziona tutte le occorrenze", "Alle Vorkommen auswählen"),
    ("Seleziona tutto", "Alles auswählen"),
    ("Seleziona un ambiente da inserire:", "Umgebung zum Einfügen auswählen:"),
    ("Seleziona un profilo.", "Bitte ein Profil auswählen."),
    ("Seleziona uno o più file dal disco (non serve che siano aperti come tab)
e ne aggiunge il contenuto come contesto nel campo di input.", "Wählt eine oder mehrere Dateien von der Festplatte aus (sie müssen nicht als Tab geöffnet sein)
und fügt deren Inhalt als Kontext in das Eingabefeld ein."),
    ("Selezione: {n} caratteri", "Auswahl: {n} Zeichen"),
    ("Selezione: {rows}r × {cols}c ({cells} celle)", "Selection: {rows}r × {cols}c ({cells} cells)"),
    ("Separatore", "Trennzeichen"),
    ("Separatore di colonna", "Column delimiter"),
    ("Separatore:", "Trennzeichen:"),
    ("Server LSP non disponibile.", "LSP-Server nicht verfügbar."),
    ("Sessioni salvate:", "Gespeicherte Sitzungen:"),
    ("Sezionamento", "Gliederung"),
    ("Sezione", "Abschnitt"),
    ("Sezione *", "Abschnitt *"),
    ("Sfoglia directory", "Verzeichnis auswählen"),
    ("Sfoglia e seleziona la cartella di ricerca", "Suchordner durchsuchen und auswählen"),
    ("Sfoglia...", "Durchsuchen..."),
    ("Sfoglia…", "Durchsuchen…"),
    ("Share SMB:", "SMB-Freigabe:"),
    ("Simboli folding", "Folding symbols"),
    ("Simboli letterali", "Letterlike symbols"),
    ("Simboli miscellanei", "Miscellaneous symbols"),
    ("Simboli rapidi:", "Schnellsymbole:"),
    ("Simboli valuta", "Währungssymbole"),
    ("Sincronizza cursore", "Cursor synchronisieren"),
    ("Sincronizza cursore tra pannelli", "Cursor zwischen Panels synchronisieren"),
    ("Sincronizza zoom tra pannelli", "Zoom zwischen Panels synchronisieren"),
    ("Sincronizzazione FTP fallita — controlla il pannello FTP", "FTP-Synchronisierung fehlgeschlagen — FTP-Panel prüfen"),
    ("Sincronizzazione cursore ↔ anteprima", "Cursor ↔ Vorschau synchronisieren"),
    ("Singola riga (\\n)", "Single line (\\n)"),
    ("Sinistra", "Links"),
    ("Sinistra:", "Links:"),
    ("Sistema", "System"),
    ("Snippet per linguaggio", "Sprach-Snippets"),
    ("Sola lettura", "Schreibgeschützt"),
    ("Solo pagina", "Nur Seite"),
    ("Somma", "Summe"),
    ("Somma tutti i valori nel range
Es: =SUM(A1:A10)", "Sum all values in range
Ex: =SUM(A1:A10)"),
    ("Somma: {val}", "Sum: {val}"),
    ("Sopra", "Oben"),
    ("Sostituire tutte le occorrenze di \"{query}\" in {count} file?

Verranno SCRITTI {count} file su disco.", "Alle Vorkommen von \"{query}\" in {count} Dateien ersetzen?

Es werden {count} Dateien auf die Festplatte GESCHRIEBEN."),
    ("Sostituire {count} occorrenze di \"{query}\" in '{file}'?", "{count} Vorkommen von \"{query}\" in '{file}' ersetzen?"),
    ("Sostituisce \\hline con i comandi booktabs:
  riga 0 → \\toprule
  righe intermedie → \\midrule
  riga finale → \\bottomrule
Richiede \\usepackage{booktabs}", "Ersetzt \\hline durch booktabs-Befehle:
  Zeile 0 → \\toprule
  mittlere Zeilen → \\midrule
  letzte Zeile → \\bottomrule
Erfordert \\usepackage{booktabs}"),
    ("Sostituisce il contenuto dell'editor attivo con l'ultima risposta AI.
Se la risposta contiene un unico blocco codice, viene estratto automaticamente;
altrimenti viene usato il testo completo.

L'operazione è annullabile con Ctrl+Z.", "Ersetzt den Inhalt des aktiven Editors durch die letzte KI-Antwort.
Wenn die Antwort genau einen Codeblock enthält, wird er automatisch extrahiert;
ansonsten wird der vollständige Text verwendet.

Der Vorgang kann mit Strg+Z rückgängig gemacht werden."),
    ("Sostituisce il testo in tutti i documenti aperti", "Text in allen geöffneten Dokumenten ersetzen"),
    ("Sostituisce la prossima occorrenza trovata", "Das nächste gefundene Vorkommen ersetzen"),
    ("Sostituisce la query trovata nel risultato selezionato con il testo del campo qui sopra", "Ersetzt die gefundene Abfrage im ausgewählten Ergebnis durch den obigen Text"),
    ("Sostituisce le corrispondenze una alla volta, con conferma per ciascuna", "Treffer einzeln ersetzen, mit Bestätigung für jeden"),
    ("Sostituisce tutte le corrispondenze nei file su disco", "Alle Treffer in Dateien auf dem Datenträger ersetzen"),
    ("Sostituisce tutte le occorrenze della query nell'editor corrente con il testo del campo qui sopra", "Ersetzt alle Vorkommen der Abfrage im aktuellen Editor durch den obigen Text"),
    ("Sostituisce tutte le occorrenze nel documento", "Alle Vorkommen im Dokument ersetzen"),
    ("Sostituisci", "Ersetzen"),
    ("Sostituisci con", "Ersetzen durch"),
    ("Sostituisci con:", "Ersetzen durch:"),
    ("Sostituisci in tutti i documenti aperti", "In allen offenen Dokumenten ersetzen"),
    ("Sostituisci in tutti i file", "In allen Dateien ersetzen"),
    ("Sostituisci nei file", "In Dateien ersetzen"),
    ("Sostituisci questa corrispondenza", "Diesen Treffer ersetzen"),
    ("Sostituisci selezionato", "Ausgewähltes ersetzen"),
    ("Sostituisci tutte le corrispondenze in questo file", "Alle Treffer in dieser Datei ersetzen"),
    ("Sostituisci tutte le occorrenze in TUTTI i file dei risultati.
ATTENZIONE: scrive i file su disco.", "Alle Vorkommen in ALLEN Dateien ersetzen.
ACHTUNG: schreibt Dateien auf die Festplatte."),
    ("Sostituisci tutti", "Alle ersetzen"),
    ("Sostituisci tutto", "Alle ersetzen"),
    ("Sostituisci uno per uno", "Einzeln ersetzen"),
    ("Sostituisci...", "Ersetzen..."),
    ("Sostituite {count} occorrenze in {n_files} file.", "{count} Vorkommen in {n_files} Dateien ersetzt."),
    ("Sostituite {count} occorrenze.", "{count} Vorkommen ersetzt."),
    ("Sostituzione (backreference)", "Ersetzung (Rückreferenz)"),
    ("Sostituzione in corso...", "Ersetze..."),
    ("Sotto", "Unten"),
    ("Sotto-sottosezione", "Unterunterabschnitt"),
    ("Sotto-sottosezione *", "Unterunterabschnitt *"),
    ("Sottodirectory", "Unterordner"),
    ("Sottolineato", "Unterstrichen"),
    ("Sottosezione", "Unterabschnitt"),
    ("Sottosezione *", "Unterabschnitt *"),
    ("Sottostringa: n caratteri da posizione start
Es: =MID(A1,2,5)", "Substring: n chars from position start
Ex: =MID(A1,2,5)"),
    ("Sovrascrivi", "Überschreiben"),
    ("Spaziatura verticale", "Vertikaler Abstand"),
    ("Spazio Orizzontale", "Horizontaler Abstand"),
    ("Spiega", "Erklären"),
    ("Sposta giù", "Nach unten"),
    ("Sposta il mouse sulla griglia", "Maus über Raster bewegen"),
    ("Sposta minimap a sinistra/destra", "Minimap links/rechts verschieben"),
    ("Sposta su", "Nach oben"),
    ("Sposta tab nell'altro pannello", "Tab in anderes Panel verschieben"),
    ("Spostare il file '{name}' nel cestino?", "Datei '{name}' in den Papierkorb verschieben?"),
    ("Spostare la cartella '{name}' e tutto il suo contenuto nel cestino?", "Ordner '{name}' mit seinem gesamten Inhalt in den Papierkorb verschieben?"),
    ("Stai usando l'ultima versione disponibile ({current}).
Nessun aggiornamento necessario.", "Sie verwenden die neueste verfügbare Version ({current}).
Kein Update erforderlich."),
    ("Stampa", "Drucken"),
    ("Stampa il documento PDF", "PDF-Dokument drucken"),
    ("Stampa...", "Drucken..."),
    ("Statistica", "Statistik"),
    ("Statistiche colonna…", "Spaltenstatistiken…"),
    ("Stile bibliografia", "Bibliographiestil"),
    ("Stile:", "Stil:"),
    ("Stili di carattere", "Zeichenstile"),
    ("Strumenti", "Werkzeuge"),
    ("Struttura", "Struktur"),
    ("Struttura JSON/XML", "JSON/XML-Struktur"),
    ("Struttura LaTeX", "LaTeX-Struktur"),
    ("Struttura documento", "Dokumentstruktur"),
    ("Struttura sezione", "Abschnittsebene"),
    ("Su", "Nach oben"),
    ("Su:", "Oben:"),
    ("Successivo (F3)", "Nächstes (F3)"),
    ("Suggerimenti", "Vorschläge"),
    ("Supporta il progetto (PayPal)...", "Projekt unterstützen (PayPal)..."),
    ("SyncTeX attivo: clicca sul PDF per andare alla riga nel sorgente", "SyncTeX aktiv: auf PDF klicken, um zur Quellzeile zu springen"),
    ("Sì", "Ja"),
    ("Sì → git stash push  (salva le modifiche non committate)
No → git stash pop   (ripristina le modifiche salvate)", "Ja → git stash push  (nicht committete Änderungen speichern)
Nein → git stash pop   (gespeicherte Änderungen wiederherstellen)"),
    ("Tabella", "Tabelle"),
    ("Tabella Markdown", "Markdown table"),
    ("Tabella caricata: usa il pulsante 'Esporta' per salvarla su file.", "Tabelle geladen: Mit der Schaltfläche 'Exportieren' in eine Datei speichern."),
    ("Tabella rapida", "Schnelltabelle"),
    ("Tabulazione  \\t", "Tabulator  \\t"),
    ("Taglia", "Ausschneiden"),
    ("Taglia margini bianchi", "Weiße Ränder abschneiden"),
    ("Taglio a Destra (Right)", "Rechts beschneiden"),
    ("Taglio a Sinistra (Left)", "Links beschneiden"),
    ("Taglio in Alto (Top)", "Oben beschneiden"),
    ("Taglio in Basso (Bottom)", "Unten beschneiden"),
    ("Task", "Aufgabe"),
    ("Task completato", "Aufgabe abgeschlossen"),
    ("Task fallito", "Aufgabe fehlgeschlagen"),
    ("Tema", "Design"),
    ("Tema attivo:", "Aktives Design:"),
    ("Tema esportato in {path}", "Design exportiert nach {path}"),
    ("Tema importato: {name}", "Design importiert: {name}"),
    ("Termina processo", "Prozess beenden"),
    ("Terminale", "Terminal"),
    ("Terminale esterno", "Externes Terminal"),
    ("Terminale non disponibile: inizializzazione OpenGL fallita (GLX/EGL).
Imposta LIBGL_ALWAYS_SOFTWARE=1 prima del lancio se mancano i driver GPU.", "Terminal nicht verfügbar: OpenGL-Initialisierung fehlgeschlagen (GLX/EGL).
Setze LIBGL_ALWAYS_SOFTWARE=1 vor dem Start, falls GPU-Treiber fehlen."),
    ("Terminale:", "Terminal:"),
    ("Terminato con errore (codice {code}).", "Mit Fehler beendet (Code {code})."),
    ("Terminatore di riga impostato a {ending}.", "Zeilenende auf {ending} gesetzt."),
    ("Terzo elemento", "Drittes Element"),
    ("Test unitari", "Unit-Tests"),
    ("Testa", "Testen"),
    ("Testa connessione", "Verbindung testen"),
    ("Tester Espressioni Regolari", "Regulärer Ausdrucks-Tester"),
    ("Tester espressioni regolari...", "Reguläre Ausdrücke testen..."),
    ("Testo (smart)", "Text (smart)"),
    ("Testo alt:", "Alt-Text:"),
    ("Testo completo", "Vollständiger Text"),
    ("Testo da cercare in tutti i documenti aperti", "Text, der in allen geöffneten Dokumenten gesucht werden soll"),
    ("Testo da cercare nei file. Supporta espressioni regolari se l'opzione è attiva.", "Text, der in Dateien gesucht werden soll. Unterstützt reguläre Ausdrücke, wenn aktiviert."),
    ("Testo da inserire su ogni riga…", "Text to insert on each line…"),
    ("Testo del link:", "Linktext:"),
    ("Testo dell'abstract.", "Abstract-Text."),
    ("Testo di input…", "Input text…"),
    ("Testo di test", "Testtext"),
    ("Testo esteso della didascalia (opzionale)", "Erweiterter Beschriftungstext (optional)"),
    ("Testo esteso:", "Erweiterter Text:"),
    ("Testo normale", "Klartext"),
    ("Testo sostitutivo da applicare a tutti i documenti aperti", "Ersetzungstext, der in allen geöffneten Dokumenten angewendet werden soll"),
    ("Testo sostitutivo. Lascia vuoto per eliminare le corrispondenze.", "Ersatztext. Leer lassen, um Treffer zu löschen."),
    ("Testo sostitutivo. Puoi usare \\1, \\2… per i gruppi regex.", "Ersetzungstext. Verwenden Sie \\1, \\2… für Regex-Gruppenreferenzen."),
    ("Testo sostituzione…", "Ersatztext…"),
    ("Testo su due colonne.", "Text auf zwei Spalten."),
    ("Testo:", "Text:"),
    ("Tipo", "Typ"),
    ("Tipo di indentazione", "Einzugsart"),
    ("Tipografia intelligente", "Intelligente Typografie"),
    ("Tipografia intelligente (virgolette, em dash, ellissi)", "Intelligente Typografie (Anführungszeichen, Gedankenstrich, Ellipse)"),
    ("Token disponibili: {tokens}", "Verfügbare Platzhalter: {tokens}"),
    ("Toolbar linguaggio (LaTeX/Markdown)", "Sprach-Toolbar (LaTeX/Markdown)"),
    ("Totale pagine", "Gesamtseiten"),
    ("Traduci commenti", "Kommentare übersetzen"),
    ("Traduttore colori", "Farben-Übersetzer"),
    ("Trascina un file dal pannello file: al centro lo apri qui, su un bordo crei un nuovo pannello", "Ziehe eine Datei aus dem Dateibrowser: In der Mitte wird sie hier geöffnet, an einem Rand entsteht ein neuer Bereich"),
    ("Trascinare qui i file da aprire.", "Dateien hier ablegen, um sie zu öffnen."),
    ("Trasparente", "Transparent"),
    ("Trova l'occorrenza precedente (Shift+F3)", "Vorheriges Vorkommen suchen (Shift+F3)"),
    ("Trova la prossima occorrenza (F3)", "Nächstes Vorkommen suchen (F3)"),
    ("Trova precedente", "Vorheriges suchen"),
    ("Trova successivo", "Weitersuchen"),
    ("Trova tutte le occorrenze e mostrale per la sostituzione selettiva", "Alle Treffer finden und zur selektiven Ersetzung auflisten"),
    ("Trova tutto", "Alle finden"),
    ("Trovate {count} corrispondenze in {files} file.
Sostituire tutte? I file su disco verranno modificati.", "{count} Treffer in {files} Datei(en) gefunden.
Alle ersetzen? Dateien auf der Festplatte werden geändert."),
    ("Trovato! Compila i campi dalla scheda \"Nuova voce\".", "Gefunden! Felder im Tab \"Neuer Eintrag\" ausfüllen."),
    ("Tu", "Du"),
    ("Tutte le righe (ri-esegue la query senza limite)", "Alle Zeilen (führt die Abfrage ohne Limit erneut aus)"),
    ("Tutte le righe come dati", "Alle Zeilen als Daten"),
    ("Tutti i file (*)", "Alle Dateien (*)"),
    ("URL del motore di ricerca. Usa {query} come segnaposto per la parola cercata.
Esempio: https://example.com/search?q={query}", "Suchmaschinen-URL. Verwende {query} als Platzhalter für das gesuchte Wort.
Beispiel: https://example.com/search?q={query}"),
    ("Ultimi n caratteri da destra
Es: =RIGHT(A1,4)", "Last n characters from right
Ex: =RIGHT(A1,4)"),
    ("Unisce due o più stringhe
Es: =CONCAT(A1,\" \",B1)", "Join two or more strings
Ex: =CONCAT(A1,\" \",B1)"),
    ("Unisci colonne:", "Spalten zusammenführen:"),
    ("Unisci righe", "Zeilen zusammenfügen"),
    ("Upload fallito — vedi barra di stato.", "Upload fehlgeschlagen — siehe Statusleiste."),
    ("Upload fallito: {error}", "Upload fehlgeschlagen: {error}"),
    ("Usa booktabs  (\\toprule / \\midrule / \\bottomrule)", "Booktabs verwenden  (\\toprule / \\midrule / \\bottomrule)"),
    ("Usa booktabs (\\toprule, \\midrule, \\bottomrule)", "Booktabs verwenden (\\toprule, \\midrule, \\bottomrule)"),
    ("Usa espressioni regolari nella ricerca nei file", "Reguläre Ausdrücke bei der Dateisuche verwenden"),
    ("Usa espressioni regolari nella ricerca su tutti i documenti aperti", "Reguläre Ausdrücke bei der Suche in allen Dokumenten verwenden"),
    ("Usa spazi al posto di tab", "Leerzeichen statt Tabulatoren verwenden"),
    ("Usa tabulazioni (invece di spazi)", "Tabulatoren verwenden (anstelle von Leerzeichen)"),
    ("Utente:", "Benutzer:"),
    ("Utilità", "Dienstprogramme"),
    ("Vai a pagina {n}", "Gehe zu Seite {n}"),
    ("Vai a... (file, riga, simbolo)", "Gehe zu... (Datei, Zeile, Symbol)"),
    ("Vai all'errore precedente", "Zum vorherigen Build-Fehler"),
    ("Vai all'errore successivo", "Zum nächsten Build-Fehler"),
    ("Vai alla corrispondenza (parentesi/ambiente)", "Gehe zu passender Klammer"),
    ("Vai alla definizione", "Zur Definition"),
    ("Vai alla home", "Zum Heimverzeichnis"),
    ("Vai alla riga", "Zur Zeile gehen"),
    ("Vai alla riga (1 – {max}):", "Gehe zu Zeile (1 – {max}):"),
    ("Vai alla riga...", "Gehe zu Zeile..."),
    ("Valore", "Value"),
    ("Valore assoluto
Es: =ABS(A1)", "Absolute value
Ex: =ABS(A1)"),
    ("Valore attributo", "Attribute value"),
    ("Valore iniziale:", "Anfangswert:"),
    ("Valore massimo nel range
Es: =MAX(C1:C100)", "Maximum value in range
Ex: =MAX(C1:C100)"),
    ("Valore minimo nel range
Es: =MIN(C1:C100)", "Minimum value in range
Ex: =MIN(C1:C100)"),
    ("Valori tutti zero", "All values are zero"),
    ("Variabili disponibili", "Verfügbare Variablen"),
    ("Varianza", "Varianz"),
    ("Varie tecniche", "Miscellaneous technical"),
    ("Verbose (x)", "Ausführlich (x)"),
    ("Verde", "Grün"),
    ("Versione", "Version"),
    ("Versione su disco aperta per confronto.", "Disk-Version zum Vergleich geöffnet."),
    ("Versione {version} disponibile.", "Version {version} ist verfügbar."),
    ("Viola", "Lila"),
    ("Virgola  ,", "Komma  ,"),
    ("Vista divisa", "Geteilte Ansicht"),
    ("Visualizza", "Ansicht"),
    ("Visualizzatore Hex", "Hex-Betrachter"),
    ("Visualizzatore PDF", "PDF-Betrachter"),
    ("Visualizzazione", "Anzeige"),
    ("Vuoto", "Leer"),
    ("WORKGROUP  oppure  DOMINIO.LOCAL", "WORKGROUP  oder  DOMÄNE.LOCAL"),
    ("X  —  auto-width  [tabularx]", "X  —  auto-Breite  [tabularx]"),
    ("Zona di split:", "Split-Bereich:"),
    ("Zona morta modalità dattilografo:", "Schreibmaschinen-Totzone:"),
    ("Zoom avanti  [Ctrl++]", "Vergrößern  [Strg++]"),
    ("Zoom indietro  [Ctrl+-]", "Verkleinern  [Strg+-]"),
    ("Zoom predefinito", "Zoom zurücksetzen"),
    ("[Errore] {error}", "[Fehler] {error}"),
    ("[Nessun comando '{action}' nel profilo {profile}]", "[Kein Befehl '{action}' in Profil {profile}]"),
    ("[Nessun profilo per {suffix}]", "[Kein Profil für {suffix}]"),
    ("\\[…\\]  (blocco)", "\\[…\\]  (Block)"),
    ("\\begin{align}  (allineata)", "\\begin{align}  (ausgerichtet)"),
    ("\\begin{equation}  (equazione numerata)", "\\begin{equation}  (nummeriert)"),
    ("\\begin{gather}  (raccolta)", "\\begin{gather}  (gesammelt)"),
    ("\\label{}  (etichetta)", "\\label{}  (Bezeichnung)"),
    ("\\ref{}  (riferimento)", "\\ref{}  (Verweis)"),
    ("align (multi-riga numerata)", "align (mehrzeilig nummeriert)"),
    ("align* (multi-riga non numerata)", "align* (mehrzeilig nicht nummeriert)"),
    ("c  —  centro", "c  —  zentriert"),
    ("capitolo", "Kapitel"),
    ("caratteri", "Zeichen"),
    ("centrato", "zentriert"),
    ("col", "Sp."),
    ("colonna corrente del cursore", "aktuelle Cursor-Spalte"),
    ("destra", "rechts"),
    ("directory del file", "Verzeichnis der Datei"),
    ("eq:etichetta (opzionale)", "eq:bezeichnung (optional)"),
    ("equation (numerata)", "equation (nummeriert)"),
    ("equation* (non numerata)", "equation* (nicht nummeriert)"),
    ("es.  red   #FF5500   255,85,0   rgb(0,128,255)   hsl(200,80%,50%)", "e.g.  red   #FF5500   255,85,0   rgb(0,128,255)   hsl(200,80%,50%)"),
    ("es. (\\w+)\\s+(\\d+)", "e.g. (\\w+)\\s+(\\d+)"),
    ("es. 11111111", "e.g. 11111111"),
    ("es. 255", "e.g. 255"),
    ("es. 377", "e.g. 377"),
    ("es. 400 oppure 50%", "z.B. 400 oder 50%"),
    ("es. E = mc^2  oppure  \\frac{a}{b} = \\sqrt{c^2 - d^2}", "z.B. E = mc^2  oder  \\frac{a}{b} = \\sqrt{c^2 - d^2}"),
    ("es. FF", "e.g. FF"),
    ("es. \\1 - \\2  oppure  \\g<nome>", "e.g. \\1 - \\2  or  \\g<name>"),
    ("es. documents  oppure  homes", "z. B. documents  oder  homes"),
    ("es. llr  o  l|c|r", "z.B. llr  oder  l|c|r"),
    ("es. myterm --workdir {DIR}", "z.B. myterm --workdir {DIR}"),
    ("estensione con punto", "Erweiterung mit Punkt"),
    ("file corrente", "aktuelle Datei"),
    ("file,riga,colonna,testo", "Datei,Zeile,Spalte,Text"),
    ("git add . + git commit — Apre un dialog per scegliere
i file da includere e scrivere il messaggio di commit.", "git add . + git commit — Öffnet einen Dialog zur Auswahl
der einzubindenden Dateien und zum Schreiben der Commit-Nachricht."),
    ("git pull — Scarica e integra le modifiche dal remote.
Mantiene il repo locale sincronizzato con il server.", "git pull — Änderungen vom Remote herunterladen und integrieren.
Hält das lokale Repo mit dem Server synchron."),
    ("git push — Carica i commit locali sul remote.
Richiede almeno un remote configurato (es. origin).", "git push — Lokale Commits auf den Remote hochladen.
Erfordert mindestens einen konfigurierten Remote (z.B. origin)."),
    ("gruppo {n}", "group {n}"),
    ("iNVERTI mAIUSCOLO/mINUSCOLO", "gROSS-/kLEINSCHREIBUNG uMKEHREN"),
    ("immagine", "Bild"),
    ("it", "de"),
    ("l  —  sinistra", "l  —  links"),
    ("link", "Link"),
    ("minuscolo", "kleinbuchstaben"),
    ("minuti", "Minuten"),
    ("modificato", "geändert"),
    ("mount.cifs non trovato.
Installa: sudo apt install cifs-utils", "mount.cifs nicht gefunden.
Installieren: sudo apt install cifs-utils"),
    ("nessuno", "keiner"),
    ("nome file con estensione", "Dateiname mit Erweiterung"),
    ("nome file senza estensione", "Dateiname ohne Erweiterung"),
    ("o", "oder"),
    ("paragrafo", "Absatz"),
    ("paramiko non installato.
Esegui: pip install paramiko", "paramiko ist nicht installiert.
Ausführen: pip install paramiko"),
    ("parole", "Wörter"),
    ("parte", "Teil"),
    ("percorso completo del file", "vollständiger Dateipfad"),
    ("percorso completo senza estensione", "vollständiger Pfad ohne Erweiterung"),
    ("piccola", "klein"),
    ("p{3cm}  —  paragrafo", "p{3cm}  —  Absatz"),
    ("r  —  destra", "r  —  rechts"),
    ("riga corrente del cursore", "aktuelle Cursor-Zeile"),
    ("riga {line:>5}  col {col}", "Zeile {line:>5}  Sp. {col}"),
    ("righe", "Zeilen"),
    ("selezione", "Auswahl"),
    ("senza_nome", "unbenannt"),
    ("sezione", "Abschnitt"),
    ("sinistra", "links"),
    ("sintassi", "Syntax"),
    ("sottoparagrafo", "Unterabsatz"),
    ("sottosezione", "Unterabschnitt"),
    ("sottosottosezione", "Unterunterabschnitt"),
    ("tab:etichetta", "tab:bezeichnung"),
    ("tabularx  —  larghezza fissa (col X)", "tabularx  —  feste Breite (X-Sp.)"),
    ("tabulary  —  colonne adattive (L/C/R)", "tabulary  —  adaptive Spalten (L/C/R)"),
    ("testo letterale qui", "wörtlicher Text hier"),
    ("vuoto = non applicabile", "leer = nicht anwendbar"),
    ("xltabular  —  multipage + larghezza fissa", "xltabular  —  mehrseitig + feste Breite"),
    ("{DIR} = cartella del file corrente", "{DIR} = Ordner der aktuellen Datei"),
    ("{count} elementi in {path}", "{count} Einträge in {path}"),
    ("{count} file hanno modifiche non salvate.
Salvare tutto prima di chiudere?", "{count} Dateien enthalten nicht gespeicherte Änderungen.
Alle vor dem Schließen speichern?"),
    ("{count} parole", "{count} Wörter"),
    ("{count} simboli trovati  {lang}", "{count} symbols found  {lang}"),
    ("{current} di {total}", "{current} von {total}"),
    ("{matches} corrispondenze", "{matches} Treffer"),
    ("{n} file ausiliari rimossi: {files}", "{n} Hilfsdateien entfernt: {files}"),
    ("{n} match trovati", "{n} Treffer gefunden"),
    ("{n} numeri trovati", "{n} Zahlen gefunden"),
    ("{n} pagine", "{n} Seiten"),
    ("|  —  singolo", "|  —  einfach"),
    ("||  —  doppio", "||  —  doppelt"),
    ("È disponibile una nuova versione!
Versione corrente: {current}
Nuova versione: {latest}

Vuoi aprire la pagina per scaricare l'aggiornamento?", "Eine neue Version ist verfügbar!
Aktuelle Version: {current}
Neue Version: {latest}

Möchten Sie die Seite öffnen, um das Update herunterzuladen?"),
    ("— Nessun profilo —", "— Kein Profil —"),
    ("— automatico —", "— automatisch —"),
    ("… {n} problemi in altri file del workspace (non mostrati)", "… {n} Probleme in anderen Dateien des Arbeitsbereichs (ausgeblendet)"),
    ("↗ Vai alla riga", "↗ Zur Zeile gehen"),
    ("↵ Enter o doppio click per aprire la sezione nel manuale", "↵ Enter oder Doppelklick, um den Abschnitt im Handbuch zu öffnen"),
    ("⇅ Scambia", "⇅ Tauschen"),
    ("− Righe sel.", "− Del. rows"),
    ("⌫ Pulisci", "⌫ Clear"),
    ("① Pannello 1", "① Bereich 1"),
    ("② Pannello 2", "② Bereich 2"),
    ("─────── Separatore ───────", "─────── Separator ───────"),
    ("▶  Profilo attivo:  <b>{name}</b>", "▶  Aktives Profil:  <b>{name}</b>"),
    ("▶ Esegui", "▶ Ausführen"),
    ("▶ {action} in corso — profilo: {profile} …", "▶ {action} läuft — Profil: {profile} …"),
    ("⚠  Modifiche non salvate", "⚠  Nicht gespeicherte Änderungen"),
    ("⚠ 'cryptography' non installata.
Solo XOR e Caesar disponibili.
Installa con: pip install cryptography", "⚠ 'cryptography' nicht installiert.
Nur XOR und Caesar verfügbar.
Installieren mit: pip install cryptography"),
    ("⚠ Con dimensioni specificate viene inserito HTML (<img>): non tutti i renderer Markdown supportano questo formato.", "⚠ Bei angegebenen Abmessungen wird HTML eingefügt (<img>): nicht alle Markdown-Renderer unterstützen dieses Format."),
    ("⚠ Conflitto con: {action}", "⚠ Konflikt mit: {action}"),
    ("⚠ Directory non valida", "⚠ Ungültiges Verzeichnis"),
    ("⚠ Inserisci il testo da cercare", "⚠ Suchtext eingeben"),
    ("⚠ Regex non valida: {error}", "⚠ Ungültiger regulärer Ausdruck: {error}"),
    ("⚠ ollama non raggiungibile", "⚠ ollama nicht erreichbar"),
    ("⚠️ [Magic Comment ignorato: il file root '{file}' non esiste in {dir}]", "⚠️ [Magic Comment ignoriert: Root-Datei '{file}' nicht gefunden in {dir}]"),
    ("⚠️ [Magic Comment richiede '{program}', ma nessun profilo di build corrisponde: uso il profilo configurato]", "⚠️ [Magic Comment fordert '{program}', aber kein passendes Build-Profil gefunden: verwende das konfigurierte Profil]"),
    ("⚡ Modalità Draft (nessun pdf prodotto)", "⚡ Draft-Modus (kein PDF)"),
    ("✅ Applica modifiche e Chiudi", "✅ Apply changes and Close"),
    ("✏ Chiedi sulla selezione", "✏ Auswahl fragen"),
    ("✏ Sostituisci questa occorrenza", "✏ Dieses Vorkommen ersetzen"),
    ("✏ Sostituisci tutte le occorrenze", "✏ Alle Vorkommen ersetzen"),
    ("✓  Override salvato (sovrascrive il built-in)", "✓  Override gespeichert (überschreibt Built-in)"),
    ("✓  Profilo salvato", "✓  Profil gespeichert"),
    ("✓ Aperto: {path}", "✓ Geöffnet: {path}"),
    ("✓ Caricato: {path}", "✓ Hochgeladen: {path}"),
    ("✓ Connesso a {user}@{host}:{port}", "✓ Verbunden mit {user}@{host}:{port}"),
    ("✓ Creato: {path}", "✓ Erstellt: {path}"),
    ("✓ Montata: {path}", "✓ Eingebunden: {path}"),
    ("✓ Share montata con successo:
{path}", "✓ Freigabe erfolgreich eingebunden:
{path}"),
    ("✓ Share montata in:
{path}

Puoi aprire i file direttamente da quella cartella.", "✓ Freigabe eingebunden unter:
{path}

Sie können Dateien direkt von diesem Ordner öffnen."),
    ("✓ Sostituite {count} occorrenze in {files} file", "✓ {count} Vorkommen in {files} Datei(en) ersetzt"),
    ("✓ {count} occorrenze", "✓ {count} Vorkommen"),
    ("✓ {matches} corrispondenze", "✓ {matches} Treffer"),
    ("✓ {matches} corrispondenze in {files} file", "✓ {matches} Treffer in {files} Datei(en)"),
    ("✔ Profilo attivo (impostato manualmente)", "✔ Aktives Profil (manuell gesetzt)"),
    ("✔ Profilo attivo per il file corrente", "✔ Aktives Profil für die aktuelle Datei"),
    ("✕ Annulla", "✕ Cancel"),
    ("✗  Inserisci un nome per il profilo", "✗  Enter a name for the profile"),
    ("✗  PDF non trovato  — profilo: {profile}", "✗  PDF not found  — profile: {profile}"),
    ("✗ Pulisci", "✗ Clear"),
    ("✦ Installa ora", "✦ Jetzt installieren"),
    ("✨ Genera SQL", "✨ Generate SQL"),
    ("⬅ Copia a Sinistra", "⬅ Copy to Left"),
    ("⬇ Esporta…", "⬇ Export…"),
    ("🎨 Colore {color_num}: {count} occorrenze evidenziate", "🎨 Farbe {color_num}: {count} Vorkommen hervorgehoben"),
    ("🎨 Tutti i mark rimossi", "🎨 Alle Markierungen entfernt"),
    ("💾  Salva corrente...", "💾  Aktuelle speichern..."),
    ("💾 Salva", "💾 Speichern"),
    ("💾 Salva immagine…", "💾 Save image…"),
    ("📁 Nuova cartella", "📁 Neuer Ordner"),
    ("📂  Carica", "📂  Laden"),
    ("📂 Cerca nei file", "📂 In Dateien suchen"),
    ("📄 Chiedi sul file", "📄 Datei fragen"),
    ("📄 Nuovo file", "📄 Neue Datei"),
    ("📊 Column Statistics  (copiato)", "📊 Column Statistics  (kopiert)"),
    ("📋 Copia come CSV", "📋 Als CSV kopieren"),
    ("📋 Copia output", "📋 Ausgabe kopieren"),
    ("📋 Copia posizione (file:riga)", "📋 Position kopieren (Datei:Zeile)"),
    ("📋 Copia testo riga", "📋 Zeilentext kopieren"),
    ("📋 Copia tutti i risultati", "📋 Alle Ergebnisse kopieren"),
    ("📋 Copia tutto", "📋 Alles kopieren"),
    ("📤 Esporta/Salva come…", "📤 Export/Save as…"),
    ("🔍  Filtra oggetti…", "🔍  Filter objects…"),
    ("🔍 \"{query}\"  ({total} occorrenze in {n_files} file)", "🔍 \"{query}\"  ({total} Treffer in {n_files} Dateien)"),
    ("🔍 \"{query}\" — 1 occorrenza in 1 file", "🔍 \"{query}\" — 1 Treffer in 1 Datei"),
    ("🔍 \"{query}\" — {total} occorrenz{s} in {n_files} file{fs}", "🔍 \"{query}\" — {total} Treffer in {n_files} Datei{fs}"),
    ("🔍 Cerca nei risultati…", "🔍 In Ergebnissen suchen…"),
    ("🔍 Cerca nel documento", "🔍 Im Dokument suchen"),
    ("🔍 Cerca nel documento aperto…", "🔍 Im geöffneten Dokument suchen…"),
    ("🔍 Filtra nei risultati", "🔍 Ergebnisse filtern"),
    ("🔍 Filtra risultati…", "🔍 Ergebnisse filtern…"),
    ("🔍 Filtra:", "🔍 Filter:"),
    ("🔍 Ricerca in corso…", "🔍 Suche läuft…"),
    ("🗑  Elimina", "🗑  Löschen"),
    ("🗑 Pulisci", "🗑 Löschen"),
    ("🗑 Pulisci tutti i risultati", "🗑 Alle Ergebnisse löschen"),
    ("🪄 [Magic Comment rilevato: compilo file root -> {root}]", "🪄 [Magic Comment erkannt: kompiliere Root-Datei -> {root}]"),
    ("🪄 [Magic Comment: compilo con {program} (profilo: {profile})]", "🪄 [Magic Comment: kompiliere mit {program} (Profil: {profile})]"),
];

pub const ES: &[(&str, &str)] = &[
    ("$…$  (inline)", "$…$  (en línea)"),
    ("(apri un file per scoprire i task del progetto)", "(abrir un archivo para descubrir las tareas del proyecto)"),
    ("(cartella predefinita dati utente)", "(carpeta de datos de usuario predeterminada)"),
    ("(disabilitato)", "(deshabilitado)"),
    ("(in fondo se nessuna riga è selezionata)", "(at the end if no row is selected)"),
    ("(nessun comando build per questo profilo)", "(sin comando de build para este perfil)"),
    ("(nessun comando compile per questo profilo)", "(sin comando de compilación para este perfil)"),
    ("(nessun comando run per questo profilo)", "(sin comando de ejecución para este perfil)"),
    ("(nessun file aperto — profilo non determinato)", "(ningún archivo abierto — perfil no determinado)"),
    ("(nessun profilo)", "(sin perfil)"),
    ("(nessun suggerimento)", "(sin sugerencias)"),
    ("(nessun task trovato in {dir})", "(no task found in {dir})"),
    ("(nessuna query recente)", "(sin consultas recientes)"),
    ("(prime {max_items} righe mostrate)", "(mostrando {max_items} primeras lineas)"),
    ("(solo LaTeX e Markdown)", "(LaTeX and Markdown only)"),
    ("(vuoto)", "(vacío)"),
    ("+ Accoda", "+ Agregar"),
    ("+ Nuova…", "+ Nueva…"),
    ("+ Separatore", "+ Separador"),
    ("+Gruppo", "+Group"),
    ("0 match trovati", "0 coincidencias"),
    ("0 risultati per «{query}»", "0 resultados para «{query}»"),
    ("1 match trovato", "1 coincidencia"),
    ("A capo automatico", "Ajuste de línea"),
    ("Abbassa sezione", "Bajar sección"),
    ("Abilita", "Habilitar"),
    ("Abilita autobackup periodico", "Habilitar copia de seguridad periódica"),
    ("Abilita autocompletamento", "Habilitar autocompletar"),
    ("Abilita il ragionamento esteso di Claude (Opus 4.7 e Sonnet 4.5-thinking).

Con questa opzione attiva, il modello 'pensa' prima di rispondere:
analizza il problema da più angolazioni e produce risposte più accurate
su matematica, logica, codice complesso e pianificazione.

Svantaggio: usa molti più token e la risposta arriva più lentamente.", "Activar el razonamiento extendido de Claude (Opus 4.7 y Sonnet 4.5-thinking).

Con esta opción activa, el modelo 'piensa' antes de responder:
analiza el problema desde múltiples ángulos y produce respuestas más precisas
en matemáticas, lógica, código complejo y planificación.

Desventaja: usa muchos más tokens y la respuesta llega más lentamente."),
    ("Abilita il rendering di diagrammi Mermaid nei blocchi mermaid)", "Habilitar el renderizado de diagramas Mermaid en bloques mermaid)"),
    ("Abilita intestazione", "Activar encabezado"),
    ("Abilita pannello anteprima laterale", "Habilitar panel de vista previa lateral"),
    ("Abilita piè di pagina", "Activar pie de página"),
    ("Abilitato", "Habilitado"),
    ("Accenti internazionali", "Acentos internacionales"),
    ("Adatta alla larghezza", "Ajustar al ancho"),
    ("Adatta alla pagina intera", "Ajustar a la página completa"),
    ("Aggiorna (F5)", "Actualizar (F5)"),
    ("Aggiorna albero", "Actualizar árbol"),
    ("Aggiorna lista", "Refresh list"),
    ("Aggiorna lista file", "Actualizar lista de archivos"),
    ("Aggiorna schema", "Actualizar esquema"),
    ("Aggiunge il testo selezionato (o il file intero se nulla è selezionato)
direttamente nel punto in cui si trova il cursore nel campo di input.

Utile per aggiungere contesto in mezzo a un messaggio già scritto.", "Añade el texto seleccionado (o el archivo completo si no hay nada seleccionado)
directamente en la posición del cursor en el campo de entrada.

Útil para añadir contexto en medio de un mensaje ya escrito."),
    ("Aggiungi alla toolbar", "Add to toolbar"),
    ("Aggiungi commenti magici…", "Añadir comentarios mágicos…"),
    ("Aggiungi cursore sopra", "Añadir cursor arriba"),
    ("Aggiungi cursore sotto", "Añadir cursor abajo"),
    ("Aggiungi file", "Add file"),
    ("Aggiungi file al progetto", "Add file to project"),
    ("Aggiungi file…", "Add file…"),
    ("Aggiungi gruppo", "Add group"),
    ("Aggiungi gruppo…", "Add group…"),
    ("Aggiungi margine verticale per ogni riga", "Añadir margen vertical por fila"),
    ("Aggiungi nuova riga a fine file", "Añadir nueva línea al final del archivo"),
    ("Aggiungi riga vuota a fine file", "Añadir nueva línea al final del archivo"),
    ("Aggiungi/Rimuovi bookmark", "Alternar marcador"),
    ("Aiuto", "Ayuda"),
    ("Aiuto contestuale", "Ayuda contextual"),
    ("All'avvio recupera anche il contenuto dei documenti che non erano stati salvati (hot exit).
Il testo digitato non viene mai perso, anche senza Ctrl+S.", "Al iniciar, también recupera el contenido de los documentos no guardados (hot exit).
Ningún trabajo se pierde, incluso sin pulsar Ctrl+S."),
    ("All'avvio riapre tutti i file che erano aperti nell'ultima sessione.
Solo i file già presenti su disco vengono ripristinati.", "Al iniciar, vuelve a abrir todos los archivos que estaban abiertos en la última sesión.
Solo se restauran los archivos que aún están en el disco."),
    ("Allinea Tabella", "Alinear Tabla"),
    ("Allinea a destra", "Alinear a la derecha"),
    ("Allinea a sinistra", "Alinear a la izquierda"),
    ("Allineamento colonne:", "Alineación de columnas:"),
    ("Allineamento:", "Alineación:"),
    ("Alterna delimitatori matematica", "Alternar delimitadores matemáticos"),
    ("Altezza:", "Alto:"),
    ("Altro ▾", "Más ▾"),
    ("Ambiente", "Entorno"),
    ("Ambiente:", "Entorno:"),
    ("Ambienti", "Entornos"),
    ("Ambienti lista", "Entornos de lista"),
    ("Ambienti tabella", "Entornos de tabla"),
    ("Ampiezza della zona di bordo che attiva lo split", "Ancho de la zona de borde que activa la división"),
    ("Analizza il codice alla ricerca di bug e propone
la versione corretta con spiegazione degli errori trovati.", "Analiza el código en busca de bugs y propone
la versión corregida con explicación de los errores encontrados."),
    ("Analizza log con AI", "Analizar registro con IA"),
    ("Analizza questo log di compilazione, spiega gli errori e suggerisci come correggerli.", "Analiza este registro de compilación, explica los errores y sugiere cómo corregirlos."),
    ("Annullata.", "Cancelado."),
    ("Anteprima", "Vista previa"),
    ("Anteprima (prime 5 righe):", "Vista previa (primeras 5 filas):"),
    ("Anteprima BibTeX", "Vista previa BibTeX"),
    ("Anteprima HTML", "Vista previa de HTML"),
    ("Anteprima Markdown", "Vista previa de Markdown"),
    ("Anteprima abilitata.", "Vista previa activada."),
    ("Anteprima di stampa", "Vista previa de impresión"),
    ("Anteprima disabilitata.", "Vista previa desactivada."),
    ("Anteprima log:", "Vista previa del registro:"),
    ("Anteprima tabella (prime 10 righe dati)", "Table preview (first 10 data rows)"),
    ("Anteprima testo grezzo (prime 15 righe)", "Raw text preview (first 15 rows)"),
    ("Applica", "Aplicar"),
    ("Applica a tutte le colonne", "Aplicar a todas las columnas"),
    ("Applica a tutte le righe", "Aplicar a todas las filas"),
    ("Applica font", "Aplicar fuente"),
    ("Apre il terminale di sistema nella cartella del file corrente.
Se nessun file è aperto, usa la cartella di NotePadPQ.", "Abre el terminal del sistema en la carpeta del archivo actual.
Si no hay archivo abierto, usa la carpeta de NotePadPQ."),
    ("Apre l'ultima risposta AI in un nuovo tab vuoto.
Contiene il testo completo della risposta, inclusi spiegazione e codice.", "Abre la última respuesta de IA en una nueva pestaña vacía.
Contiene el texto completo de la respuesta, incluida la explicación y el código."),
    ("Apre la pagina Wikipedia completa nel browser predefinito", "Abrir la página completa de Wikipedia en el navegador predeterminado"),
    ("Apre un menu con altre azioni contestuali:
Ottimizza, Test unitari, Review, Traduci commenti…", "Abre un menú con más acciones contextuales:
Optimizar, Pruebas unitarias, Revisión, Traducir comentarios…"),
    ("Apri", "Abrir"),
    ("Apri PDF", "Abrir PDF"),
    ("Apri PDF…", "Abrir PDF…"),
    ("Apri come testo", "Abrir como texto"),
    ("Apri directory contenente", "Abrir carpeta contenedora"),
    ("Apri documento rich text", "Abrir documento de texto enriquecido"),
    ("Apri documento…", "Abrir documento…"),
    ("Apri file", "Open file"),
    ("Apri file selezionato", "Abrir archivo seleccionado"),
    ("Apri foglio di calcolo", "Abrir hoja de cálculo"),
    ("Apri foglio...", "Abrir hoja..."),
    ("Apri il PDF generato nel pannello anteprima", "Abrir el PDF generado en el panel de vista previa"),
    ("Apri il PDF nel pannello web Qt integrato (modalità browser)", "Abrir PDF en el panel web Qt integrado (modo navegador)"),
    ("Apri le impostazioni per configurare le chiavi API.
Ogni provider (Anthropic, OpenAI, Gemini) richiede una chiave separata.
Per Ollama non serve nessuna chiave.", "Abrir ajustes para configurar las claves API.
Cada proveedor (Anthropic, OpenAI, Gemini) requiere una clave separada.
Ollama no requiere ninguna clave."),
    ("Apri nel browser", "Abrir en el navegador"),
    ("Apri progetto", "Open project"),
    ("Apri progetto…", "Open project…"),
    ("Apri terminale qui", "Abrir terminal aquí"),
    ("Apri un file .bib per usare questo comando.", "Abre un archivo .bib para usar este comando."),
    ("Apri un file per attivare il profilo di compilazione", "Abra un archivo para activar el perfil de compilación"),
    ("Apri un nuovo tab di query", "Open a new query tab"),
    ("Apri un terminale sotto l'output di compilazione", "Abrir una terminal debajo de la salida de compilación"),
    ("Apri...", "Abrir..."),
    ("Apri/chiudi il campo System Prompt.

Il system prompt è una istruzione permanente che il modello segue
per tutta la conversazione, prima di qualsiasi messaggio dell'utente.

Esempi utili:
  • «Rispondi sempre in italiano»
  • «Sei un esperto di Python. Sii conciso.»
  • «Non usare mai elenchi puntati nelle risposte»", "Abrir/cerrar el campo System Prompt.

El system prompt es una instrucción permanente que el modelo sigue
durante toda la conversación, antes de cualquier mensaje del usuario.

Ejemplos útiles:
  • «Responde siempre en español»
  • «Eres un experto en Python. Sé conciso.»
  • «Nunca uses listas con viñetas en las respuestas»"),
    ("Apri: {name}", "Open: {name}"),
    ("Arabo", "Arabic"),
    ("Arancione", "Naranja"),
    ("Aspetto", "Apariencia"),
    ("Assegna", "Asignar"),
    ("Attenua il testo fuori dal paragrafo corrente per aiutare la concentrazione", "Atenuar el texto fuera del párrafo actual"),
    ("Attenua il testo fuori dal paragrafo corrente. Attivabile dal menu Documento.", "Atenuar el texto fuera del párrafo actual. Activable desde el menú Documento."),
    ("Attiva automaticamente", "Habilitar automáticamente"),
    ("Attiva dopo:", "Activar después de:"),
    ("Attiva tail mode: scorrimento automatico a fine output", "Modo tail: desplazamiento automático al final de la salida"),
    ("Attiva/disattiva la sincronizzazione navigazione PDF ↔ TeX", "Activar/desactivar sincronización de navegación PDF ↔ TeX"),
    ("Aumenta indentazione", "Aumentar sangría"),
    ("Aumenta zoom (+25%)", "Aumentar zoom (+25%)"),
    ("Auto-chiusura parentesi/virgolette", "Autocierre de paréntesis/comillas"),
    ("Auto-indenta su incolla", "Auto-indentar al pegar"),
    ("Auto-salvataggio", "Autoguardado"),
    ("Autobackup automatico", "Copia de seguridad automática"),
    ("Autocompletamento", "Autocompletar"),
    ("Automatico (rileva il terminale installato)", "Automático (detecta el terminal instalado)"),
    ("Autore", "Autor"),
    ("Avanti", "Hacia adelante"),
    ("Avanzate", "Avanzado"),
    ("Avvia la ricerca nei file della cartella selezionata", "Iniciar la búsqueda en archivos de la carpeta seleccionada"),
    ("Avvia la ricerca nel documento aperto nell'editor corrente.
I risultati vengono aggiunti all'albero e sostituiscono quelli precedenti.
Funziona come il 'Trova tutto' ma integrato in questo pannello.", "Inicia la búsqueda en el documento abierto actualmente.
Los resultados reemplazan los anteriores.
Funciona como 'Buscar todo' pero integrado en este panel."),
    ("Avvia la ricerca su Wikipedia", "Buscar en Wikipedia"),
    ("Avvio: {command}", "Iniciando: {command}"),
    ("Avvisi", "Advertencias"),
    ("Avviso formattazione", "Advertencia de formato"),
    ("Avvolgi in Ambiente...", "Envolver en Entorno..."),
    ("Avvolgi in ambiente", "Envolver en entorno"),
    ("Avvolgi selezione", "Envolver selección"),
    ("Azione", "Acción"),
    ("Backup automatico non riuscito per {path}: {error}", "La copia de seguridad automatica fallo para {path}: {error}"),
    ("Barra degli strumenti", "Barra de herramientas"),
    ("Barra di ricerca rapida", "Barra de búsqueda rápida"),
    ("Barra di stato", "Barra de estado"),
    ("Barra verticale  |", "Barra vertical  |"),
    ("Barrato", "Tachado"),
    ("BibTeX Wizard", "Asistente BibTeX"),
    ("BibTeX Wizard...", "Asistente BibTeX..."),
    ("Bibliografia", "Bibliografía"),
    ("Blocco di codice", "Bloque de código"),
    ("Blu", "Azul"),
    ("Bookmark precedente", "Marcador anterior"),
    ("Bordo destro (ultima colonna):", "Borde derecho (última columna):"),
    ("Bordo inferiore (ultima riga)", "Borde inferior (última fila)"),
    ("Bordo sinistro:", "Borde izquierdo:"),
    ("Bordo superiore", "Borde superior"),
    ("Build", "Construir"),
    ("C  —  centro adattivo  [tabulary]", "C  —  centro adaptativo  [tabulary]"),
    ("CARATTERI BASE
.       Qualsiasi carattere (tranne \\n)
\\d      Cifra [0-9]
\\D      Non-cifra
\\w      Parola [a-zA-Z0-9_]
\\W      Non-parola
\\s      Spazio bianco
\\S      Non-spazio
\\b      Confine di parola
\\B      Non-confine

QUANTIFICATORI
*       0 o più (greedy)
+       1 o più (greedy)
?       0 o 1 (greedy)
*?      0 o più (lazy)
+?      1 o più (lazy)
{n}     Esattamente n volte
{n,m}   Da n a m volte

ANCORE
^       Inizio riga/stringa
$       Fine riga/stringa
\\A      Inizio stringa
\\Z      Fine stringa

GRUPPI
(...)       Gruppo di cattura
(?:...)     Gruppo non catturante
(?P<n>...)  Gruppo con nome n
(?=...)     Lookahead positivo
(?!...)     Lookahead negativo
(?<=...)    Lookbehind positivo
(?<!...)    Lookbehind negativo

CLASSI
[abc]   a, b o c
[^abc]  Non a, b o c
[a-z]   Da a a z
[\\d\\w]  Cifre e parole

SOSTITUZIONE
\\1, \\2  Gruppo catturato per numero
\\g<n>   Gruppo catturato per nome n", "BASIC CHARACTERS
.       Any character (except \\n)
\\d      Digit [0-9]
\\D      Non-digit
\\w      Word char [a-zA-Z0-9_]
\\W      Non-word char
\\s      Whitespace
\\S      Non-whitespace
\\b      Word boundary
\\B      Non-boundary

QUANTIFIERS
*       0 or more (greedy)
+       1 or more (greedy)
?       0 or 1 (greedy)
*?      0 or more (lazy)
+?      1 or more (lazy)
{n}     Exactly n times
{n,m}   Between n and m times

ANCHORS
^       Line/string start
$       Line/string end
\\A      String start
\\Z      String end

GROUPS
(...)       Capturing group
(?:...)     Non-capturing group
(?P<n>...)  Named group n
(?=...)     Positive lookahead
(?!...)     Negative lookahead
(?<=...)    Positive lookbehind
(?<!...)    Negative lookbehind

CHARACTER CLASSES
[abc]   a, b or c
[^abc]  Not a, b or c
[a-z]   From a to z
[\\d\\w]  Digits and word chars

REPLACEMENT
\\1, \\2  Captured group by number
\\g<n>   Captured group by name n"),
    ("CJK (comuni)", "CJK (common)"),
    ("Campo di input del messaggio.
Puoi scrivere liberamente oppure usare i pulsanti sopra
per inserire automaticamente il codice come contesto.

Ctrl+Invio — invia il messaggio", "Campo de entrada del mensaje.
Puede escribir libremente o usar los botones de arriba
para insertar código automáticamente como contexto.

Ctrl+Intro — enviar el mensaje"),
    ("Campo di ricerca. Inserisci il testo da cercare.
Puoi usare espressioni regolari se l'opzione è attiva.", "Campo de búsqueda. Introduce el texto a buscar.
Se admiten expresiones regulares si la opción está activada."),
    ("Cancella cronologia", "Borrar historial"),
    ("Cancella tutta la cronologia della conversazione e riparte da zero.
L'AI non ricorderà i messaggi precedenti dopo questa azione.", "Borra todo el historial de la conversación y empieza de cero.
La IA no recordará los mensajes anteriores después de esta acción."),
    ("Capitolo", "Capítulo"),
    ("Capitolo *", "Capítulo *"),
    ("Caption tabella", "Título de la tabla"),
    ("Caption:", "Título:"),
    ("Carattere:", "Fuente:"),
    ("Carica macro...", "Cargar macro..."),
    ("Carica su FTP", "Subir a FTP"),
    ("Caricamento…", "Cargando…"),
    ("Caricato solo il foglio attivo: «{sheet}».
Il supporto multi-foglio non è ancora disponibile.", "Only the active sheet was loaded: «{sheet}».
Multi-sheet support is not yet available."),
    ("Caricato solo il primo foglio: «{sheet}».
Il supporto multi-foglio non è ancora disponibile.", "Only the first sheet was loaded: «{sheet}».
Multi-sheet support is not yet available."),
    ("Cartella backup:", "Carpeta de copia de seguridad:"),
    ("Cartella in cui cercare i file", "Carpeta en la que buscar archivos"),
    ("Cartella radice corrente", "Carpeta raíz actual"),
    ("Cartella superiore", "Carpeta superior"),
    ("Centra", "Centrar"),
    ("Centra orizzontalmente", "Centrar horizontalmente"),
    ("Cerca", "Buscar"),
    ("Cerca (es. 'arrow', 'euro', U+20AC)…", "Search (e.g. 'arrow', 'euro', U+20AC)…"),
    ("Cerca DOI", "Buscar DOI"),
    ("Cerca PQ", "Buscar PQ"),
    ("Cerca anche nelle sottodirectory in modo ricorsivo", "Buscar de forma recursiva en los subdirectorios"),
    ("Cerca automaticamente mentre digiti (debounce 300 ms).
Disattiva per cercare solo con Invio / pulsante.", "Buscar automáticamente al escribir (retardo 300 ms).
Desactiva para buscar solo con Enter / botón."),
    ("Cerca azione...", "Search action..."),
    ("Cerca circolare", "Búsqueda circular"),
    ("Cerca comando…", "Search command…"),
    ("Cerca e Sostituisci nei documenti aperti", "Buscar  Reemplazar en documentos abiertos"),
    ("Cerca e Sostituisci nella directory...", "Buscar  Reemplazar en directorio..."),
    ("Cerca file aperto… (>comando  :riga  @simbolo)", "Search open file… (>command  :line  @symbol)"),
    ("Cerca il testo in tutti i documenti aperti", "Buscar el texto en todos los documentos abiertos"),
    ("Cerca in più file in una directory.
Specifica la directory base, un pattern glob opzionale e le opzioni.", "Buscar en varios archivos de un directorio."),
    ("Cerca in tutti i documenti aperti", "Buscar en todos los documentos abiertos"),
    ("Cerca in tutti i file che corrispondono al pattern glob nella directory specificata.", "Buscar en todos los archivos coincidentes."),
    ("Cerca nei file", "Buscar archivos"),
    ("Cerca nel documento (Ctrl+F)", "Buscar en el documento (Ctrl+F)"),
    ("Cerca precedente", "Buscar anterior"),
    ("Cerca ricorsivamente nelle sottodirectory.", "Buscar recursivamente en subdirectorios."),
    ("Cerca solo nel testo attualmente selezionato nell'editor.", "Buscar solo en el texto seleccionado del editor."),
    ("Cerca solo parole intere (es: \"il\" non trova \"filo\")", "Buscar solo palabras completas (ej: \"la\" no encontrará \"ella\")"),
    ("Cerca solo parole intere (word boundary).
Es: 'foo' non trova 'foobar' né 'barfoo', ma solo 'foo' come parola isolata.", "Buscar solo palabras completas (límite de palabra).
Ej: 'foo' no encuentra 'foobar' ni 'barfoo', solo 'foo' como palabra independiente."),
    ("Cerca su Wikipedia…", "Buscar en Wikipedia…"),
    ("Cerca successivo", "Buscar siguiente"),
    ("Cerca su…", "Buscar en…"),
    ("Cerca un argomento nel manuale…", "Buscar un tema en el manual…"),
    ("Cerca usando un'espressione regolare (regex Python)", "Buscar usando una expresión regular (regexp Python)"),
    ("Cerca verso il basso (↓)", "Buscar hacia abajo (↓)"),
    ("Cerca verso l'alto (↑)", "Buscar hacia arriba (↑)"),
    ("Cerca...", "Buscar..."),
    ("Cerca:", "Buscar:"),
    ("Cerca: \"{query}\" — {total} occorrenz{suffix}  in {file_count} fil{file_suffix}", "Search: \"{query}\" — {total} occurrence{suffix}  in {file_count} file{file_suffix}"),
    ("Cerca…", "Search…"),
    ("Chiave di citazione:", "Clave de cita:"),
    ("Chiave di riferimento:", "Clave de referencia:"),
    ("Chiave label:", "Clave de etiqueta:"),
    ("Chiavi duplicate: {keys}", "Claves duplicadas: {keys}"),
    ("Chiede all'AI di riscrivere il codice migliorando
leggibilità e struttura senza cambiare il comportamento.", "Pide a la IA que reescriba el código mejorando
la legibilidad y estructura sin cambiar el comportamiento."),
    ("Chiedi all'AI", "Preguntar a IA"),
    ("Chiedi sul file corrente", "Preguntar sobre el archivo actual"),
    ("Chiedi sulla selezione", "Preguntar sobre la selección"),
    ("Chiudere tutti i {count} file aperti?", "¿Cerrar los {count} archivos abiertos?"),
    ("Chiudi", "Cerrar"),
    ("Chiudi (Esc)", "Cerrar (Esc)"),
    ("Chiudi gli altri", "Cerrar los demás"),
    ("Chiudi il tab", "Cerrar pestaña"),
    ("Chiudi pannello", "Cerrar panel"),
    ("Chiudi split view", "Cerrar vista dividida"),
    ("Chiudi tutto", "Cerrar todo"),
    ("ChkTeX automatico al salvataggio", "ChkTeX automático al guardar"),
    ("ChkTeX non disponibile: installa chktex per il linting automatico.", "ChkTeX no está disponible: instala chktex para el linting automático."),
    ("ChkTeX: nessun avviso", "ChkTeX: sin avisos"),
    ("ChkTeX: {count} avvisi ({errors} errori)", "ChkTeX: {count} avisos ({errors} errores)"),
    ("Ci sono modifiche non salvate al profilo corrente. Chiudere senza salvare?", "Hay cambios sin guardar en el perfil actual. ¿Cerrar sin guardar?"),
    ("Cifra testo selezionato…", "Cifrar texto seleccionado…"),
    ("Cifra/Decifra", "Cifrar/Descifrar"),
    ("Cifratura", "Cifrado"),
    ("Cifratura AES-256-GCM, ChaCha20-Poly1305, AES-256/128-CBC, 3DES, DES, XOR e Caesar cipher sul testo selezionato.", "Cifrado AES-256-GCM, ChaCha20-Poly1305, AES-256/128-CBC, 3DES, DES, XOR y cifrado César sobre texto seleccionado."),
    ("Cirillico", "Cyrillic"),
    ("Cita / Bib", "Citar / Bib"),
    ("Citazione", "Cita"),
    ("Clona documento", "Clonar documento"),
    ("Codice generato", "Código generado"),
    ("Codice inline", "Código en línea"),
    ("Codice sorgente su GitHub", "Código fuente en GitHub"),
    ("Codifica", "Codificación"),
    ("Codifica impostata a {encoding}.", "Codificación establecida a {encoding}."),
    ("Codifica predefinita", "Codificación predeterminada"),
    ("Colonna (0 = disabilitata):", "Columna (0 = desactivada):"),
    ("Colonna:", "Columna:"),
    ("Colonne", "Columnas"),
    ("Colonne:", "Columnas:"),
    ("Column editor…", "Editor de columnas…"),
    ("Comando custom:", "Comando personalizado:"),
    ("Comando da eseguire (es. make test, npm run build, pytest)", "Comando a ejecutar (ej. make test, npm run build, pytest)"),
    ("Comando personalizzato. {DIR} viene sostituito con la cartella del file corrente.
Esempio: xterm -e 'cd {DIR}; exec zsh'", "Comando personalizado. {DIR} se reemplaza con la carpeta del archivo actual.
Ejemplo: xterm -e 'cd {DIR}; exec zsh'"),
    ("Commenta riga(e)", "Comentar línea(s)"),
    ("Commenta/Decommenta riga", "Alternar comentario"),
    ("Commenti di revisione (changes)", "Comentarios de revisión (changes)"),
    ("Compila", "Compilar"),
    ("Compila LaTeX nell'anteprima", "Compilar LaTeX en la vista previa"),
    ("Compila al salvataggio", "Compilar al guardar"),
    ("Compila durante la modifica", "Compilar mientras se edita"),
    ("Compila e mostra", "Construir y mostrar"),
    ("Compila quando cambiano file del progetto", "Compilar cuando cambien archivos del proyecto"),
    ("Compila/Esegui", "Compilar/Ejecutar"),
    ("Compilazione", "Construcción"),
    ("Compilazione LaTeX non riuscita:
{message}", "La compilación de LaTeX falló:
{message}"),
    ("Compilazione completata, ma il PDF non è stato trovato.", "La compilación terminó, pero no se encontró el PDF."),
    ("Completato con successo ({seconds}s).", "Completado con éxito ({seconds}s)."),
    ("Comprimi tutto", "Contraer todo"),
    ("Conferma chiusura di più file", "Confirmar al cerrar múltiples archivos"),
    ("Conferma eliminazione", "Confirm deletion"),
    ("Conferma sostituzione globale", "Confirmar reemplazar todo"),
    ("Conferma sostituzione in tutti i file", "Confirmar reemplazar en todos los archivos"),
    ("Configurazione profilo", "Configuración de perfil"),
    ("Confronta con file salvato", "Comparar con archivo guardado"),
    ("Confronta differenze", "Comparar cambios"),
    ("Confronta due testi con evidenziazione delle differenze e merge interattivo.", "Compara dos textos con resaltado de diferencias y combinación interactiva."),
    ("Confronta e unisci…", "Comparar y combinar…"),
    ("Confronta file...", "Comparar archivos..."),
    ("Connessione a {host}…", "Conectando a {host}…"),
    ("Connessioni salvate", "Conexiones guardadas"),
    ("Connessioni salvate…", "Conexiones guardadas…"),
    ("Connetti", "Conectar"),
    ("Conta le celle con valore numerico
Es: =COUNT(A1:A50)", "Count cells with numeric value
Ex: =COUNT(A1:A50)"),
    ("Conta righe", "Contar filas"),
    ("Conteggio", "Conteo"),
    ("Conteggio parole", "Contar palabras"),
    ("Contesto", "Contexto"),
    ("Controlla aggiornamenti all'avvio", "Buscar actualizaciones al inicio"),
    ("Controlla aggiornamenti...", "Buscar actualizaciones..."),
    ("Controlla chiavi duplicate", "Comprobar claves duplicadas"),
    ("Controllo Ortografico", "Corrector Ortográfico"),
    ("Controllo ortografico attivato", "Corrector ortográfico activado"),
    ("Controllo ortografico completato.", "Revisión ortográfica completada."),
    ("Controllo ortografico disattivato", "Corrector ortográfico desactivado"),
    ("Controllo ortografico: {count} errori rimanenti.", "Ortografía: {count} errores restantes."),
    ("Converte il foglio in tabella Markdown", "Convert sheet to Markdown table"),
    ("Converti automaticamente virgolette in tipografiche (“”), -- in — e ... in …", "Convertir automáticamente las comillas en tipográficas (“”), -- en — y ... en …"),
    ("Converti automaticamente virgolette in tipografiche, trattini doppi in em dash e tre punti in ellissi", "Convierte comillas, guiones dobles en raya y puntos en puntos suspensivos automáticamente"),
    ("Converti in tabella", "Convertir en tabla"),
    ("Converti spazi in tab", "Convertir espacios en tabulaciones"),
    ("Converti tab in spazi", "Convertir tabulaciones en espacios"),
    ("Converti testo", "Convertir texto"),
    ("Converti testo…", "Convertir texto…"),
    ("Convertitore numeri", "Conversor de números"),
    ("Convertitore numeri...", "Convertidor de números..."),
    ("Copia", "Copiar"),
    ("Copia a Destra ⮕", "Copy to Right ⮕"),
    ("Copia nome", "Copiar nombre"),
    ("Copia nome file", "Copiar nombre del archivo"),
    ("Copia nome tabella", "Copiar nombre de tabla"),
    ("Copia pattern", "Copiar patrón"),
    ("Copia percorso", "Copiar ruta"),
    ("Copia percorso file", "Copiar ruta del archivo"),
    ("Correggi bug", "Corregir bug"),
    ("Corsivo", "Cursiva"),
    ("Costo stimato per 1 milione di token in input e output.
Il costo effettivo dipende dalla lunghezza della conversazione.", "Costo estimado por 1 millón de tokens de entrada y salida.
El costo real depende de la longitud de la conversación."),
    ("Crea backup al salvataggio (.bak)", "Crear copia de seguridad al guardar (.bak)"),
    ("Crea backup prima del salvataggio", "Crear copia de seguridad antes de guardar"),
    ("Crea grafico", "Crear gráfico"),
    ("Crea periodicamente copie di backup con timestamp nella cartella specificata.
Le copie vengono nominate con data e ora per poter tornare a versioni precedenti.", "Crea periódicamente copias de seguridad con marca de tiempo en la carpeta especificada.
Las copias se nombran con fecha y hora para poder volver a versiones anteriores."),
    ("Crea prima un gruppo con il pulsante '+Gruppo'.", "First create a group with the '+Group' button."),
    ("Crea un grafico dalla selezione corrente", "Create a chart from the current selection"),
    ("Creato:", "Creado:"),
    ("Creazione fallita:
{error}", "Creación de carpeta fallida:
{error}"),
    ("Creazione file fallita:
{error}", "Creación de archivo fallida:
{error}"),
    ("Cronologia", "Historial"),
    ("Cronologia appunti", "Historial del portapapeles"),
    ("Cronologia appunti: mantiene gli ultimi 50 testi copiati con anteprima, ricerca e incolla rapido nell'editor.", "Historial del portapapeles: guarda los últimos 50 textos copiados con vista previa, búsqueda y pegado rápido."),
    ("Cronologia della conversazione con l'AI.", "Historial de la conversación con la IA."),
    ("Da quale tema:", "From which theme:"),
    ("Data", "Fecha"),
    ("Database", "Base de datos"),
    ("Database:", "Base de datos:"),
    ("Decifra testo selezionato…", "Descifrar texto seleccionado…"),
    ("Decifratura", "Descifrado"),
    ("Decifratura fallita:
{error}

Verifica password e algoritmo.", "Descifrado fallido:
{error}

Verifique la contraseña y el algoritmo."),
    ("Decimale", "Decimal"),
    ("Decimale:", "Decimal:"),
    ("Decommenta riga(e)", "Descomentar línea(s)"),
    ("Destra", "Derecha"),
    ("Destra:", "Derecha:"),
    ("Dettagli connessione", "Detalles de la conexión"),
    ("Deviazione standard", "Desviación estándar"),
    ("Diacritici", "Diacritics"),
    ("Diagnostica", "Diagnóstico"),
    ("Didascalia (opzionale)", "Leyenda (opcional)"),
    ("Didascalia breve (per il sommario figure)", "Título corto (para la lista de figuras)"),
    ("Differenze trovate: {n}", "Diferencias encontradas: {n}"),
    ("Dimensione", "Tamaño"),
    ("Dimensione font", "Tamaño de fuente"),
    ("Dimensione tab", "Tamaño de tabulación"),
    ("Dimensione tab:", "Tamaño tab:"),
    ("Dimensione testo", "Tamaño de texto"),
    ("Dimensione:", "Tamaño:"),
    ("Diminuisci indentazione", "Disminuir sangría"),
    ("Directory base da cui partire con la ricerca.
Usa il pulsante … per sfogliare.", "Directorio base para iniciar la búsqueda."),
    ("Directory di lavoro", "Directorio de trabajo"),
    ("Directory padre", "Directorio padre"),
    ("Directory remota:", "Directorio remoto:"),
    ("Directory:", "Directorio:"),
    ("Disabilita", "Deshabilitar"),
    ("Disabilitata", "Desactivada"),
    ("Disconnesso", "Desconectado"),
    ("Disconnetti", "Desconectar"),
    ("Disinstalla", "Desinstalar"),
    ("Distingui maiuscole/minuscole", "Distinguir mayúsculas/minúsculas"),
    ("Dividi l'editor trascinando i file sui bordi", "Dividir el editor arrastrando archivos a los bordes"),
    ("Dividi vista (sinistra/destra)", "Dividir vista (Izquierda/Derecha)"),
    ("Dividi vista (sopra/sotto)", "Dividir vista (Arriba/Abajo)"),
    ("Dizionari API per linguaggio", "Diccionarios API por lenguaje"),
    ("Documento / Riga", "Documento / Línea"),
    ("Dominio/Workgroup:", "Dominio/Grupo de trabajo:"),
    ("Doppio clic per incollare nell'editor", "Doble clic para pegar en el editor"),
    ("Doppio clic su una cella per modificarla: verrà generato e applicato un UPDATE.", "Haz doble clic en una celda para editarla: se generará y aplicará un UPDATE."),
    ("Download Jodit fallito:
{exc}

Controlla la connessione internet.", "Error al descargar Jodit:
{exc}

Comprueba tu conexión a internet."),
    ("Download editor Jodit in corso…", "Descargando el editor Jodit…"),
    ("Download fallito:
{error}", "Descarga fallida:
{error}"),
    ("Download {path}…", "Descargando {path}…"),
    ("Driver mancante", "Controlador faltante"),
    ("Ebraico", "Hebrew"),
    ("Editor Rich Text", "Editor de texto enriquecido"),
    ("Editor scorciatoie...", "Editor de atajos de teclado..."),
    ("Editor tema non disponibile in questa versione.", "Editor de temas no disponible en esta versión."),
    ("Editor tiling", "Editor en mosaico"),
    ("Elenco dei comandi...", "Lista de comandos..."),
    ("Elenco {path}…", "Listando {path}…"),
    ("Elimina", "Eliminar"),
    ("Elimina colonna", "Eliminar columna"),
    ("Elimina i file ausiliari del progetto corrente", "Elimina los archivos auxiliares del proyecto actual"),
    ("Elimina le righe selezionate", "Delete selected rows"),
    ("Elimina profilo", "Eliminar perfil"),
    ("Elimina riga", "Eliminar fila"),
    ("Elimina sessione", "Eliminar sesión"),
    ("Eliminare definitivamente \"{name}\"?", "¿Eliminar permanentemente \"{name}\"?"),
    ("Eliminare la connessione \"{name}\"?", "¿Eliminar la conexión \"{name}\"?"),
    ("Eliminare la sessione '{name}'?", "¿Eliminar sesión '{name}'?"),
    ("Eliminare {kind} '{name}'?
L'operazione non è reversibile.", "Delete {kind} '{name}'?
This operation cannot be undone."),
    ("Eliminare «{name}» dal server?", "¿Eliminar «{name}» del servidor?"),
    ("Eliminazione fallita:
{error}", "Eliminación fallida:
{error}"),
    ("Emoji comuni", "Common emoji"),
    ("Emoji viso/persone", "Face/people emoji"),
    ("Encoding e fine riga", "Codificación y fin de línea"),
    ("Encoding predefinito:", "Codificación predeterminada:"),
    ("Entità", "Entity"),
    ("Errore", "Error"),
    ("Errore caricamento foglio", "Sheet load error"),
    ("Errore caricamento plugin \"{name}\":
{error}", "Error al cargar el plugin \"{name}\":
{error}"),
    ("Errore cifratura", "Error de cifrado"),
    ("Errore connessione", "Error de conexión"),
    ("Errore decifratura", "Error de descifrado"),
    ("Errore di connessione:
{error}", "Error de conexión:
{error}"),
    ("Errore di lettura: {error}", "Error de lectura: {error}"),
    ("Errore download", "Error de descarga"),
    ("Errore export", "Error de exportación"),
    ("Errore lettura directory", "Error al leer directorio"),
    ("Errore nel salvare {path}: {error}", "Error al guardar {path}: {error}"),
    ("Errore precedente", "Error anterior"),
    ("Errore salvataggio", "Save error"),
    ("Errore sincronizzazione: {error}", "Error de sincronización: {error}"),
    ("Errore sostituzione: {error}", "Error de reemplazo: {error}"),
    ("Errore successivo", "Error siguiente"),
    ("Errore:", "Error:"),
    ("Errore: {error}", "Error: {error}"),
    ("Errori", "Errores"),
    ("Errori di compilazione", "Errores de compilación"),
    ("Errori rimanenti: {count}", "Errores restantes: {count}"),
    ("Errori unificati (LSP + Build)", "Errores unificados (LSP + Build)"),
    ("Es. «Mostra i 10 clienti con più ordini nell'ultimo mese»", "E.g. «Show the 10 customers with most orders in the last month»"),
    ("Esadecimale", "Hexadecimal"),
    ("Esadecimale:", "Hexadecimal:"),
    ("Esci", "Salir"),
    ("Esci senza distrazioni", "Salir sin distracciones"),
    ("Esecuzione…", "Ejecutando…"),
    ("Esegue automaticamente makeindex, makeglossaries e nomencl durante Build", "Ejecutar automáticamente makeindex, makeglossaries y nomencl durante la compilación"),
    ("Esegui", "Ejecutar"),
    ("Esegui (F5)", "Ejecutar (F5)"),
    ("Esegui automaticamente i tool ausiliari LaTeX", "Ejecutar automáticamente herramientas auxiliares LaTeX"),
    ("Esegui automaticamente il build al salvataggio del file", "Ejecutar automáticamente el comando de compilación al guardar un archivo"),
    ("Esegui il build LaTeX dopo una breve pausa nella digitazione", "Ejecutar la compilación LaTeX tras una breve pausa al escribir"),
    ("Esegui macro", "Reproducir macro"),
    ("Esegui macro N volte", "Ejecutar macro N veces"),
    ("Esegui macro N volte...", "Ejecutar macro N veces..."),
    ("Esegui prima una ricerca.", "Realice primero una búsqueda."),
    ("Esegui una ricerca nel documento aperto nell'editor corrente.
I risultati trovati vengono elencati nell'albero qui sotto.
Puoi scegliere la modalità: testo normale, espressione regolare (.*) o SQL LIKE (%LIKE%).
Premere Invio o il pulsante 'Cerca' per avviare la ricerca.", "Busca en el documento abierto actualmente en el editor.
Los resultados se listan en el árbol inferior.
Elija el modo: texto plano, expresión regular (.*) o SQL LIKE (%LIKE%).
Presione Intro o el botón 'Buscar' para iniciar."),
    ("Esporta PDF", "Exportar PDF"),
    ("Esporta anteprima come HTML...", "Exportar vista previa como HTML..."),
    ("Esporta come HTML", "Exportar como HTML"),
    ("Esporta come PDF", "Export as PDF"),
    ("Esporta come PDF Formattato", "Exportar como PDF formateado"),
    ("Esporta come…", "Exportar como…"),
    ("Esporta il foglio corrente come PDF", "Export current sheet as PDF"),
    ("Esporta risultati", "Exportar resultados"),
    ("Esporta tabella…", "Exportar tabla…"),
    ("Esporta tema JSON...", "Exportar tema JSON..."),
    ("Esportate {n} righe", "Exportadas {n} filas"),
    ("Esportazione PDF fallita.", "Error al exportar el PDF."),
    ("Esportazione come testo semplice, la formattazione andrà persa. Continuare?", "Exportar como texto plano, se perderá el formato. ¿Continuar?"),
    ("Esportazione completata: {path}", "Exportación completada: {path}"),
    ("Espressione regolare", "Expresión regular"),
    ("Espressione regolare (Python re):
  .       qualsiasi carattere
  \\d      cifra  |  \\w  parola  |  \\s  spazio
  *       0 o più  |  +  1 o più  |  ?  0 o 1
  ^       inizio riga  |  $  fine riga
  [abc]   classe caratteri  |  [^abc]  negazione
  (...)   gruppo  |  (?:...)  gruppo non catturante
  \\1      riferimento al gruppo 1
  a|b     alternativa (a oppure b)
  \\b      confine di parola

Nel campo Sostituisci: \\1 \\2 ... per i gruppi catturati", "Expresión regular (Python re):
  .       cualquier carácter
  \\d      dígito  |  \\w  palabra  |  \\s  espacio
  *       0 o más  |  +  1 o más  |  ?  0 o 1
  ^       inicio de línea  |  $  fin de línea
  [abc]   clase de caracteres  |  [^abc]  negación
  (...)   grupo  |  (?:...)  grupo no capturador
  \\1      referencia al grupo 1
  a|b     alternativa (a o b)
  \\b      límite de palabra

En el campo Reemplazar: \\1 \\2 ... para grupos capturados"),
    ("Espressione regolare non valida:
{error}", "Expresión regular no válida:
{error}"),
    ("Espressione regolare per catturare errori dall'output del compilatore. Usa gruppi di cattura: il primo gruppo () deve essere il percorso del file, il secondo il numero di riga. Es: File \"([^\"]+)\", line (\\d+)", "Expresión regular para capturar errores del compilador. Grupos de captura: primer grupo () = ruta del archivo, segundo = número de línea. Ej.: File \"([^\"]+)\", line (\\d+)"),
    ("Estendi a coprire due colonne (figure*)", "Extender a dos columnas (figure*)"),
    ("Estensioni file:", "Extensiones de archivo:"),
    ("Etichetta (\\label):", "Etiqueta (\\label):"),
    ("Evidenzia in {color} (Ctrl+{num})", "Resaltar en {color} (Ctrl+{num})"),
    ("Evidenzia tutte le occorrenze nel documento", "Resaltar todas las ocurrencias en el documento"),
    ("Evidenziazione automatica parola", "Resaltado automático de palabra"),
    ("F5 = esegui  |  Ctrl+Enter = esegui selezione", "F5 = ejecutar  |  Ctrl+Enter = ejecutar selección"),
    ("Fallito", "Fallido"),
    ("Famiglia:", "Familia:"),
    ("Ferma", "Detener"),
    ("Ferma registrazione", "Detener grabación"),
    ("File / Riga", "Archivo / Línea"),
    ("File B (Destra / Modificato)", "File B (Right / Modified)"),
    ("File BibTeX formattato.", "Archivo BibTeX formateado."),
    ("File BibTeX ordinato.", "Archivo BibTeX ordenado."),
    ("File Browser", "Explorador de archivos"),
    ("File immagine:", "Archivo de imagen:"),
    ("File non trovato: {path}", "Archivo no encontrado: {path}"),
    ("File recenti", "Archivos recientes"),
    ("File ricaricato dal disco.", "Archivo recargado desde disco."),
    ("Filtra chiavi…", "Filtrar claves…"),
    ("Filtra funzioni…", "Filtrar funciones…"),
    ("Filtra live i risultati già presenti nell'albero, senza eseguire una nuova ricerca.
È un filtro secondario: mostra solo le righe che corrispondono al testo inserito.
Support modalità grep (AND/NOT), regexp Python e SQL LIKE.", "Filtra en vivo los resultados ya mostrados en el árbol, sin ejecutar una nueva búsqueda.
Es un filtro secundario: muestra solo las líneas que coinciden con el texto introducido.
Soporta modos grep (AND/NOT), regexp Python y SQL LIKE."),
    ("Filtra usando espressione regolare (regex)", "Filtrar usando expresión regular (regex)"),
    ("Filtra:", "Filtrar:"),
    ("Filtra…", "Filter…"),
    ("Filtro file (es: *.py;*.txt). Separa più pattern con punto e virgola.", "Filtro de archivos (ej: *.py;*.txt). Separa varios patrones con punto y coma."),
    ("Filtro file:", "Filtro de archivos:"),
    ("Filtro rapido sui risultati già trovati (live, mentre digiti).

Modalità grep (default):
  Parole separate da spazio = AND (tutte devono essere presenti)
  -parola o !parola = NOT (esclude le righe con quella parola)
  Es: 'error -warning' → righe con 'error' ma senza 'warning'
  Es: 'foo bar' → righe che contengono sia 'foo' che 'bar'

Modalità .* (regexp Python):
  Usa espressioni regolari Python standard
  Es: '^def ' trova righe che iniziano con 'def '

Modalità %LIKE% (SQL LIKE):
  % = qualsiasi sequenza, _ = un carattere
  Es: '%Error%' trova tutto ciò che contiene 'Error'", "Filtro rápido sobre los resultados ya encontrados (en vivo, mientras escribe).

Modo grep (predeterminado):
  Palabras separadas por espacio = AND (todas deben estar presentes)
  -palabra o !palabra = NOT (excluye las líneas con esa palabra)
  Ej: 'error -warning' → líneas con 'error' pero sin 'warning'
  Ej: 'foo bar' → líneas que contienen tanto 'foo' como 'bar'

Modo .* (regexp Python):
  Usa expresiones regulares Python estándar
  Ej: '^def ' encuentra líneas que comienzan con 'def '

Modo %LIKE% (SQL LIKE):
  % = cualquier secuencia, _ = un carácter
  Ej: '%Error%' encuentra todo lo que contiene 'Error'"),
    ("Fine", "End"),
    ("Fine ambiente", "Finalizar entorno"),
    ("Fine riga", "Fin de línea"),
    ("Fine riga predefinita", "Fin de línea predeterminado"),
    ("Fine riga predefinita:", "Fin de línea predeterminado:"),
    ("Finestre", "Ventanas"),
    ("Fissa", "Fijar"),
    ("Fissa questo file per mantenerlo nella lista dei file recenti", "Fijar este archivo para mantenerlo en la lista de archivos recientes"),
    ("Focus paragrafo", "Enfoque de párrafo"),
    ("Focus paragrafo corrente (attenua il resto)", "Enfoque de párrafo (atenuar el resto)"),
    ("Foglio di calcolo", "Hoja de cálculo"),
    ("Font", "Fuente"),
    ("Formatta", "Formatear"),
    ("Formatta Testo", "Formato de Texto"),
    ("Formatta documento", "Formatear documento"),
    ("Formatta documento (LSP)", "Formatear documento (LSP)"),
    ("Formatta file .bib", "Formatear archivo .bib"),
    ("Formatta selezione", "Formatear selección"),
    ("Formula LaTeX:", "Fórmula LaTeX:"),
    ("Formula matematica", "Fórmula matemática"),
    ("Forza questo profilo come attivo per il file corrente,
indipendentemente dall'estensione.", "Forzar este perfil como activo para el archivo actual,
independientemente de su extensión."),
    ("Frasi per paragrafo:", "Frases por párrafo:"),
    ("Frecce", "Flechas"),
    ("Frequenza parole...", "Frecuencia de palabras..."),
    ("Function List", "Lista de funciones"),
    ("Genera", "Generar"),
    ("Genera DROP TABLE", "Generar DROP TABLE"),
    ("Genera INSERT", "Generar INSERT"),
    ("Genera PDF", "Generar PDF"),
    ("Genera chiave", "Generar clave"),
    ("Genera chiave da autore + anno (es. Einstein1905)", "Generar clave de autor + año (ej. Einstein1905)"),
    ("Genera codice formula", "Generar código de fórmula"),
    ("Genera codice tabella", "Generar código de tabla"),
    ("Genera testo segnaposto (Lorem Ipsum)…", "Insertar texto de marcador de posición (Lorem Ipsum)…"),
    ("Genera una docstring professionale (parametri, return,
esempi) per la funzione o classe selezionata.", "Genera un docstring profesional (parámetros, retorno,
ejemplos) para la función o clase seleccionada."),
    ("Generatore testo segnaposto", "Generador de texto de marcador"),
    ("Generazione…", "Generando…"),
    ("Gestione driver", "Gestión de controladores"),
    ("Gestione driver…", "Gestión de controladores…"),
    ("Gestione plugin...", "Gestor de plugins..."),
    ("Gestione progetti", "Gestor de proyectos"),
    ("Gestione sessioni", "Gestor de sesiones"),
    ("Gestione sessioni...", "Gestor de sesiones..."),
    ("Git Blame inline (autore per riga)", "Git Blame Inline (autor por línea)"),
    ("Giù", "Abajo"),
    ("Giù:", "Abajo:"),
    ("Grassetto", "Negrita"),
    ("Greco e Copto", "Greek and Coptic"),
    ("Hex MAIUSC:", "Hex UPPER:"),
    ("Hex minusc:", "Hex lower:"),
    ("I buffer sono identici.", "Los búferes son idénticos."),
    ("I risultati appariranno qui dopo l'esecuzione della query.", "Los resultados aparecerán aquí después de ejecutar la consulta."),
    ("IPA / Fonetica", "IPA / Phonetics"),
    ("Ignora", "Ignorar"),
    ("Ignora maiuscole (i)", "Ignorar mayúsculas (i)"),
    ("Ignora tutto", "Ignorar todo"),
    ("Il PDF sembra vuoto o non creato:
{path}", "PDF seems empty or not created:
{path}"),
    ("Il cambio lingua sarà applicato al riavvio dell'applicazione.", "El cambio de idioma se aplicará al reiniciar la aplicación."),
    ("Il cestino non è disponibile. L'elemento selezionato sarà eliminato definitivamente.", "La papelera no está disponible. El elemento seleccionado se eliminará de forma permanente."),
    ("Il documento non è stato modificato.", "El documento no fue modificado."),
    ("Il file \"{name}\" ha modifiche non salvate.
Salvare prima di chiudere?", "El archivo \"{name}\" tiene cambios sin guardar.
¿Guardar antes de cerrar?"),
    ("Il file \"{name}\" è stato eliminato dal disco. Cosa vuoi fare?", "El archivo \"{name}\" fue eliminado del disco. ¿Qué desea hacer?"),
    ("Il file \"{name}\" è stato modificato da un altro programma. Cosa vuoi fare?", "El archivo \"{name}\" fue modificado por otro programa. ¿Qué desea hacer?"),
    ("Il file \"{name}\" è stato modificato esternamente.
Ricaricare?", "El archivo \"{name}\" fue modificado externamente.
¿Recargar?"),
    ("Il file '{name}' esiste già.", "File '{name}' already exists."),
    ("Il file PDF sembra vuoto o non è stato creato:
{path}", "El archivo PDF parece vacío o no se ha creado:
{path}"),
    ("Il file contiene {count} fogli.
Scegli il foglio da aprire:", "El archivo contiene {count} hojas.
Elige la hoja a abrir:"),
    ("Il file corrente non è stato aperto tramite FTP Browser.", "El archivo actual no fue abierto mediante el Navegador FTP."),
    ("Il file non è ancora salvato localmente.", "El archivo aún no ha sido guardado localmente."),
    ("Il file è in modalità sola lettura.", "El archivo está en modo de solo lectura."),
    ("Il foglio '{name}' ha modifiche non salvate.
Salvare prima di chiudere?", "Sheet '{name}' has unsaved changes.
Save before closing?"),
    ("Il formatter ha segnalato un errore:

{err}", "El formateador reportó un error:

{err}"),
    ("Il profilo «{name}» è built-in e non può essere eliminato.", "Profile «{name}» is built-in and cannot be deleted."),
    ("Il progetto ha modifiche non salvate. Salvare?", "The project has unsaved changes. Save?"),
    ("Immagine", "Imagen"),
    ("Immagini (*.png *.jpg *.jpeg *.gif *.svg *.webp);;Tutti i file (*)", "Imágenes (*.png *.jpg *.jpeg *.gif *.svg *.webp);;Todos los archivos (*)"),
    ("Immagini (*.png *.jpg *.jpeg *.pdf *.eps *.svg *.gif);;Tutti i file (*)", "Imágenes (*.png *.jpg *.jpeg *.pdf *.eps *.svg *.gif);;Todos los archivos (*)"),
    ("Immagini PNG (*.png);;JPEG (*.jpg *.jpeg);;Tutti i file (*)", "Imágenes PNG (*.png);;JPEG (*.jpg *.jpeg);;Todos los archivos (*)"),
    ("Importa", "Importar"),
    ("Importa colori", "Importar colores"),
    ("Importa colori da...", "Importar colores de..."),
    ("Importa tema JSON...", "Importar tema JSON..."),
    ("Importa: {name}", "Import: {name}"),
    ("Impossibile aprire il file:
{error}", "No se puede abrir el archivo:
{error}"),
    ("Impossibile aprire il file:
{err}", "No se puede abrir el archivo:
{err}"),
    ("Impossibile aprire il progetto:
{error}", "Cannot open project:
{error}"),
    ("Impossibile aprire il terminale: {error}", "No se puede abrir la terminal: {error}"),
    ("Impossibile avviare i giochi:", "No se pudieron iniciar los juegos:"),
    ("Impossibile caricare la sessione '{name}'.", "No se pudo cargar la sesión '{name}'."),
    ("Impossibile controllare gli aggiornamenti al momento.
Verifica la tua connessione o riprova più tardi.

Dettaglio: {error}", "No se puede buscar actualizaciones en este momento.
Verifica tu conexión o inténtalo de nuevo más tarde.

Detalles: {error}"),
    ("Impossibile esportare il tema.", "No se pudo exportar el tema."),
    ("Impossibile importare il tema.", "No se pudo importar el tema."),
    ("Impossibile leggere il file:
{path}

Errore: {error}", "No se puede leer el archivo:
{path}

Error: {error}"),
    ("Impossibile montare la share:

{error}

Suggerimenti:
• Linux: sudo apt install cifs-utils
• Verifica host, share, credenziali e firewall (porta 445)", "No se puede montar el recurso compartido:

{error}

Sugerencias:
• Linux: sudo apt install cifs-utils
• Verifica host, recurso, credenciales y firewall (puerto 445)"),
    ("Impossibile ricaricare: {error}", "No se puede recargar: {error}"),
    ("Impossibile rilevare la codifica del file. Verrà usato UTF-8.", "No se puede detectar la codificación del archivo. Se usará UTF-8."),
    ("Impossibile salvare il file:
{path}

Errore: {error}", "No se puede guardar el archivo:
{path}

Error: {error}"),
    ("Impossibile salvare l'immagine in: {path}", "No se puede guardar la imagen en: {path}"),
    ("Impossibile salvare la sessione.", "No se pudo guardar la sesión."),
    ("Impossibile salvare:
{error}", "Cannot save:
{error}"),
    ("Impossibile spostare la sezione.", "No se puede mover la sección."),
    ("Imposta cartella di confronto", "Set comparison folder"),
    ("Imposta codifica", "Establecer codificación"),
    ("Imposta come attivo", "Establecer como activo"),
    ("Imposta come cartella radice", "Set as root folder"),
    ("Imposta fine riga", "Establecer fin de línea"),
    ("Imposta tipo di file", "Establecer tipo de archivo"),
    ("Impostazioni Ricerca Web", "Configuración de Búsqueda Web"),
    ("Impostazioni Ricerca Web…", "Configuración de Búsqueda Web…"),
    ("Impostazioni pagina", "Configurar página"),
    ("Includi file e directory nascosti (che iniziano con .).", "Incluir archivos y directorios ocultos."),
    ("Includi riga di intestazione", "Incluir fila de encabezado"),
    ("Incolla", "Pegar"),
    ("Incolla immagine in LaTeX…", "Pegar imagen como LaTeX…"),
    ("Incolla qui il testo su cui testare la regex...", "Paste here the text to test the regex against..."),
    ("Indentazione", "Sangría"),
    ("Indentazione automatica", "Sangría automática"),
    ("Indentazione intelligente", "Sangría inteligente"),
    ("Indietro", "Hacia atrás"),
    ("Info", "Información"),
    ("Informazioni di sistema", "Información del sistema"),
    ("Informazioni su NotePadPQ...", "Acerca de NotePadPQ..."),
    ("Informazioni su Qt...", "Acerca de Qt..."),
    ("Ingrandisci", "Acercar"),
    ("Inizio", "Start"),
    ("Inizio ambiente", "Iniciar entorno"),
    ("Input:", "Entrada:"),
    ("Inserire il nome della share SMB.", "Por favor, introduce el nombre del recurso compartido SMB."),
    ("Inserire l'host.", "Por favor, introduce el host."),
    ("Inserire una password.", "Por favor, ingrese una contraseña."),
    ("Inserisce l'intero file aperto come contesto nel campo di input,
poi sposta il cursore alla fine così puoi scrivere la domanda.

Usa questo pulsante quando vuoi chiedere qualcosa sul file corrente,
ad esempio: «Spiega questa funzione» o «Ci sono bug qui?»", "Inserta el archivo abierto completo como contexto en el campo de entrada,
luego mueve el cursor al final para que pueda escribir su pregunta.

Use este botón cuando quiera preguntar algo sobre el archivo actual,
por ejemplo: «Explica esta función» o «¿Hay bugs aquí?»"),
    ("Inserisce solo il testo selezionato nell'editor come contesto.
Se non c'è nulla di selezionato, usa tutto il file.

Seleziona una funzione o un blocco, poi clicca qui
e scrivi la domanda specifica su quel frammento.", "Inserta solo el texto seleccionado en el editor como contexto.
Si no hay nada seleccionado, usa todo el archivo.

Seleccione una función o bloque, luego haga clic aquí
y escriba la pregunta específica sobre ese fragmento."),
    ("Inserisci", "Insertar"),
    ("Inserisci \\bibliography{…}", "Insert \\bibliography{…}"),
    ("Inserisci colonna a destra", "Insertar columna a la derecha"),
    ("Inserisci colonna a sinistra", "Insertar columna a la izquierda"),
    ("Inserisci colore:", "Introducir color:"),
    ("Inserisci data/ora", "Insertar fecha/hora"),
    ("Inserisci file…", "Insert file…"),
    ("Inserisci funzione…
Mostra l'elenco delle funzioni disponibili", "Insert function…
Shows the list of available functions"),
    ("Inserisci il testo da cercare nel documento aperto nell'editor corrente.

In modalità TEXT la ricerca è intelligente (AND/NOT):
  jira prob        → righe con ENTRAMBE le parole (AND)
  jira -prob       → righe con 'jira' ma NON 'prob' (-parola o !parola = NOT)
  java error null  → righe con tutte e 3 le parole

Nota: usa .* per cercare letterali come '-v' o '!important'

Altre modalità (menu a discesa):
• .* — espressione regolare Python (es: \\bfoo\\b, [A-Z]+, foo.*bar)
• %LIKE% — sintassi SQL LIKE (% = qualsiasi sequenza, _ = un carattere; es: %foo%)

Opzioni:
• Aa — distingue maiuscole/minuscole
• \\b — solo parole intere

Premere Invio o il pulsante 'Cerca' per avviare.", "Introduzca el texto a buscar en el documento abierto actualmente.

En modo TEXT la búsqueda es inteligente (AND/NOT):
  jira prob        → líneas con AMBAS palabras (AND)
  jira -prob       → líneas con 'jira' pero NO 'prob' (-palabra o !palabra = NOT)
  java error null  → líneas con las 3 palabras

Nota: use .* para buscar literales como '-v' o '!important'

Otros modos (desplegable):
• .* — expresión regular Python (ej: \\bfoo\\b, [A-Z]+, foo.*bar)
• %LIKE% — sintaxis SQL LIKE (% = cualquier secuencia, _ = un carácter)

Opciones:
• Aa — distinguir mayúsculas/minúsculas
• \\b — solo palabras completas

Presione Intro o 'Buscar' para iniciar."),
    ("Inserisci il testo sostitutivo nel campo qui sopra.", "Introduzca el texto de reemplazo en el campo superior."),
    ("Inserisci immagine", "Insertar imagen"),
    ("Inserisci in un ambiente figure", "Insertar en un entorno figure"),
    ("Inserisci nel documento", "Insertar en documento"),
    ("Inserisci nell'editor", "Insertar en el editor"),
    ("Inserisci nome e URL. Usa {query} come segnaposto per la parola cercata.
Esempio: https://example.com/search?q={query}", "Introduce el nombre y la URL. Usa {query} como marcador de posición para la palabra buscada.
Ejemplo: https://example.com/search?q={query}"),
    ("Inserisci numeri incrementali", "Insertar números incrementales"),
    ("Inserisci prima un percorso di directory.", "Ingrese primero una ruta de directorio."),
    ("Inserisci riferimento all'etichetta precedente", "Insertar referencia a la etiqueta anterior"),
    ("Inserisci riferimento all'etichetta successiva", "Insertar referencia a la siguiente etiqueta"),
    ("Inserisci riga sopra", "Insertar fila arriba"),
    ("Inserisci riga sotto", "Insertar fila abajo"),
    ("Inserisci tabella…", "Insertar tabla…"),
    ("Inserisci un DOI (es. 10.1000/xyz) per caricare
automaticamente i dati bibliografici da Crossref.", "Ingresa un DOI (ej. 10.1000/xyz) para obtener
datos bibliográficos de Crossref."),
    ("Inserisci un nome per la connessione.", "Enter a name for the connection."),
    ("Inserisci un numero di riga", "Introduce un número de línea"),
    ("Inserisci wikilink Markdown", "Insertar wikilink de Markdown"),
    ("Inserisci/aggiorna indice Markdown", "Insertar/actualizar tabla de contenidos Markdown"),
    ("Inserisci/includi File", "Insertar/incluir archivo"),
    ("Installa", "Instalar"),
    ("Installa driver selezionato", "Instalar controlador seleccionado"),
    ("Installa htmldocx o python-docx per salvare in DOCX:
pip install htmldocx", "Instala htmldocx o python-docx para guardar en DOCX:
pip install htmldocx"),
    ("Intera pagina", "Página completa"),
    ("Intero documento", "Documento completo"),
    ("Interrompi", "Detener"),
    ("Interrotto", "Interrumpido"),
    ("Interrotto dall'utente.", "Detenido por el usuario."),
    ("Interruzione riga", "Insertar salto de línea"),
    ("Intervallo in minuti tra un backup automatico e il successivo.
Valori bassi aumentano la protezione ma producono più file.", "Intervalo en minutos entre copias de seguridad automáticas.
Valores bajos aumentan la protección pero generan más archivos."),
    ("Intervallo:", "Intervalo:"),
    ("Intestazione", "Encabezado"),
    ("Intestazione (header)", "Encabezado"),
    ("Intestazione 1", "Encabezado 1"),
    ("Intestazione 2", "Encabezado 2"),
    ("Intestazione 3", "Encabezado 3"),
    ("Invia all'AI", "Enviar a IA"),
    ("Invia il codice selezionato (o il file) con la richiesta
di spiegarlo in modo chiaro e dettagliato.", "Envía el código seleccionado (o el archivo) con la solicitud
de explicarlo de forma clara y detallada."),
    ("Invia il log di compilazione all'AI per analisi", "Enviar registro de compilación a la IA para análisis"),
    ("Invia il messaggio all'AI e attendi la risposta.
Scorciatoia: Ctrl+Invio dal campo di input.", "Enviar el mensaje a la IA y esperar la respuesta.
Atajo: Ctrl+Intro desde el campo de entrada."),
    ("Istruzione:", "Instrucción:"),
    ("Italiano", "Español"),
    ("Jodit non disponibile. Usa Plugin → Editor Rich Text → Scarica dipendenze.", "Jodit no disponible. Plugin → Editor de texto enriquecido → Descargar dependencias."),
    ("Jodit scaricato con successo.", "Jodit descargado correctamente."),
    ("Jodit è già disponibile.", "Jodit ya está disponible."),
    ("L  —  sinistra adattiva  [tabulary]", "L  —  izquierda adaptativa  [tabulary]"),
    ("L'UPDATE avrebbe modificato {n} righe (atteso 1); annullato.", "El UPDATE habría cambiado {n} filas (se esperaba 1); cancelado."),
    ("L'apertura di file .doc, .docx e .odt potrebbe non preservare tutta la formattazione originale.
Tabelle complesse, stili, immagini e altre strutture potrebbero essere alterate o perdute.
Lo stesso vale per il salvataggio.", "La apertura de archivos .doc, .docx y .odt puede no preservar todo el formato original.
Tablas complejas, estilos, imágenes y otras estructuras pueden verse alteradas o perderse.
Lo mismo ocurre al guardar."),
    ("LSP (Language Server Protocol, se installato)", "LSP (Protocolo de Servidor de Lenguaje, si está instalado)"),
    ("La cartella '{name}' esiste già.", "Folder '{name}' already exists."),
    ("La ricerca distingue maiuscole e minuscole (es: \"Ciao\" ≠ \"ciao\")", "La búsqueda distingue mayúsculas y minúsculas (ej: \"Hola\" ≠ \"hola\")"),
    ("La ricerca nei documenti aperti distingue maiuscole e minuscole", "Distinción de mayúsculas y minúsculas en todos los documentos abiertos"),
    ("La ricerca nei file distingue maiuscole e minuscole", "Distinción de mayúsculas y minúsculas en la búsqueda de archivos"),
    ("La selezione non è stata modificata.", "La selección no fue modificada."),
    ("La share  \\\\{host}\\{share}  non risulta montata.

Vuoi montarla ora con le credenziali del profilo?
  Utente: {domain}\\{user}
  Host:   {host}", "El recurso compartido  \\\\{host}\\{share}  no está montado.

¿Deseas montarlo ahora con las credenciales del perfil?
  Usuario: {domain}\\{user}
  Host: {host}"),
    ("La share è già accessibile in:
{path}

Puoi aprire i file direttamente da quel percorso.", "El recurso compartido ya es accesible en:
{path}

Puedes abrir archivos directamente desde esa ubicación."),
    ("LaTeX — elementi visibili", "LaTeX — elementos visibles"),
    ("Label:", "Etiqueta:"),
    ("Larghezza indentazione", "Ancho de sangría"),
    ("Larghezza pagina", "Ancho de página"),
    ("Larghezza tab:", "Ancho de tabulación:"),
    ("Larghezza:", "Ancho:"),
    ("Latino base", "Basic Latin"),
    ("Latino esteso-A", "Latin Extended-A"),
    ("Latino esteso-B", "Latin Extended-B"),
    ("Lente di ingrandimento: clicca per attivare, passa il mouse sul PDF per zoommare sui dettagli. Clicca di nuovo o premi un tasto per disattivare.", "Lupa: clic para activar, pasar sobre el PDF para ampliar."),
    ("Licenza EUPL 1.2", "Licencia EUPL 1.2"),
    ("Limita la ricerca al testo selezionato", "Restringir la búsqueda al texto seleccionado"),
    ("Linea orizzontale", "Regla horizontal"),
    ("Linea separatrice sopra il piè di pagina", "Línea separadora sobre el pie de página"),
    ("Linea separatrice sotto l'intestazione", "Línea separadora bajo el encabezado"),
    ("Lingua", "Idioma"),
    ("Lingua cambiata. Riavviare per applicare tutte le modifiche.", "Idioma cambiado. Reinicie para aplicar todos los cambios."),
    ("Lingua del dizionario", "Idioma del diccionario"),
    ("Lingua dizionario", "Idioma del diccionario"),
    ("Lingua impostata a {lang}.", "Idioma establecido a {lang}."),
    ("Lingua interfaccia", "Idioma de la interfaz"),
    ("Lingua:", "Idioma:"),
    ("Linguaggio non riconosciuto o nessun formatter disponibile per questo file.", "Idioma no reconocido o ningún formateador disponible para este archivo."),
    ("Link", "Enlace"),
    ("Lista attività", "Lista de tareas"),
    ("Lista degli include", "Include List"),
    ("Lista delle funzioni", "Lista de funciones"),
    ("Lista numerata", "Lista numerada"),
    ("Lista puntata", "Lista con viñetas"),
    ("Log", "Registro"),
    ("Log troncato per la visualizzazione — verrà inviato intero all'AI", "Registro truncado para visualización — el registro completo se enviará a la IA"),
    ("MAIUSCOLO", "MAYÚSCULAS"),
    ("Macro salvata in \"{name}\".", "Macro guardada como \"{name}\"."),
    ("Maiuscole/minuscole", "Coincidir mayúsculas/minúsculas"),
    ("Mantieni aperto", "Mantener abierto"),
    ("Mantieni i file .synctex.gz durante la pulizia", "Conservar archivos .synctex.gz al limpiar"),
    ("Mantieni il file .synctex.gz", "Conservar el archivo .synctex.gz"),
    ("Mantieni proporzioni (altezza automatica)", "Mantener proporciones (altura automática)"),
    ("Mantieni righe uniche", "Mantener líneas únicas"),
    ("Manuale", "Manual"),
    ("Manuale non trovato.", "Manual no encontrado."),
    ("Mappa del documento", "Mapa del documento"),
    ("Margine code folding", "Margen de plegado"),
    ("Margine piega", "Margen de plegado"),
    ("Massimo", "Máximo"),
    ("Match e gruppi", "Coincidencias y grupos"),
    ("Matematica inline  $…$", "Matemáticas en línea  $…$"),
    ("Media aritmetica dei valori
Es: =AVERAGE(B1:B5)", "Arithmetic mean of values
Ex: =AVERAGE(B1:B5)"),
    ("Media: {val}", "Mean: {val}"),
    ("Messaggio", "Mensaje"),
    ("Minimap", "Minimapa"),
    ("Minimap — clic per navigare", "Minimapa — clic para navegar"),
    ("Minimap: anteprima hover", "Minimap: vista previa al pasar"),
    ("Minimappa", "Minimapa"),
    ("Minimo", "Mínimo"),
    ("Modalità", "Modo"),
    ("Modalità Draft: compilazione LaTeX più veloce con output PDF. Disabilita protrusione/espansione microtype, spaziatura sloppy, immagini placeholder.", "Modo borrador: comprobación rápida de sintaxis sin salida PDF."),
    ("Modalità dattilografo (riga centrata)", "Modo máquina de escribir (línea centrada)"),
    ("Modalità del filtro sui risultati:
• grep — AND/NOT con parole separate da spazio (-parola = NOT)
• .* — espressione regolare Python
• %LIKE% — sintassi SQL LIKE (% = qualsiasi sequenza, _ = un carattere)", "Modo de filtro para resultados:
• grep — AND/NOT con palabras separadas por espacio (-palabra = NOT)
• .* — expresión regular Python
• %LIKE% — sintaxis SQL LIKE (% = cualquier secuencia, _ = un carácter)"),
    ("Modalità di ricerca nel documento:
• text — ricerca intelligente multi-parola:
   spazio = AND (tutte le parole devono essere presenti)
   -parola o !parola = NOT (la parola NON deve essere presente)
   Es: 'jira prob' → righe con jira E prob
   Es: 'jira -prob' → righe con jira ma NON prob
   (usa .* per cercare letterali come '-v' o '!important')
• .* — espressione regolare Python
   Es: \\bdef\\s+\\w+ trova tutte le definizioni di funzione
• %LIKE% — sintassi SQL LIKE
   % = qualsiasi sequenza di caratteri
   _ = esattamente un carattere
   Es: %Error% trova tutto ciò che contiene 'Error'", "Modo de búsqueda en el documento:
• text — búsqueda inteligente multi-palabra:
   espacio = AND (todas las palabras deben estar presentes)
   -palabra o !palabra = NOT (la palabra NO debe estar presente)
   Ej: 'jira prob' → líneas con jira Y prob
   Ej: 'jira -prob' → líneas con jira pero NO prob
   (use .* para literales como '-v' o '!important')
• .* — expresión regular Python
   Ej: \\bdef\\s+\\w+ encuentra todas las definiciones de función
• %LIKE% — sintaxis SQL LIKE
   % = cualquier secuencia de caracteres
   _ = exactamente un carácter
   Ej: %Error% encuentra todo lo que contiene 'Error'"),
    ("Modalità inline edit: dopo l'invio, la risposta AI
sostituisce automaticamente la selezione corrente nell'editor
(o l'intero file se non c'è nulla di selezionato).

Se la risposta contiene un unico blocco codice, viene estratto automaticamente.", "Modo edición inline: tras el envío, la respuesta de IA
reemplaza automáticamente la selección actual en el editor
(o el archivo completo si no hay nada seleccionado).

Si la respuesta contiene exactamente un bloque de código, se extrae automáticamente."),
    ("Modalità scrittura (senza distrazioni)", "Modo enfoque (sin distracciones)"),
    ("Modalità testo semplice", "Modo texto simple"),
    ("Modello da usare per la risposta.
I modelli più grandi (Opus, GPT-4o) sono più capaci ma più lenti e costosi.
I modelli flash/mini sono più veloci ed economici per compiti semplici.", "Modelo a usar para la respuesta.
Los modelos más grandes (Opus, GPT-4o) son más capaces pero más lentos y costosos.
Los modelos flash/mini son más rápidos y económicos para tareas simples."),
    ("Modello:", "Modelo:"),
    ("Modifica", "Editar"),
    ("Modifica non applicata:
{error}", "Cambio no aplicado:
{error}"),
    ("Modifica profilo", "Editar perfil"),
    ("Modifica tabelle", "Editar tablas"),
    ("Modifica tema...", "Editar tema..."),
    ("Modificato:", "Modificado:"),
    ("Modifiche Git a margine (gutter)", "Cambios Git en margen (gutter)"),
    ("Modifiche non salvate", "Cambios sin guardar"),
    ("Mostra backlink Markdown", "Mostrar vínculos inversos de Markdown"),
    ("Mostra diagnostici", "Mostrar diagnósticos"),
    ("Mostra fine riga", "Mostrar fin de línea"),
    ("Mostra le diagnostiche LSP insieme agli errori di build", "Mostrar los diagnósticos LSP junto con los errores de compilación"),
    ("Mostra modifiche Git a margine", "Mostrar cambios de Git en el margen"),
    ("Mostra password", "Mostrar contraseña"),
    ("Mostra riferimenti", "Buscar referencias"),
    ("Mostra spazi e tab", "Mostrar espacios en blanco"),
    ("Mostra spazi/tab", "Mostrar espacios en blanco"),
    ("Mostra struttura", "Mostrar estructura"),
    ("Mostra/Nascondi anteprima", "Mostrar/Ocultar vista previa"),
    ("Mostra/nascondi chiave", "Mostrar/ocultar clave"),
    ("Mostra/nascondi hyperlink nel PDF (🔗 attivo = link evidenziati in blu)", "Mostrar/ocultar hipervínculos en el PDF (🔗 activo = enlaces resaltados en azul)"),
    ("Mostra/nascondi hyperlink nel documento", "Mostrar/ocultar hipervínculos en el documento"),
    ("Mostra/nascondi pannello miniature e segnalibri", "Mostrar/ocultar panel de miniaturas y marcadores"),
    ("Motori integrati", "Motores integrados"),
    ("Motori personalizzati", "Motores personalizados"),
    ("Mount {host}/{share}…", "Montando {host}/{share}…"),
    ("Multi-cursore", "Multi-cursor"),
    ("Multiriga (m)", "Multilínea (m)"),
    ("Nascosti", "Ocultos"),
    ("Navigatore FTP/SFTP/SMB", "Navegador FTP/SFTP/SMB"),
    ("Nella selezione", "En selección"),
    ("Nessun dato", "Sin datos"),
    ("Nessun dato numerico nella selezione", "No numeric data in selection"),
    ("Nessun delimitatore matematico sotto il cursore.", "No hay delimitadores matemáticos bajo el cursor."),
    ("Nessun editor", "Sin editor"),
    ("Nessun editor aperto", "No editor open"),
    ("Nessun errore di compilazione.", "Sin errores de compilación."),
    ("Nessun file ausiliario da eliminare.", "No hay archivos auxiliares que eliminar."),
    ("Nessun file corrisponde in {path} con glob '{glob}'.", "Ningún archivo coincide en {path} con glob '{glob}'."),
    ("Nessun foglio trovato", "No sheet found"),
    ("Nessun include trovato", "No includes found"),
    ("Nessun numero trovato", "No se encontraron números"),
    ("Nessun problema rilevato", "No se detectaron problemas"),
    ("Nessun riferimento trovato.", "No se encontraron referencias."),
    ("Nessun risultato", "Sin resultados"),
    ("Nessun risultato da esportare. Esegui prima una query che restituisca delle righe.", "No hay resultados para exportar. Ejecuta primero una consulta que devuelva filas."),
    ("Nessun risultato per \"{query}\" in {path}.", "Sin resultados para \"{query}\" en {path}."),
    ("Nessun risultato per \"{query}\" nel documento corrente.", "Sin resultados para \"{query}\" en el documento actual."),
    ("Nessun risultato per il file corrente. Esegui prima una ricerca.", "Sin resultados para el archivo actual."),
    ("Nessun risultato per «{query}»", "Sin resultados para «{query}»"),
    ("Nessun risultato trovato per \"{query}\".", "No se encontraron resultados para \"{query}\"."),
    ("Nessun risultato trovato.", "No se encontraron resultados."),
    ("Nessun risultato.", "Sin resultado."),
    ("Nessun terminale supportato trovato.", "No se encontró terminal compatible."),
    ("Nessun terminale supportato trovato.
Configurane uno in Preferenze → Build.", "No se encontró ningún terminal compatible.
Configure uno en Preferencias → Build."),
    ("Nessuna anteprima disponibile per questo tipo di file.", "No hay vista previa disponible para este tipo de archivo."),
    ("Nessuna cartella", "No folder set"),
    ("Nessuna cartella FTP aperta nel browser.", "No hay carpeta FTP abierta en el navegador."),
    ("Nessuna chiave duplicata.", "No hay claves duplicadas."),
    ("Nessuna connessione FTP attiva.", "No hay conexión FTP activa."),
    ("Nessuna corrispondenza — avvia prima la ricerca", "Sin coincidencias — ejecuta primero la búsqueda"),
    ("Nessuna estensione file, impossibile rilevare il linguaggio.", "Sin extensión de archivo, no se puede detectar el lenguaje."),
    ("Nessuna funzione trovata", "No se encontraron funciones"),
    ("Nessuna macro registrata.", "No hay ninguna macro grabada."),
    ("Nessuna modifica necessaria.", "No hay cambios necesarios."),
    ("Nessuna parentesi corrispondente trovata.", "No se encontró paréntesis correspondiente."),
    ("Nessuno", "Ninguno"),
    ("Nome", "Nombre"),
    ("Nome HTML/CSS:", "HTML/CSS name:"),
    ("Nome ambiente:", "Nombre del entorno:"),
    ("Nome connessione:", "Nombre de la conexión:"),
    ("Nome del file:", "File name:"),
    ("Nome del gruppo:", "Group name:"),
    ("Nome del progetto:", "Project name:"),
    ("Nome della cartella:", "Folder name:"),
    ("Nome file", "Nombre del archivo"),
    ("Nome file .bib (senza estensione):", "Nombre de archivo .bib (sin extensión):"),
    ("Nome file | Data | Pagina", "Nombre del archivo | Fecha | Página"),
    ("Nome file:", "Nombre del archivo:"),
    ("Nome macro:", "Nombre de la macro:"),
    ("Nome profilo", "Nombre del perfil"),
    ("Nome sessione:", "Nombre de sesión:"),
    ("Nome:", "Nombre:"),
    ("Non connesso", "No conectado"),
    ("Non connesso.", "No conectado."),
    ("Non inclusi dalla cartella", "Not included from folder"),
    ("Non mostrare più questo avviso", "No volver a mostrar este aviso"),
    ("Non salvare", "Descartar"),
    ("Nota a piè di pagina  \\footnote{}", "Nota al pie  \\footnote{}"),
    ("NotePadPQ {version}
Editor di testo avanzato per Linux, FreeBSD e Windows.

Basato su PyQt6 + QScintilla.", "NotePadPQ {version}
Editor de texto avanzado para Linux, FreeBSD y Windows.

Basado en PyQt6 + QScintilla."),
    ("NotePadPQ è aggiornato.", "NotePadPQ está actualizado."),
    ("Numeri di riga", "Números de línea"),
    ("Numero di caratteri della stringa
Es: =LEN(A1)", "Number of characters in string
Ex: =LEN(A1)"),
    ("Numero di colonne", "Número de columnas"),
    ("Numero di righe", "Número de filas"),
    ("Numero di righe entro cui il cursore non provoca uno scorrimento automatico in modalità dattilografo.", "Número de líneas alrededor del centro en las que el cursor no activa el desplazamiento automático en modo mecanógrafo."),
    ("Numero di ripetizioni:", "Número de repeticiones:"),
    ("Numero massimo:", "Cantidad máxima:"),
    ("Numero pagina", "Número de página"),
    ("Nuova cartella…", "Nueva carpeta…"),
    ("Nuova connessione", "Nueva conexión"),
    ("Nuova connessione…", "Nueva conexión…"),
    ("Nuova finestra", "Nueva ventana"),
    ("Nuova scorciatoia:", "New shortcut:"),
    ("Nuova voce", "Nueva entrada"),
    ("Nuovo", "Nuevo"),
    ("Nuovo da modello", "Nuevo desde plantilla"),
    ("Nuovo documento", "Nuevo documento"),
    ("Nuovo file…", "Nuevo archivo…"),
    ("Nuovo profilo", "Nuevo perfil"),
    ("Nuovo progetto", "New project"),
    ("Nuovo tema", "Nuevo tema"),
    ("OK", "Aceptar"),
    ("OVR", "SOB"),
    ("Obiettivo di scrittura...", "Objetivo de escritura..."),
    ("Obiettivo in parole (0 = disabilitato):", "Objetivo en palabras (0 = desactivado):"),
    ("Operatori matematici", "Operadores matemáticos"),
    ("Operazioni sulle righe", "Operaciones de línea"),
    ("Opzioni", "Opciones"),
    ("Opzioni aggiuntive", "Additional options"),
    ("Opzioni di stampa", "Opciones de impresión"),
    ("Opzioni immagine", "Opciones de imagen"),
    ("Opzioni numeri", "Number options"),
    ("Opzioni testo", "Text options"),
    ("Ora", "Hora"),
    ("Ordina A-Z / per riga", "Ordenar A-Z / por línea"),
    ("Ordina casualmente", "Ordenar aleatoriamente"),
    ("Ordina per anno (discendente)", "Ordenar por año (descendente)"),
    ("Ordina per chiave", "Ordenar por clave"),
    ("Ordina per lunghezza (↑)", "Ordenar por longitud (↑)"),
    ("Ordina per lunghezza (↓)", "Ordenar por longitud (↓)"),
    ("Ordina righe crescente", "Ordenar líneas ascendente"),
    ("Ordina righe decrescente", "Ordenar líneas descendente"),
    ("Ordina righe...", "Ordenar líneas..."),
    ("Ottale", "Octal"),
    ("Ottale:", "Octal:"),
    ("Ottimizza", "Optimizar"),
    ("Output", "Salida"),
    ("Output compilazione", "Salida de construcción"),
    ("Output:", "Salida:"),
    ("Override:", "Anular:"),
    ("PDF esportato con successo:
{path}", "PDF exportado correctamente:
{path}"),
    ("PDF esportato:
{path}", "PDF exported:
{path}"),
    ("Pacchetti AMS", "Paquetes AMS"),
    ("Pagina corrente", "Página actual"),
    ("Pagina non trovata su Wikipedia", "Página no encontrada en Wikipedia"),
    ("Pagina precedente", "Página anterior"),
    ("Pagina precedente  [PgUp]", "Página anterior  [RePág]"),
    ("Pagina successiva", "Página siguiente"),
    ("Pagina successiva  [PgDn]", "Página siguiente  [AvPág]"),
    ("Pagina {page} di {pages}", "Página {page} de {pages}"),
    ("Pandoc non trovato. Installa pandoc o mammoth per aprire questo formato.", "Pandoc no encontrado. Instala pandoc o mammoth para este formato."),
    ("Pandoc non trovato. Installalo per abilitare la conversione documenti.", "Pandoc no encontrado. Instálalo para habilitar la conversión de documentos."),
    ("Pannello anteprima", "Panel de vista previa"),
    ("Pannello caratteri", "Panel de caracteres"),
    ("Pannello compilazione e terminale", "Panel compilación y terminal"),
    ("Pannello di Compilazione", "Mostrar siempre el panel de compilación"),
    ("Pannello di navigazione e trasferimento file FTP/SFTP; terminale SSH interattivo; helper mount SMB.", "Panel de navegación y transferencia de archivos FTP/SFTP; terminal SSH interactivo; asistente de montaje SMB."),
    ("Pannello dock con terminale integrato (xterm.js + shell).", "Panel acoplable con terminal integrado (xterm.js + shell)."),
    ("Pannello {n}", "Panel {n}"),
    ("Paragrafi:", "Párrafos:"),
    ("Parola intera", "Palabra completa"),
    ("Parola non trovata nel dizionario", "Palabra no encontrada en el diccionario"),
    ("Parole da tutti i tab aperti", "Palabras de todas las pestañas abiertas"),
    ("Part", "Parte"),
    ("Part *", "Parte *"),
    ("Passa tra le schede aperte", "Cambiar entre pestañas abiertas"),
    ("Password:", "Contraseña:"),
    ("Pattern glob per filtrare i file (es. *.py, **/*.txt).
Vuoto = tutti i file.", "Patrón glob para filtrar archivos (ej. *.py, **/*.txt)."),
    ("Pattern visibili", "Patrones visibles"),
    ("Percorso a sinistra | Ora a destra", "Ruta a la izquierda | Hora a la derecha"),
    ("Percorso completo", "Ruta completa"),
    ("Percorso directory…", "Ruta del directorio…"),
    ("Percorso immagine…", "Ruta de la imagen…"),
    ("Percorso non trovato:
{path}", "Ruta no encontrada:
{path}"),
    ("Personalizza barra degli strumenti…", "Personalizar barra de herramientas…"),
    ("Personalizzato…", "Personalizado…"),
    ("Piega tutto", "Plegar todo"),
    ("Piega/Espandi", "Plegar/Desplegar"),
    ("Piè di pagina (footer)", "Pie de página"),
    ("Plugin", "Plugins"),
    ("Plugin \"{name}\" caricato.", "Plugin \"{name}\" cargado."),
    ("Plugin \"{name}\" disabilitato.", "Plugin \"{name}\" deshabilitado."),
    ("Porta:", "Puerto:"),
    ("Posiziona il cursore all'interno di una tabella", "Coloca el cursor dentro de una tabla"),
    ("Posizione", "Position"),
    ("Posizione didascalia:", "Posición del título:"),
    ("Posizione:", "Posición:"),
    ("Potrà essere ripristinato dal cestino.", "Se puede restaurar desde la papelera."),
    ("Precedente (Shift+F3)", "Anterior (Mayús+F3)"),
    ("Predefinite", "Predeterminados"),
    ("Preferenze", "Preferencias"),
    ("Preferenze plugin...", "Preferencias de plugins..."),
    ("Preferenze...", "Preferencias..."),
    ("Premi Salva per applicarle.", "Press Save to apply."),
    ("Premi la combinazione di tasti...", "Press the key combination..."),
    ("Preset disponibili", "Presets disponibles"),
    ("Preset:", "Preajuste:"),
    ("Prima Lettera Maiuscola", "Tipo Título"),
    ("Prima di ogni salvataggio crea una copia del file con estensione .bak nella stessa cartella.
Permette di recuperare la versione precedente in caso di errore.", "Crea una copia .bak del archivo en la misma carpeta antes de cada guardado.
Permite recuperar la versión anterior si algo sale mal."),
    ("Prima riga come intestazione", "Primera fila como encabezado"),
    ("Prime N righe:", "Primeras N filas:"),
    ("Primi n caratteri da sinistra
Es: =LEFT(A1,3)", "First n characters from left
Ex: =LEFT(A1,3)"),
    ("Primo elemento", "Primer elemento"),
    ("Primo paragrafo classico", "Primer párrafo clásico"),
    ("Profili di compilazione...", "Perfiles de construcción..."),
    ("Profili disponibili:", "Perfiles disponibles:"),
    ("Profilo automatico (da estensione file) o selezione manuale", "Perfil automático (según la extensión del archivo) o selección manual"),
    ("Profilo built-in (non eliminabile)", "Perfil incorporado (no se puede eliminar)"),
    ("Profilo connessione", "Perfil de conexión"),
    ("Profilo selezionato automaticamente dal tipo di file.
Puoi sovrascriverlo con il combo a destra.", "Perfil seleccionado automáticamente según el tipo de archivo.
Puede anularlo con el cuadro combinado de la derecha."),
    ("Profilo selezionato automaticamente in base all'estensione del file aperto", "Perfil seleccionado automáticamente según la extensión del archivo abierto"),
    ("Profilo utente", "Perfil de usuario"),
    ("Profilo:", "Perfil:"),
    ("Progetti", "Proyectos"),
    ("Progetti LaTeX multi-file: usa il parser di progetto", "Proyectos LaTeX de varios archivos: usar el analizador del proyecto"),
    ("Promuovi sezione", "Promover sección"),
    ("Pronto.", "Listo."),
    ("Proprietà", "Propiedades"),
    ("Prossimo bookmark", "Siguiente marcador"),
    ("Protocollo:", "Protocolo:"),
    ("Provider:", "Proveedor:"),
    ("Pulisci", "Limpiar"),
    ("Pulisci cronologia", "Limpiar historial"),
    ("Pulisci e rilancia automaticamente se gli ausiliari LaTeX sono corrotti", "Limpiar automáticamente archivos auxiliares LaTeX obsoletos y reintentar"),
    ("Pulisci file ausiliari LaTeX dopo la compilazione", "Limpiar archivos auxiliares LaTeX después de compilar"),
    ("Pulisci file ausiliari LaTeX prima della compilazione", "Limpiar archivos auxiliares LaTeX antes de compilar"),
    ("Pulisci file ausiliari ora", "Limpiar archivos auxiliares ahora"),
    ("Pulisci i file ausiliari dopo una compilazione riuscita", "Limpiar archivos auxiliares después de compilación exitosa"),
    ("Pulisci i file ausiliari prima della compilazione", "Limpiar archivos auxiliares antes de compilar"),
    ("Pulisci schermo", "Limpiar pantalla"),
    ("Pulisci tutti i risultati", "Limpiar todos los resultados"),
    ("Pulisci tutto", "Limpiar todo"),
    ("Punteggiatura gen.", "General punctuation"),
    ("Punto e virgola  ;", "Punto y coma  ;"),
    ("Punto=tutto (s)", "Punto = todo (s)"),
    ("PyQt6-WebEngine non è installato.
pip install PyQt6-WebEngine", "PyQt6-WebEngine no está instalado.
pip install PyQt6-WebEngine"),
    ("Quando attivo, l'Outline di un progetto con \\input/\\include usa il parser multi-file invece del preset regex. Disattivalo per tornare al comportamento precedente.", "Cuando está activo, el esquema de un proyecto con \\input/\\include usa el analizador multipartito en lugar del preset regex. Desactívalo para volver al comportamiento anterior."),
    ("Query eseguite di recente", "Consultas recientes"),
    ("Questa azione richiede risultati da più file.
Usa 'Cerca nei file' prima.", "Esta acción requiere resultados de varios archivos."),
    ("R  —  destra adattiva  [tabulary]", "R  —  derecha adaptativa  [tabulary]"),
    ("RGB decimale:", "RGB decimal:"),
    ("Regex errori:", "Regex de errores:"),
    ("Regex non valida: {error}", "Regex inválida: {error}"),
    ("Regex valida", "Regex válida"),
    ("Registra macro", "Grabar macro"),
    ("Registrazione macro avviata.", "Grabación de macro iniciada."),
    ("Registrazione macro fermata.", "Grabación de macro detenida."),
    ("Registrazione macro in corso...", "Grabando macro..."),
    ("Regola il livello di opacità della finestra Cerca", "Ajustar el nivel de opacidad de la ventana de Buscar"),
    ("Rendering diagrammi Mermaid (```mermaid)", "Renderizado de diagramas Mermaid (```mermaid)"),
    ("Rendi la finestra Cerca semi-trasparente per vedere il testo sotto (torna opaca quando ci passi sopra col mouse)", "Hacer la ventana de Buscar semitransparente para ver el texto debajo (vuelve opaca al pasar el ratón por encima)"),
    ("Reset azione", "Restablecer acción"),
    ("Reset tutti", "Restablecer todo"),
    ("Review", "Revisión"),
    ("Revisione Ortografica", "Revisión Ortográfica"),
    ("Revisione ortografica...", "Revisión ortográfica..."),
    ("Riavvia", "Reiniciar"),
    ("Riavvia la sessione terminale", "Reiniciar sesión de terminal"),
    ("Ricarica automaticamente i file modificati esternamente (senza chiedere)", "Recargar automáticamente los archivos modificados externamente (sin preguntar)"),
    ("Ricarica con codifica...", "Recargar con codificación..."),
    ("Ricarica configurazione", "Recargar configuración"),
    ("Ricarica dal disco", "Recargar desde el disco"),
    ("Ricarica task dal progetto", "Recargar tareas del proyecto"),
    ("Ricerca Web", "Búsqueda Web"),
    ("Ricerca auto", "Búsqueda auto"),
    ("Ricerca con distinzione maiuscole/minuscole (case sensitive).
Quando attivo: 'Foo' e 'foo' sono trattati come parole diverse.", "Búsqueda sensible a mayúsculas/minúsculas (case sensitive).
Cuando está activo: 'Foo' y 'foo' se tratan como palabras diferentes."),
    ("Ricerca in corso...", "Buscando..."),
    ("Ricerca in {count} file…", "Buscando en {count} archivos…"),
    ("Ricerca incrementale", "Búsqueda incremental"),
    ("Ricerca intelligente", "Búsqueda inteligente"),
    ("Ricerca rapida...", "Búsqueda rápida..."),
    ("Ricerche recenti", "Búsquedas recientes"),
    ("Richiede che tutti i termini compaiano sulla stessa riga, anche se separati da altro testo.", "Todos los términos deben aparecer en la misma línea, aunque haya otro texto entre ellos."),
    ("Ricompila quando un file incluso (.tex, .bib, immagini) cambia fuori dall'editor. Dopo la prima compilazione i file realmente letti da TeX vengono scoperti dal .fls. Il salvataggio del file attivo è escluso.", "Recompilar cuando un archivo incluido (.tex, .bib, imágenes) cambie fuera del editor. Tras la primera compilación, los archivos realmente leídos por TeX se descubren desde el .fls. Se excluye guardar el archivo activo."),
    ("Riconnessione a {host}…", "Reconectando a {host}…"),
    ("Ricorsivo", "Recursivo"),
    ("Riduci zoom (−25%)", "Reducir zoom (−25%)"),
    ("Riferimenti", "Referencias"),
    ("Riferimenti LaTeX", "Referencias LaTeX"),
    ("Riferimenti LaTeX globali", "Referencias LaTeX globales"),
    ("Riferimenti incrociati", "Referencias cruzadas"),
    ("Riferimento sintassi", "Referencia de sintaxis"),
    ("Riflusso righe/blocco", "Ajuste de líneas/bloque"),
    ("Riga 1, Col 1", "Línea 1, Col 1"),
    ("Riga aggiornata", "Fila actualizada"),
    ("Riga guida verticale", "Línea guía vertical"),
    ("Riga vuota (\\n\\n)", "Blank line (\\n\\n)"),
    ("Riga {line} fuori intervallo (1 – {max}).", "Línea {line} fuera de rango (1 – {max})."),
    ("Riga {n}", "Línea {n}"),
    ("Riga:", "Fila:"),
    ("Righe da esportare", "Filas a exportar"),
    ("Righe:", "Filas:"),
    ("Rimossi {n} file ausiliari.", "Eliminados {n} archivos auxiliares."),
    ("Rimpicciolisci", "Alejar"),
    ("Rimuove automaticamente gli ausiliari .aux/.toc/.lot/.lof/.out corrotti e rilancia la compilazione una sola volta.", "Elimina automáticamente los archivos .aux/.toc/.lot/.lof/.out dañados y reintenta la compilación una vez."),
    ("Rimuove automaticamente spazi e tabulazioni superflue alla fine di ogni riga prima del salvataggio.
Raccomandato per mantenere il codice pulito e i diff leggibili.", "Elimina automáticamente espacios y tabulaciones al final de cada línea antes de guardar.
Recomendado para código limpio y diffs legibles."),
    ("Rimuovi cartella", "Remove folder"),
    ("Rimuovi cursori extra", "Eliminar cursores adicionales"),
    ("Rimuovi dalla toolbar", "Remove from toolbar"),
    ("Rimuovi indicatori di errore", "Eliminar indicadores de error"),
    ("Rimuovi marcatori", "Eliminar marcadores"),
    ("Rimuovi ogni N-esima riga (N):", "Eliminar cada N-ésima fila (N):"),
    ("Rimuovi ogni N-esima riga...", "Eliminar cada enésima línea..."),
    ("Rimuovi righe duplicate (in ordine)", "Eliminar líneas duplicadas (mantener orden)"),
    ("Rimuovi righe duplicate (ordinate)", "Eliminar líneas duplicadas (ordenadas)"),
    ("Rimuovi righe solo spazi", "Eliminar líneas de espacios en blanco"),
    ("Rimuovi righe uniche", "Eliminar líneas únicas"),
    ("Rimuovi righe vuote", "Eliminar líneas vacías"),
    ("Rimuovi selezionato", "Remove selected"),
    ("Rimuovi spazi finali", "Eliminar espacios al final"),
    ("Rimuovi spazi finali al salvataggio", "Eliminar espacios al final al guardar"),
    ("Rimuovi spazi in coda al salvataggio", "Eliminar espacios en blanco al final al guardar"),
    ("Rimuovi tutti i bookmark", "Borrar todos los marcadores"),
    ("Rimuovi tutti i mark", "Borrar todas las marcas"),
    ("Rinomina colonna", "Rename column"),
    ("Rinomina colonna…", "Rename column…"),
    ("Rinomina fallita:
{error}", "Renombrado fallido:
{error}"),
    ("Rinomina simbolo", "Renombrar símbolo"),
    ("Rinomina…", "Renombrar…"),
    ("Riparte dall'inizio quando si raggiunge la fine del documento", "Volver al inicio cuando se alcance el final del documento"),
    ("Ripeti", "Rehacer"),
    ("Ripristina come", "Restaurar como"),
    ("Ripristina default", "Restaurar predeterminados"),
    ("Ripristina documenti non salvati all'avvio", "Restaurar documentos no guardados al inicio"),
    ("Ripristina sessione all'avvio", "Restaurar sesión al inicio"),
    ("Ripristinare tutte le scorciatoie ai valori predefiniti?", "¿Restablecer todos los atajos a sus valores predeterminados?"),
    ("Risultati ricerca nei file", "Resultados de búsqueda en archivos"),
    ("Risultato precedente", "Resultado anterior"),
    ("Risultato precedente  (Shift+F4)", "Resultado anterior  (Shift+F4)"),
    ("Risultato sostituzione:", "Resultado del reemplazo:"),
    ("Risultato successivo", "Resultado siguiente"),
    ("Risultato successivo  (F4)", "Resultado siguiente  (F4)"),
    ("Risultato…", "Result…"),
    ("Ritardo aggiornamento (ms)", "Retraso de actualización (ms)"),
    ("Ritardo aggiornamento:", "Retraso de actualización:"),
    ("Rosso", "Rojo"),
    ("Ruota split view", "Rotar vista dividida"),
    ("SELECT * (tutto)", "SELECT * (todo)"),
    ("SMB — Errore mount", "SMB — Error al montar"),
    ("SMB — Mount share", "SMB — Montar recurso compartido"),
    ("SOLA LETTURA", "SOLO LECTURA"),
    ("Salta", "Omitir"),
    ("Salva", "Guardar"),
    ("Salva automaticamente ogni file modificato (già presente su disco) nel momento in cui l'applicazione perde il fuoco.
Non è necessario premere Ctrl+S per non perdere le modifiche.", "Guarda automáticamente cada archivo modificado (ya en disco) cuando la aplicación pierde el foco.
Los cambios nunca se pierden sin necesidad de pulsar Ctrl+S."),
    ("Salva automaticamente prima di compilare", "Guardado automático antes de compilar/construir"),
    ("Salva automaticamente quando la finestra perde il fuoco", "Guardar automáticamente cuando la ventana pierde el foco"),
    ("Salva come...", "Guardar como..."),
    ("Salva come…", "Guardar como…"),
    ("Salva foglio come…", "Save sheet as…"),
    ("Salva grafico", "Save chart"),
    ("Salva il foglio in un nuovo file scegliendo il formato", "Save the sheet to a new file choosing the format"),
    ("Salva il foglio sul disco (Ctrl+S)", "Save sheet to disk (Ctrl+S)"),
    ("Salva immagine clipboard", "Guardar imagen del portapapeles"),
    ("Salva macro...", "Guardar macro..."),
    ("Salva prima il file per confrontarlo con la versione su disco.", "Guarda primero el archivo para comparar con la versión en disco."),
    ("Salva progetto", "Save project"),
    ("Salva sessione", "Guardar sesión"),
    ("Salva subito una copia del file nella cartella backup quando viene aperto o salvato.
La copia viene aggiornata anche dal timer autobackup periodico.", "Guarda inmediatamente una copia del archivo en la carpeta de copia de seguridad al abrirlo o guardarlo.
La copia también se actualiza mediante el temporizador de copia de seguridad automática periódica."),
    ("Salva tutto", "Guardar todo"),
    ("Salvataggio", "Guardado"),
    ("Salvataggio automatico nella cartella backup", "Guardar automáticamente en la carpeta de copia de seguridad"),
    ("Salvataggio fallito:
{err}", "Error al guardar:
{err}"),
    ("Sblocca", "Soltar"),
    ("Scarica dipendenze Jodit…", "Descargar dependencias de Jodit…"),
    ("Scatole", "Cajas"),
    ("Scegli cartella di confronto", "Choose comparison folder"),
    ("Scegli cartella...", "Elegir carpeta..."),
    ("Scegli colore", "Elegir color"),
    ("Scegli colore…", "Elegir color…"),
    ("Scegli il servizio AI da usare.
Ogni provider richiede una propria chiave API (tranne Ollama, che è locale).", "Elija el servicio de IA a utilizar.
Cada proveedor requiere su propia clave API (excepto Ollama, que es local)."),
    ("Schede aperte", "Pestañas abiertas"),
    ("Schermo intero", "Pantalla completa"),
    ("Scorciatoia", "Atajo"),
    ("Scorciatoie", "Atajos"),
    ("Scrittura", "Escritura"),
    ("Scrivi BOM Unicode", "Escribir BOM Unicode"),
    ("Scroll continuo / Pagina singola — in modalità pagina singola la rotella del mouse cambia pagina", "Desplazamiento continuo / Página individual — en modo página individual, la rueda del ratón cambia páginas"),
    ("Scroll continuo / Pagina singola — in modalità scroll continuo tutte le pagine sono visibili e SyncTeX funziona in entrambe le modalità", "Desplazamiento continuo / Página individual — en modo de desplazamiento continuo todas las páginas son visibles y SyncTeX funciona en ambos modos"),
    ("Se attivo, i risultati della nuova ricerca vengono ACCODATI a quelli già presenti,
senza cancellare le ricerche precedenti.
Puoi così vedere la cronologia di tutte le ricerche fatte.
Clicca sul titolo di una ricerca precedente (riga in blu) per ripristinarne i parametri nei campi.", "Si está activo, los nuevos resultados de búsqueda se AGREGAN a los existentes,
sin borrar las búsquedas anteriores.
Así puede ver el historial de todas las búsquedas realizadas.
Haga clic en el título de una búsqueda anterior (fila azul) para restaurar sus parámetros en los campos."),
    ("Se cond è vera restituisce vero, altrimenti falso", "If cond is true returns true_val, otherwise false_val"),
    ("Se il file non termina con una riga vuota, la aggiunge automaticamente al salvataggio.
Richiesto da molti tool Unix e standard come POSIX.", "Añade una línea en blanco al final si el archivo no termina con una.
Requerido por muchas herramientas Unix y el estándar POSIX."),
    ("Se un file aperto viene modificato da un altro programma, lo ricarica automaticamente senza chiedere conferma.
Attenzione: eventuali modifiche non salvate in NotePadPQ vengono perse.", "Si un archivo abierto es modificado por otro programa, lo recarga automáticamente sin preguntar.
Atención: los cambios no guardados en NotePadPQ se perderán."),
    ("Secondo elemento", "Segundo elemento"),
    ("Segna o deseleziona l'attività sulla riga corrente.
Funziona su righe con - [ ] o - [x].", "Marcar o desmarcar la tarea en la línea actual.
Funciona en líneas con - [ ] o - [x]."),
    ("Segna tutto", "Marcar todo"),
    ("Segna/desegna attività", "Marcar/desmarcar tarea"),
    ("Segnate {count} occorrenze.", "Se marcaron {count} ocurrencia(s)."),
    ("Segui il file (tail -f)", "Seguir el archivo (tail -f)"),
    ("Selettore colori...", "Selector de colores..."),
    ("Selettore schede", "Selector de pestañas"),
    ("Seleziona colore", "Seleccionar color"),
    ("Seleziona directory", "Seleccionar directorio"),
    ("Seleziona directory di ricerca", "Seleccionar directorio de búsqueda"),
    ("Seleziona foglio", "Seleccionar hoja"),
    ("Seleziona i preset da usare nella lista delle funzioni. I preset abilitati sostituiscono i parser integrati per quel linguaggio.", "Selecciona los presets a usar en la lista de funciones. Los presets habilitados reemplazan los analizadores integrados para ese lenguaje."),
    ("Seleziona immagine", "Seleccionar imagen"),
    ("Seleziona prima il testo da formattare.", "Seleccione primero el texto a formatear."),
    ("Seleziona prima un risultato nell'elenco.", "Seleccione primero un resultado de la lista."),
    ("Seleziona prossima occorrenza", "Seleccionar siguiente ocurrencia"),
    ("Seleziona tutte le occorrenze", "Seleccionar todas las ocurrencias"),
    ("Seleziona tutto", "Seleccionar todo"),
    ("Seleziona un ambiente da inserire:", "Selecciona un entorno para insertar:"),
    ("Seleziona un profilo.", "Por favor, selecciona un perfil."),
    ("Seleziona uno o più file dal disco (non serve che siano aperti come tab)
e ne aggiunge il contenuto come contesto nel campo di input.", "Selecciona uno o más archivos del disco (no hace falta que estén abiertos como pestañas)
y añade su contenido como contexto en el campo de entrada."),
    ("Selezione: {n} caratteri", "Selección: {n} caracteres"),
    ("Selezione: {rows}r × {cols}c ({cells} celle)", "Selection: {rows}r × {cols}c ({cells} cells)"),
    ("Separatore", "Separador"),
    ("Separatore di colonna", "Column delimiter"),
    ("Separatore:", "Separador:"),
    ("Server LSP non disponibile.", "Servidor LSP no disponible."),
    ("Sessioni salvate:", "Sesiones guardadas:"),
    ("Sezionamento", "Secciones"),
    ("Sezione", "Sección"),
    ("Sezione *", "Sección *"),
    ("Sfoglia directory", "Explorar directorio"),
    ("Sfoglia e seleziona la cartella di ricerca", "Examinar y seleccionar la carpeta de búsqueda"),
    ("Sfoglia...", "Examinar..."),
    ("Sfoglia…", "Examinar…"),
    ("Share SMB:", "Recurso compartido SMB:"),
    ("Simboli folding", "Folding symbols"),
    ("Simboli letterali", "Letterlike symbols"),
    ("Simboli miscellanei", "Miscellaneous symbols"),
    ("Simboli rapidi:", "Símbolos rápidos:"),
    ("Simboli valuta", "Símbolos de moneda"),
    ("Sincronizza cursore", "Sincronizar cursor"),
    ("Sincronizza cursore tra pannelli", "Sincronizar cursor entre paneles"),
    ("Sincronizza zoom tra pannelli", "Sincronizar zoom entre paneles"),
    ("Sincronizzazione FTP fallita — controlla il pannello FTP", "Sincronización FTP fallida — revisar el panel FTP"),
    ("Sincronizzazione cursore ↔ anteprima", "Sincronización cursor ↔ vista previa"),
    ("Singola riga (\\n)", "Single line (\\n)"),
    ("Sinistra", "Izquierda"),
    ("Sinistra:", "Izquierda:"),
    ("Snippet per linguaggio", "Fragmentos (Snippets) por lenguaje"),
    ("Sola lettura", "Solo lectura"),
    ("Solo pagina", "Solo página"),
    ("Somma", "Suma"),
    ("Somma tutti i valori nel range
Es: =SUM(A1:A10)", "Sum all values in range
Ex: =SUM(A1:A10)"),
    ("Somma: {val}", "Sum: {val}"),
    ("Sopra", "Arriba"),
    ("Sostituire tutte le occorrenze di \"{query}\" in {count} file?

Verranno SCRITTI {count} file su disco.", "¿Reemplazar todas las ocurrencias de \"{query}\" en {count} archivos?

Se ESCRIBIRÁN {count} archivos en disco."),
    ("Sostituire {count} occorrenze di \"{query}\" in '{file}'?", "¿Reemplazar {count} ocurrencias de \"{query}\" en '{file}'?"),
    ("Sostituisce \\hline con i comandi booktabs:
  riga 0 → \\toprule
  righe intermedie → \\midrule
  riga finale → \\bottomrule
Richiede \\usepackage{booktabs}", "Reemplaza \\hline con comandos booktabs:
  fila 0 → \\toprule
  filas intermedias → \\midrule
  última fila → \\bottomrule
Requiere \\usepackage{booktabs}"),
    ("Sostituisce il contenuto dell'editor attivo con l'ultima risposta AI.
Se la risposta contiene un unico blocco codice, viene estratto automaticamente;
altrimenti viene usato il testo completo.

L'operazione è annullabile con Ctrl+Z.", "Reemplaza el contenido del editor activo con la última respuesta de IA.
Si la respuesta contiene exactamente un bloque de código, se extrae automáticamente;
en caso contrario se usa el texto completo.

La operación se puede deshacer con Ctrl+Z."),
    ("Sostituisce il testo in tutti i documenti aperti", "Reemplazar el texto en todos los documentos abiertos"),
    ("Sostituisce la prossima occorrenza trovata", "Reemplazar la siguiente ocurrencia encontrada"),
    ("Sostituisce la query trovata nel risultato selezionato con il testo del campo qui sopra", "Reemplaza la consulta encontrada en el resultado seleccionado con el texto del campo superior"),
    ("Sostituisce le corrispondenze una alla volta, con conferma per ciascuna", "Reemplazar las coincidencias una a una, con confirmación"),
    ("Sostituisce tutte le corrispondenze nei file su disco", "Reemplazar todas las coincidencias en archivos del disco"),
    ("Sostituisce tutte le occorrenze della query nell'editor corrente con il testo del campo qui sopra", "Reemplaza todas las ocurrencias de la consulta en el editor actual con el texto del campo superior"),
    ("Sostituisce tutte le occorrenze nel documento", "Reemplazar todas las ocurrencias en el documento"),
    ("Sostituisci", "Reemplazar"),
    ("Sostituisci con", "Reemplazar con"),
    ("Sostituisci con:", "Reemplazar con:"),
    ("Sostituisci in tutti i documenti aperti", "Reemplazar en todos los documentos abiertos"),
    ("Sostituisci in tutti i file", "Reemplazar en todos los archivos"),
    ("Sostituisci nei file", "Reemplazar en archivos"),
    ("Sostituisci questa corrispondenza", "Reemplazar esta coincidencia"),
    ("Sostituisci selezionato", "Reemplazar seleccionado"),
    ("Sostituisci tutte le corrispondenze in questo file", "Reemplazar todas las coincidencias en este archivo"),
    ("Sostituisci tutte le occorrenze in TUTTI i file dei risultati.
ATTENZIONE: scrive i file su disco.", "Reemplazar en TODOS los archivos de los resultados.
ATENCIÓN: escribe archivos en disco."),
    ("Sostituisci tutti", "Reemplazar todos"),
    ("Sostituisci tutto", "Reemplazar todo"),
    ("Sostituisci uno per uno", "Reemplazar uno por uno"),
    ("Sostituisci...", "Reemplazar..."),
    ("Sostituite {count} occorrenze in {n_files} file.", "Reemplazadas {count} ocurrencias en {n_files} archivos."),
    ("Sostituzione (backreference)", "Reemplazo (referencia inversa)"),
    ("Sostituzione in corso...", "Reemplazando..."),
    ("Sotto", "Abajo"),
    ("Sotto-sottosezione", "Sub-subsección"),
    ("Sotto-sottosezione *", "Sub-subsección *"),
    ("Sottodirectory", "Subdirectorios"),
    ("Sottolineato", "Subrayado"),
    ("Sottosezione", "Subsección"),
    ("Sottosezione *", "Subsección *"),
    ("Sottostringa: n caratteri da posizione start
Es: =MID(A1,2,5)", "Substring: n chars from position start
Ex: =MID(A1,2,5)"),
    ("Sovrascrivi", "Sobrescribir"),
    ("Spaziatura verticale", "Espacio vertical"),
    ("Spazio Orizzontale", "Espacio horizontal"),
    ("Spiega", "Explicar"),
    ("Sposta giù", "Bajar"),
    ("Sposta il mouse sulla griglia", "Mueve el ratón sobre la cuadrícula"),
    ("Sposta minimap a sinistra/destra", "Mover minimapa izquierda/derecha"),
    ("Sposta su", "Subir"),
    ("Sposta tab nell'altro pannello", "Mover pestaña al otro panel"),
    ("Spostare il file '{name}' nel cestino?", "¿Mover el archivo '{name}' a la papelera?"),
    ("Spostare la cartella '{name}' e tutto il suo contenuto nel cestino?", "¿Mover la carpeta '{name}' y todo su contenido a la papelera?"),
    ("Stai usando l'ultima versione disponibile ({current}).
Nessun aggiornamento necessario.", "Estás utilizando la última versión disponible ({current}).
No es necesario actualizar."),
    ("Stampa", "Imprimir"),
    ("Stampa il documento PDF", "Imprimir el documento PDF"),
    ("Stampa...", "Imprimir..."),
    ("Statistica", "Estadística"),
    ("Statistiche colonna…", "Estadísticas de columna…"),
    ("Stile bibliografia", "Estilo de bibliografía"),
    ("Stile:", "Estilo:"),
    ("Stili di carattere", "Estilos de carácter"),
    ("Strumenti", "Herramientas"),
    ("Struttura", "Estructura"),
    ("Struttura JSON/XML", "Estructura JSON/XML"),
    ("Struttura LaTeX", "Estructura LaTeX"),
    ("Struttura documento", "Estructura del documento"),
    ("Struttura sezione", "Nivel de sección"),
    ("Su", "Arriba"),
    ("Su:", "Arriba:"),
    ("Successivo (F3)", "Siguiente (F3)"),
    ("Suggerimenti", "Sugerencias"),
    ("Supporta il progetto (PayPal)...", "Apoyar el proyecto (PayPal)..."),
    ("SyncTeX attivo: clicca sul PDF per andare alla riga nel sorgente", "SyncTeX activo: haga clic en el PDF para ir a la línea fuente"),
    ("Sì", "Sí"),
    ("Sì → git stash push  (salva le modifiche non committate)
No → git stash pop   (ripristina le modifiche salvate)", "Sí → git stash push  (guardar cambios no confirmados)
No → git stash pop   (restaurar cambios guardados)"),
    ("Tabella", "Tabla"),
    ("Tabella Markdown", "Markdown table"),
    ("Tabella caricata: usa il pulsante 'Esporta' per salvarla su file.", "Tabla cargada: usa el botón 'Exportar' para guardarla en un archivo."),
    ("Tabella rapida", "Tabla rápida"),
    ("Tabulazione  \\t", "Tabulación  \\t"),
    ("Taglia", "Cortar"),
    ("Taglia margini bianchi", "Recortar márgenes en blanco"),
    ("Taglio a Destra (Right)", "Recorte derecho"),
    ("Taglio a Sinistra (Left)", "Recorte izquierdo"),
    ("Taglio in Alto (Top)", "Recorte superior"),
    ("Taglio in Basso (Bottom)", "Recorte inferior"),
    ("Task", "Tarea"),
    ("Task completato", "Tarea completada"),
    ("Task fallito", "Tarea fallida"),
    ("Tema attivo:", "Tema activo:"),
    ("Tema esportato in {path}", "Tema exportado a {path}"),
    ("Tema importato: {name}", "Tema importado: {name}"),
    ("Termina processo", "Terminar proceso"),
    ("Terminale", "Terminal"),
    ("Terminale esterno", "Terminal externo"),
    ("Terminale non disponibile: inizializzazione OpenGL fallita (GLX/EGL).
Imposta LIBGL_ALWAYS_SOFTWARE=1 prima del lancio se mancano i driver GPU.", "Terminal no disponible: error al inicializar OpenGL (GLX/EGL).
Establece LIBGL_ALWAYS_SOFTWARE=1 antes del inicio si faltan los drivers GPU."),
    ("Terminale:", "Terminal:"),
    ("Terminato con errore (codice {code}).", "Finalizado con error (código {code})."),
    ("Terminatore di riga impostato a {ending}.", "Fin de línea establecido a {ending}."),
    ("Terzo elemento", "Tercer elemento"),
    ("Test unitari", "Tests unitarios"),
    ("Testa", "Probar"),
    ("Testa connessione", "Probar conexión"),
    ("Tester Espressioni Regolari", "Probador de expresiones regulares"),
    ("Tester espressioni regolari...", "Probador de expresiones regulares..."),
    ("Testo (smart)", "Texto (smart)"),
    ("Testo alt:", "Texto alt:"),
    ("Testo completo", "Texto completo"),
    ("Testo da cercare in tutti i documenti aperti", "Texto a buscar en todos los documentos abiertos"),
    ("Testo da cercare nei file. Supporta espressioni regolari se l'opzione è attiva.", "Texto a buscar en archivos. Admite expresiones regulares si está activado."),
    ("Testo da inserire su ogni riga…", "Text to insert on each line…"),
    ("Testo del link:", "Texto del enlace:"),
    ("Testo dell'abstract.", "Texto del resumen."),
    ("Testo di input…", "Input text…"),
    ("Testo di test", "Texto de prueba"),
    ("Testo esteso della didascalia (opzionale)", "Texto de título extendido (opcional)"),
    ("Testo esteso:", "Texto extendido:"),
    ("Testo normale", "Texto plano"),
    ("Testo sostitutivo da applicare a tutti i documenti aperti", "Texto de reemplazo a aplicar en todos los documentos abiertos"),
    ("Testo sostitutivo. Lascia vuoto per eliminare le corrispondenze.", "Texto de reemplazo. Deja vacío para eliminar las coincidencias."),
    ("Testo sostitutivo. Puoi usare \\1, \\2… per i gruppi regex.", "Texto de reemplazo. Usa \\1, \\2… para referencias de grupos regex."),
    ("Testo sostituzione…", "Texto de reemplazo…"),
    ("Testo su due colonne.", "Texto en dos columnas."),
    ("Testo:", "Texto:"),
    ("Tipo di indentazione", "Tipo de sangría"),
    ("Tipo:", "Type:"),
    ("Tipografia intelligente", "Tipografía inteligente"),
    ("Tipografia intelligente (virgolette, em dash, ellissi)", "Tipografía inteligente (comillas, raya, puntos suspensivos)"),
    ("Token disponibili: {tokens}", "Tokens disponibles: {tokens}"),
    ("Toolbar linguaggio (LaTeX/Markdown)", "Barra de idioma (LaTeX/Markdown)"),
    ("Totale pagine", "Total de páginas"),
    ("Traduci commenti", "Traducir comentarios"),
    ("Traduttore colori", "Traductor de colores"),
    ("Trascina un file dal pannello file: al centro lo apri qui, su un bordo crei un nuovo pannello", "Arrastra un archivo desde el explorador: en el centro se abre aquí, en un borde se crea un panel nuevo"),
    ("Trascinare qui i file da aprire.", "Suelte los archivos aquí para abrirlos."),
    ("Trasparente", "Transparente"),
    ("Trova l'occorrenza precedente (Shift+F3)", "Buscar la ocurrencia anterior (Shift+F3)"),
    ("Trova la prossima occorrenza (F3)", "Buscar la siguiente ocurrencia (F3)"),
    ("Trova precedente", "Buscar anterior"),
    ("Trova successivo", "Buscar siguiente"),
    ("Trova tutte le occorrenze e mostrale per la sostituzione selettiva", "Busca todas las coincidencias y las lista para su reemplazo selectivo"),
    ("Trova tutto", "Buscar todo"),
    ("Trovate {count} corrispondenze in {files} file.
Sostituire tutte? I file su disco verranno modificati.", "Se encontraron {count} coincidencia(s) en {files} archivo(s).
¿Reemplazar todo? Se modificarán los archivos en disco."),
    ("Trovato! Compila i campi dalla scheda \"Nuova voce\".", "¡Encontrado! Completa los campos en \"Nueva entrada\"."),
    ("Tu", "Tú"),
    ("Tutte le righe (ri-esegue la query senza limite)", "Todas las filas (vuelve a ejecutar la consulta sin límite)"),
    ("Tutte le righe come dati", "Todas las filas como datos"),
    ("Tutti i file (*)", "Todos los archivos (*)"),
    ("URL del motore di ricerca. Usa {query} come segnaposto per la parola cercata.
Esempio: https://example.com/search?q={query}", "URL del motor de búsqueda. Usa {query} como marcador de posición para la palabra buscada.
Ejemplo: https://example.com/search?q={query}"),
    ("Ultimi n caratteri da destra
Es: =RIGHT(A1,4)", "Last n characters from right
Ex: =RIGHT(A1,4)"),
    ("Unisce due o più stringhe
Es: =CONCAT(A1,\" \",B1)", "Join two or more strings
Ex: =CONCAT(A1,\" \",B1)"),
    ("Unisci colonne:", "Unir columnas:"),
    ("Unisci righe", "Unir líneas"),
    ("Upload fallito — vedi barra di stato.", "Subida fallida — ver barra de estado."),
    ("Upload fallito: {error}", "Subida fallida: {error}"),
    ("Usa booktabs  (\\toprule / \\midrule / \\bottomrule)", "Usar booktabs  (\\toprule / \\midrule / \\bottomrule)"),
    ("Usa booktabs (\\toprule, \\midrule, \\bottomrule)", "Usar booktabs (\\toprule, \\midrule, \\bottomrule)"),
    ("Usa espressioni regolari nella ricerca nei file", "Usar expresiones regulares en la búsqueda de archivos"),
    ("Usa espressioni regolari nella ricerca su tutti i documenti aperti", "Usar expresiones regulares en todos los documentos abiertos"),
    ("Usa spazi al posto di tab", "Usar espacios en lugar de tabulaciones"),
    ("Usa tabulazioni (invece di spazi)", "Usar tabulaciones (en lugar de espacios)"),
    ("Utente:", "Usuario:"),
    ("Utilità", "Utilidades"),
    ("Vai a pagina {n}", "Ir a la página {n}"),
    ("Vai a... (file, riga, simbolo)", "Ir a... (archivo, línea, símbolo)"),
    ("Vai all'errore precedente", "Ir al error de compilación anterior"),
    ("Vai all'errore successivo", "Ir al siguiente error de compilación"),
    ("Vai alla corrispondenza (parentesi/ambiente)", "Ir al paréntesis correspondiente"),
    ("Vai alla definizione", "Ir a la definición"),
    ("Vai alla home", "Ir al directorio personal"),
    ("Vai alla riga", "Go to line"),
    ("Vai alla riga (1 – {max}):", "Ir a la línea (1 – {max}):"),
    ("Vai alla riga...", "Ir a la línea..."),
    ("Valore", "Value"),
    ("Valore assoluto
Es: =ABS(A1)", "Absolute value
Ex: =ABS(A1)"),
    ("Valore attributo", "Attribute value"),
    ("Valore iniziale:", "Valor inicial:"),
    ("Valore massimo nel range
Es: =MAX(C1:C100)", "Maximum value in range
Ex: =MAX(C1:C100)"),
    ("Valore minimo nel range
Es: =MIN(C1:C100)", "Minimum value in range
Ex: =MIN(C1:C100)"),
    ("Valori tutti zero", "All values are zero"),
    ("Variabili disponibili", "Variables disponibles"),
    ("Varie tecniche", "Miscellaneous technical"),
    ("Verbose (x)", "Detallado (x)"),
    ("Versione", "Versión"),
    ("Versione su disco aperta per confronto.", "Versión en disco abierta para comparación."),
    ("Versione {version} disponibile.", "La versión {version} está disponible."),
    ("Viola", "Morado"),
    ("Virgola  ,", "Coma  ,"),
    ("Vista divisa", "Vista dividida"),
    ("Visualizza", "Ver"),
    ("Visualizzatore Hex", "Visor Hex"),
    ("Visualizzatore PDF", "Visor PDF"),
    ("Visualizzazione", "Visualización"),
    ("Vuoto", "Vacío"),
    ("WORKGROUP  oppure  DOMINIO.LOCAL", "WORKGROUP  o  DOMINIO.LOCAL"),
    ("X  —  auto-width  [tabularx]", "X  —  ancho auto  [tabularx]"),
    ("Zona di split:", "Zona de división:"),
    ("Zona morta modalità dattilografo:", "Zona muerta modo mecanógrafo:"),
    ("Zoom avanti  [Ctrl++]", "Acercar  [Ctrl++]"),
    ("Zoom indietro  [Ctrl+-]", "Alejar  [Ctrl+-]"),
    ("Zoom predefinito", "Restablecer zoom"),
    ("[Errore] {error}", "[Error] {error}"),
    ("[Nessun comando '{action}' nel profilo {profile}]", "[Sin comando '{action}' en el perfil {profile}]"),
    ("[Nessun profilo per {suffix}]", "[Sin perfil para {suffix}]"),
    ("\\[…\\]  (blocco)", "\\[…\\]  (bloque)"),
    ("\\begin{align}  (allineata)", "\\begin{align}  (alineada)"),
    ("\\begin{equation}  (equazione numerata)", "\\begin{equation}  (numerada)"),
    ("\\begin{gather}  (raccolta)", "\\begin{gather}  (agrupada)"),
    ("\\label{}  (etichetta)", "\\label{}  (etiqueta)"),
    ("\\ref{}  (riferimento)", "\\ref{}  (referencia)"),
    ("align (multi-riga numerata)", "align (multilínea numerada)"),
    ("align* (multi-riga non numerata)", "align* (multilínea sin numerar)"),
    ("capitolo", "capítulo"),
    ("caratteri", "caracteres"),
    ("centrato", "centrado"),
    ("colonna corrente del cursore", "columna actual del cursor"),
    ("destra", "derecha"),
    ("directory del file", "directorio del archivo"),
    ("eq:etichetta (opzionale)", "eq:etiqueta (opcional)"),
    ("equation (numerata)", "equation (numerada)"),
    ("equation* (non numerata)", "equation* (sin numerar)"),
    ("es.  red   #FF5500   255,85,0   rgb(0,128,255)   hsl(200,80%,50%)", "e.g.  red   #FF5500   255,85,0   rgb(0,128,255)   hsl(200,80%,50%)"),
    ("es. (\\w+)\\s+(\\d+)", "e.g. (\\w+)\\s+(\\d+)"),
    ("es. 11111111", "e.g. 11111111"),
    ("es. 255", "e.g. 255"),
    ("es. 377", "e.g. 377"),
    ("es. 400 oppure 50%", "p.ej. 400 o 50%"),
    ("es. E = mc^2  oppure  \\frac{a}{b} = \\sqrt{c^2 - d^2}", "ej. E = mc^2  o  \\frac{a}{b} = \\sqrt{c^2 - d^2}"),
    ("es. FF", "e.g. FF"),
    ("es. \\1 - \\2  oppure  \\g<nome>", "e.g. \\1 - \\2  or  \\g<name>"),
    ("es. documents  oppure  homes", "ej. documents  o  homes"),
    ("es. llr  o  l|c|r", "ej. llr  o  l|c|r"),
    ("es. myterm --workdir {DIR}", "ej. myterm --workdir {DIR}"),
    ("estensione con punto", "extensión con punto"),
    ("file corrente", "archivo actual"),
    ("file,riga,colonna,testo", "archivo,línea,columna,texto"),
    ("git add . + git commit — Apre un dialog per scegliere
i file da includere e scrivere il messaggio di commit.", "git add . + git commit — Abre un diálogo para elegir
qué archivos incluir y escribir el mensaje del commit."),
    ("git pull — Scarica e integra le modifiche dal remote.
Mantiene il repo locale sincronizzato con il server.", "git pull — Descargar e integrar cambios desde el remoto.
Mantiene el repositorio local sincronizado con el servidor."),
    ("git push — Carica i commit locali sul remote.
Richiede almeno un remote configurato (es. origin).", "git push — Subir commits locales al remoto.
Requiere al menos un remoto configurado (p.ej. origin)."),
    ("gruppo {n}", "group {n}"),
    ("iNVERTI mAIUSCOLO/mINUSCOLO", "iNVERTIR mAYÚSCULAS/mINÚSCULAS"),
    ("immagine", "imagen"),
    ("it", "es"),
    ("l  —  sinistra", "l  —  izquierda"),
    ("link", "enlace"),
    ("minuscolo", "minúsculas"),
    ("minuti", "minutos"),
    ("modificato", "modificado"),
    ("mount.cifs non trovato.
Installa: sudo apt install cifs-utils", "mount.cifs no encontrado.
Instala: sudo apt install cifs-utils"),
    ("nessuno", "ninguno"),
    ("nome file con estensione", "nombre de archivo con extensión"),
    ("nome file senza estensione", "nombre de archivo sin extensión"),
    ("paragrafo", "párrafo"),
    ("paramiko non installato.
Esegui: pip install paramiko", "paramiko no está instalado.
Ejecuta: pip install paramiko"),
    ("parole", "palabras"),
    ("percorso completo del file", "ruta completa del archivo"),
    ("percorso completo senza estensione", "ruta completa sin extensión"),
    ("piccola", "pequeña"),
    ("p{3cm}  —  paragrafo", "p{3cm}  —  párrafo"),
    ("r  —  destra", "r  —  derecha"),
    ("riga corrente del cursore", "línea actual del cursor"),
    ("riga {line:>5}  col {col}", "línea {line:>5}  col {col}"),
    ("selezione", "selección"),
    ("senza_nome", "sin_título"),
    ("sezione", "sección"),
    ("sinistra", "izquierda"),
    ("sintassi", "sintaxis"),
    ("sottoparagrafo", "subpárrafo"),
    ("sottosezione", "subsección"),
    ("sottosottosezione", "subsubsección"),
    ("tab:etichetta", "tab:etiqueta"),
    ("tabularx  —  larghezza fissa (col X)", "tabularx  —  ancho fijo (col X)"),
    ("tabulary  —  colonne adattive (L/C/R)", "tabulary  —  columnas adaptativas (L/C/R)"),
    ("testo letterale qui", "texto literal aquí"),
    ("vuoto = non applicabile", "vacío = no aplicable"),
    ("xltabular  —  multipage + larghezza fissa", "xltabular  —  multipágina + ancho fijo"),
    ("{DIR} = cartella del file corrente", "{DIR} = carpeta del archivo actual"),
    ("{count} elementi in {path}", "{count} elementos en {path}"),
    ("{count} file hanno modifiche non salvate.
Salvare tutto prima di chiudere?", "{count} archivos tienen cambios sin guardar.
¿Guardar todo antes de cerrar?"),
    ("{count} parole", "{count} palabras"),
    ("{count} simboli trovati  {lang}", "{count} symbols found  {lang}"),
    ("{current} di {total}", "{current} de {total}"),
    ("{matches} corrispondenze", "{matches} coincidencias"),
    ("{n} file ausiliari rimossi: {files}", "{n} archivos auxiliares eliminados: {files}"),
    ("{n} match trovati", "{n} coincidencias"),
    ("{n} numeri trovati", "{n} números encontrados"),
    ("{n} pagine", "{n} páginas"),
    ("|  —  singolo", "|  —  simple"),
    ("||  —  doppio", "||  —  doble"),
    ("È disponibile una nuova versione!
Versione corrente: {current}
Nuova versione: {latest}

Vuoi aprire la pagina per scaricare l'aggiornamento?", "¡Hay una nueva versión disponible!
Versión actual: {current}
Nueva versión: {latest}

¿Deseas abrir la página para descargar la actualización?"),
    ("— Nessun profilo —", "— Sin perfiles —"),
    ("— automatico —", "— automático —"),
    ("… {n} problemi in altri file del workspace (non mostrati)", "… {n} problemas en otros archivos del espacio de trabajo (ocultos)"),
    ("↗ Vai alla riga", "↗ Ir a la línea"),
    ("↵ Enter o doppio click per aprire la sezione nel manuale", "↵ Enter o doble clic para abrir la sección en el manual"),
    ("⇅ Scambia", "⇅ Intercambiar"),
    ("− Righe sel.", "− Del. rows"),
    ("⌫ Pulisci", "⌫ Clear"),
    ("① Pannello 1", "① Panel 1"),
    ("② Pannello 2", "② Panel 2"),
    ("─────── Separatore ───────", "─────── Separator ───────"),
    ("▶  Profilo attivo:  <b>{name}</b>", "▶  Perfil activo:  <b>{name}</b>"),
    ("▶ Esegui", "▶ Ejecutar"),
    ("▶ {action} in corso — profilo: {profile} …", "▶ {action} en progreso — perfil: {profile} …"),
    ("⚠  Modifiche non salvate", "⚠  Cambios sin guardar"),
    ("⚠ 'cryptography' non installata.
Solo XOR e Caesar disponibili.
Installa con: pip install cryptography", "⚠ 'cryptography' no instalado.
Solo XOR y Caesar disponibles.
Instalar con: pip install cryptography"),
    ("⚠ Con dimensioni specificate viene inserito HTML (<img>): non tutti i renderer Markdown supportano questo formato.", "⚠ Con dimensiones especificadas se inserta HTML (<img>): no todos los renderizadores Markdown soportan este formato."),
    ("⚠ Conflitto con: {action}", "⚠ Conflicto con: {action}"),
    ("⚠ Directory non valida", "⚠ Directorio no válido"),
    ("⚠ Inserisci il testo da cercare", "⚠ Introduce el texto a buscar"),
    ("⚠ Regex non valida: {error}", "⚠ Expresión regular inválida: {error}"),
    ("⚠ ollama non raggiungibile", "⚠ ollama no accesible"),
    ("⚠️ [Magic Comment ignorato: il file root '{file}' non esiste in {dir}]", "⚠️ [Magic Comment ignorado: el archivo raíz '{file}' no existe en {dir}]"),
    ("⚠️ [Magic Comment richiede '{program}', ma nessun profilo di build corrisponde: uso il profilo configurato]", "⚠️ [Magic Comment solicita '{program}', pero no hay un perfil de compilación coincidente: se usa el perfil configurado]"),
    ("⚡ Modalità Draft (nessun pdf prodotto)", "⚡ Modo Borrador (sin PDF)"),
    ("✅ Applica modifiche e Chiudi", "✅ Apply changes and Close"),
    ("✏ Chiedi sulla selezione", "✏ Preguntar sobre la selección"),
    ("✏ Sostituisci questa occorrenza", "✏ Reemplazar esta ocurrencia"),
    ("✏ Sostituisci tutte le occorrenze", "✏ Reemplazar todas las ocurrencias"),
    ("✓  Override salvato (sovrascrive il built-in)", "✓  Override guardado (sobreescribe el integrado)"),
    ("✓  Profilo salvato", "✓  Perfil guardado"),
    ("✓ Aperto: {path}", "✓ Abierto: {path}"),
    ("✓ Caricato: {path}", "✓ Subido: {path}"),
    ("✓ Connesso a {user}@{host}:{port}", "✓ Conectado a {user}@{host}:{port}"),
    ("✓ Creato: {path}", "✓ Creado: {path}"),
    ("✓ Montata: {path}", "✓ Montado: {path}"),
    ("✓ Share montata con successo:
{path}", "✓ Recurso montado correctamente:
{path}"),
    ("✓ Share montata in:
{path}

Puoi aprire i file direttamente da quella cartella.", "✓ Recurso montado en:
{path}

Puedes abrir archivos directamente desde esa carpeta."),
    ("✓ Sostituite {count} occorrenze in {files} file", "✓ {count} ocurrencia(s) reemplazada(s) en {files} archivo(s)"),
    ("✓ {count} occorrenze", "✓ {count} ocurrencias"),
    ("✓ {matches} corrispondenze", "✓ {matches} coincidencias"),
    ("✓ {matches} corrispondenze in {files} file", "✓ {matches} coincidencias en {files} archivo(s)"),
    ("✔ Profilo attivo (impostato manualmente)", "✔ Perfil activo (establecido manualmente)"),
    ("✔ Profilo attivo per il file corrente", "✔ Perfil activo para el archivo actual"),
    ("✕ Annulla", "✕ Cancel"),
    ("✗  Inserisci un nome per il profilo", "✗  Enter a name for the profile"),
    ("✗  PDF non trovato  — profilo: {profile}", "✗  PDF not found  — profile: {profile}"),
    ("✗ Pulisci", "✗ Clear"),
    ("✦ Installa ora", "✦ Instalar ahora"),
    ("✨ Genera SQL", "✨ Generate SQL"),
    ("⬅ Copia a Sinistra", "⬅ Copy to Left"),
    ("⬇ Esporta…", "⬇ Export…"),
    ("🎨 Colore {color_num}: {count} occorrenze evidenziate", "🎨 Color {color_num}: {count} ocurrencias resaltadas"),
    ("🎨 Tutti i mark rimossi", "🎨 Todas las marcas borradas"),
    ("💾  Salva corrente...", "💾  Guardar actual..."),
    ("💾 Salva", "💾 Guardar"),
    ("💾 Salva immagine…", "💾 Save image…"),
    ("📁 Nuova cartella", "📁 Nueva carpeta"),
    ("📂  Carica", "📂  Cargar"),
    ("📂 Cerca nei file", "📂 Buscar en archivos"),
    ("📄 Chiedi sul file", "📄 Preguntar sobre el archivo"),
    ("📄 Nuovo file", "📄 Nuevo archivo"),
    ("📊 Column Statistics  (copiato)", "📊 Column Statistics  (copiado)"),
    ("📋 Copia come CSV", "📋 Copiar como CSV"),
    ("📋 Copia output", "📋 Copiar salida"),
    ("📋 Copia posizione (file:riga)", "📋 Copiar posición (archivo:línea)"),
    ("📋 Copia tutto", "📋 Copiar todo"),
    ("📤 Esporta/Salva come…", "📤 Export/Save as…"),
    ("🔍  Filtra oggetti…", "🔍  Filter objects…"),
    ("🔍 \"{query}\"  ({total} occorrenze in {n_files} file)", "🔍 \"{query}\"  ({total} coincidencias en {n_files} archivos)"),
    ("🔍 \"{query}\" — 1 occorrenza in 1 file", "🔍 \"{query}\" — 1 coincidencia en 1 archivo"),
    ("🔍 \"{query}\" — {total} occorrenz{s} in {n_files} file{fs}", "🔍 \"{query}\" — {total} coincidencia{s} en {n_files} archivo{fs}"),
    ("🔍 Cerca nei risultati…", "🔍 Buscar en resultados…"),
    ("🔍 Cerca nel documento", "🔍 Buscar en el documento"),
    ("🔍 Cerca nel documento aperto…", "🔍 Buscar en el documento abierto…"),
    ("🔍 Filtra nei risultati", "🔍 Filtrar resultados"),
    ("🔍 Filtra risultati…", "🔍 Filtrar resultados…"),
    ("🔍 Filtra:", "🔍 Filter:"),
    ("🔍 Ricerca in corso…", "🔍 Buscando…"),
    ("🗑  Elimina", "🗑  Eliminar"),
    ("🗑 Pulisci", "🗑 Limpiar"),
    ("🪄 [Magic Comment rilevato: compilo file root -> {root}]", "🪄 [Magic Comment detectado: compilando archivo raíz -> {root}]"),
    ("🪄 [Magic Comment: compilo con {program} (profilo: {profile})]", "🪄 [Magic Comment: compilando con {program} (perfil: {profile})]"),
];

pub const FR: &[(&str, &str)] = &[
    ("$…$  (inline)", "$…$  (en ligne)"),
    ("(apri un file per scoprire i task del progetto)", "(ouvrir un fichier pour découvrir les tâches du projet)"),
    ("(cartella predefinita dati utente)", "(dossier de données utilisateur par défaut)"),
    ("(disabilitato)", "(désactivé)"),
    ("(in fondo se nessuna riga è selezionata)", "(at the end if no row is selected)"),
    ("(nessun comando build per questo profilo)", "(aucune commande de build pour ce profil)"),
    ("(nessun comando compile per questo profilo)", "(aucune commande de compilation pour ce profil)"),
    ("(nessun comando run per questo profilo)", "(aucune commande d'exécution pour ce profil)"),
    ("(nessun file aperto — profilo non determinato)", "(aucun fichier ouvert — profil non déterminé)"),
    ("(nessun profilo)", "(aucun profil)"),
    ("(nessun suggerimento)", "(aucune suggestion)"),
    ("(nessun task trovato in {dir})", "(no task found in {dir})"),
    ("(nessuna query recente)", "(aucune requête récente)"),
    ("(prime {max_items} righe mostrate)", "({max_items} premières lignes)"),
    ("(solo LaTeX e Markdown)", "(LaTeX and Markdown only)"),
    ("(vuoto)", "(vide)"),
    ("+ Accoda", "+ Ajouter"),
    ("+ Nuova…", "+ Nouveau…"),
    ("+ Separatore", "+ Séparateur"),
    ("+Gruppo", "+Group"),
    ("0 match trovati", "0 correspondance"),
    ("0 risultati per «{query}»", "0 résultats pour « {query} »"),
    ("1 match trovato", "1 correspondance"),
    ("Abbassa sezione", "Rétrograder la section"),
    ("Abilita", "Activer"),
    ("Abilita autobackup periodico", "Activer la sauvegarde automatique périodique"),
    ("Abilita autocompletamento", "Activer la saisie semi-automatique"),
    ("Abilita il ragionamento esteso di Claude (Opus 4.7 e Sonnet 4.5-thinking).

Con questa opzione attiva, il modello 'pensa' prima di rispondere:
analizza il problema da più angolazioni e produce risposte più accurate
su matematica, logica, codice complesso e pianificazione.

Svantaggio: usa molti più token e la risposta arriva più lentamente.", "Activer le raisonnement étendu de Claude (Opus 4.7 et Sonnet 4.5-thinking).

Avec cette option, le modèle 'réfléchit' avant de répondre :
il analyse le problème sous plusieurs angles et produit des réponses plus précises
pour les maths, la logique, le code complexe et la planification.

Inconvénient : utilise beaucoup plus de tokens et la réponse arrive plus lentement."),
    ("Abilita il rendering di diagrammi Mermaid nei blocchi mermaid)", "Activer le rendu des diagrammes Mermaid dans les blocs mermaid)"),
    ("Abilita intestazione", "Activer l'en-tête"),
    ("Abilita pannello anteprima laterale", "Activer le panneau d'aperçu latéral"),
    ("Abilita piè di pagina", "Activer le pied de page"),
    ("Abilitato", "Activé"),
    ("Accenti internazionali", "Accents internationaux"),
    ("Adatta alla larghezza", "Ajuster à la largeur"),
    ("Adatta alla pagina intera", "Ajuster à la page entière"),
    ("Aggiorna (F5)", "Actualiser (F5)"),
    ("Aggiorna albero", "Actualiser l'arbre"),
    ("Aggiorna lista", "Refresh list"),
    ("Aggiorna lista file", "Actualiser la liste"),
    ("Aggiorna schema", "Actualiser le schéma"),
    ("Aggiunge il testo selezionato (o il file intero se nulla è selezionato)
direttamente nel punto in cui si trova il cursore nel campo di input.

Utile per aggiungere contesto in mezzo a un messaggio già scritto.", "Ajoute le texte sélectionné (ou le fichier entier si rien n'est sélectionné)
directement à la position du curseur dans le champ de saisie.

Utile pour ajouter du contexte au milieu d'un message déjà rédigé."),
    ("Aggiungi", "Ajouter"),
    ("Aggiungi al dizionario", "Ajouter au dictionnaire"),
    ("Aggiungi alla toolbar", "Add to toolbar"),
    ("Aggiungi commenti magici…", "Ajouter des commentaires magiques…"),
    ("Aggiungi cursore sopra", "Ajouter un curseur au-dessus"),
    ("Aggiungi cursore sotto", "Ajouter un curseur en dessous"),
    ("Aggiungi file", "Add file"),
    ("Aggiungi file al progetto", "Add file to project"),
    ("Aggiungi file…", "Add file…"),
    ("Aggiungi gruppo", "Add group"),
    ("Aggiungi gruppo…", "Add group…"),
    ("Aggiungi margine verticale per ogni riga", "Ajouter une marge verticale par ligne"),
    ("Aggiungi nuova riga a fine file", "Ajouter une nouvelle ligne à la fin du fichier"),
    ("Aggiungi riga vuota a fine file", "Ajouter une nouvelle ligne à la fin du fichier"),
    ("Aggiungi/Rimuovi bookmark", "Ajouter/Supprimer un signet"),
    ("Aiuto", "Aide"),
    ("Aiuto contestuale", "Aide contextuelle"),
    ("Algoritmo:", "Algorithme:"),
    ("All'avvio recupera anche il contenuto dei documenti che non erano stati salvati (hot exit).
Il testo digitato non viene mai perso, anche senza Ctrl+S.", "Au démarrage, récupère aussi le contenu des documents non enregistrés (hot exit).
Aucun travail n'est perdu, même sans appuyer sur Ctrl+S."),
    ("All'avvio riapre tutti i file che erano aperti nell'ultima sessione.
Solo i file già presenti su disco vengono ripristinati.", "Au démarrage, rouvre tous les fichiers qui étaient ouverts lors de la dernière session.
Seuls les fichiers encore présents sur le disque sont restaurés."),
    ("Allinea Tabella", "Aligner le Tableau"),
    ("Allinea a destra", "Aligner à droite"),
    ("Allinea a sinistra", "Aligner à gauche"),
    ("Allineamento colonne:", "Alignement des colonnes :"),
    ("Allineamento:", "Alignement :"),
    ("Alterna delimitatori matematica", "Basculer les délimiteurs mathématiques"),
    ("Altezza:", "Hauteur :"),
    ("Altro ▾", "Plus ▾"),
    ("Ambiente", "Environnement"),
    ("Ambiente:", "Environnement :"),
    ("Ambienti", "Environnements"),
    ("Ambienti lista", "Environnements de liste"),
    ("Ambienti tabella", "Environnements de tableau"),
    ("Ampiezza della zona di bordo che attiva lo split", "Largeur de la zone de bord qui déclenche la division"),
    ("Analizza il codice alla ricerca di bug e propone
la versione corretta con spiegazione degli errori trovati.", "Analyse le code à la recherche de bugs et propose
la version corrigée avec explication des erreurs trouvées."),
    ("Analizza log con AI", "Analyser le journal avec l'IA"),
    ("Analizza questo log di compilazione, spiega gli errori e suggerisci come correggerli.", "Analysez ce journal de compilation, expliquez les erreurs et suggérez des corrections."),
    ("Annulla", "Annuler"),
    ("Annullata.", "Annulé."),
    ("Anteprima", "Aperçu"),
    ("Anteprima (prime 5 righe):", "Aperçu (5 premières lignes):"),
    ("Anteprima BibTeX", "Aperçu BibTeX"),
    ("Anteprima HTML", "Aperçu HTML"),
    ("Anteprima Markdown", "Aperçu Markdown"),
    ("Anteprima abilitata.", "Aperçu activé."),
    ("Anteprima di stampa", "Aperçu avant impression"),
    ("Anteprima disabilitata.", "Aperçu désactivé."),
    ("Anteprima log:", "Aperçu du journal :"),
    ("Anteprima tabella (prime 10 righe dati)", "Table preview (first 10 data rows)"),
    ("Anteprima testo grezzo (prime 15 righe)", "Raw text preview (first 15 rows)"),
    ("Applica", "Appliquer"),
    ("Applica a tutte le colonne", "Appliquer à toutes les colonnes"),
    ("Applica a tutte le righe", "Appliquer à toutes les lignes"),
    ("Applica font", "Appliquer la police"),
    ("Apre il terminale di sistema nella cartella del file corrente.
Se nessun file è aperto, usa la cartella di NotePadPQ.", "Ouvre le terminal système dans le dossier du fichier courant.
Si aucun fichier n'est ouvert, utilise le dossier de NotePadPQ."),
    ("Apre l'ultima risposta AI in un nuovo tab vuoto.
Contiene il testo completo della risposta, inclusi spiegazione e codice.", "Ouvre la dernière réponse IA dans un nouvel onglet vide.
Contient le texte complet de la réponse, y compris l'explication et le code."),
    ("Apre la pagina Wikipedia completa nel browser predefinito", "Ouvrir la page Wikipédia complète dans le navigateur par défaut"),
    ("Apre un menu con altre azioni contestuali:
Ottimizza, Test unitari, Review, Traduci commenti…", "Ouvre un menu avec d'autres actions contextuelles :
Optimiser, Tests unitaires, Review, Traduire les commentaires…"),
    ("Apri", "Ouvrir"),
    ("Apri PDF", "Ouvrir PDF"),
    ("Apri PDF…", "Ouvrir PDF…"),
    ("Apri come testo", "Ouvrir comme texte"),
    ("Apri directory contenente", "Ouvrir le dossier contenant"),
    ("Apri documento rich text", "Ouvrir un document texte enrichi"),
    ("Apri documento…", "Ouvrir un document…"),
    ("Apri file", "Open file"),
    ("Apri file selezionato", "Ouvrir le fichier sélectionné"),
    ("Apri foglio di calcolo", "Ouvrir une feuille de calcul"),
    ("Apri foglio...", "Ouvrir une feuille..."),
    ("Apri il PDF generato nel pannello anteprima", "Ouvrir le PDF généré dans le panneau d'aperçu"),
    ("Apri il PDF nel pannello web Qt integrato (modalità browser)", "Ouvrir le PDF dans le panneau web Qt intégré (mode navigateur)"),
    ("Apri le impostazioni per configurare le chiavi API.
Ogni provider (Anthropic, OpenAI, Gemini) richiede una chiave separata.
Per Ollama non serve nessuna chiave.", "Ouvrir les paramètres pour configurer les clés API.
Chaque fournisseur (Anthropic, OpenAI, Gemini) nécessite une clé séparée.
Ollama ne nécessite aucune clé."),
    ("Apri nel browser", "Ouvrir dans le navigateur"),
    ("Apri progetto", "Open project"),
    ("Apri progetto…", "Open project…"),
    ("Apri terminale qui", "Ouvrir le terminal ici"),
    ("Apri un file .bib per usare questo comando.", "Ouvrez un fichier .bib pour utiliser cette commande."),
    ("Apri un file per attivare il profilo di compilazione", "Ouvrez un fichier pour activer le profil de compilation"),
    ("Apri un nuovo tab di query", "Open a new query tab"),
    ("Apri un terminale sotto l'output di compilazione", "Ouvrir un terminal sous la sortie de compilation"),
    ("Apri...", "Ouvrir..."),
    ("Apri/chiudi il campo System Prompt.

Il system prompt è una istruzione permanente che il modello segue
per tutta la conversazione, prima di qualsiasi messaggio dell'utente.

Esempi utili:
  • «Rispondi sempre in italiano»
  • «Sei un esperto di Python. Sii conciso.»
  • «Non usare mai elenchi puntati nelle risposte»", "Ouvrir/fermer le champ System Prompt.

Le system prompt est une instruction permanente que le modèle suit
tout au long de la conversation, avant tout message utilisateur.

Exemples utiles :
  • «Réponds toujours en français»
  • «Tu es un expert Python. Sois concis.»
  • «N'utilise jamais de listes à puces»"),
    ("Apri: {name}", "Open: {name}"),
    ("Arabo", "Arabic"),
    ("Arancione", "Orange"),
    ("Aspetto", "Apparence"),
    ("Assegna", "Assigner"),
    ("Attenua il testo fuori dal paragrafo corrente per aiutare la concentrazione", "Atténuer le texte en dehors du paragraphe courant"),
    ("Attenua il testo fuori dal paragrafo corrente. Attivabile dal menu Documento.", "Atténuer le texte en dehors du paragraphe courant. Activable depuis le menu Document."),
    ("Attiva automaticamente", "Activer automatiquement"),
    ("Attiva dopo:", "Déclencher après :"),
    ("Attiva tail mode: scorrimento automatico a fine output", "Mode tail : défilement automatique vers la fin de la sortie"),
    ("Attiva/disattiva la sincronizzazione navigazione PDF ↔ TeX", "Activer/désactiver la synchronisation de navigation PDF ↔ TeX"),
    ("Aumenta indentazione", "Augmenter l'indentation"),
    ("Aumenta zoom (+25%)", "Augmenter le zoom (+25%)"),
    ("Auto-chiusura parentesi/virgolette", "Fermeture auto. des parenthèses/guillemets"),
    ("Auto-indenta su incolla", "Auto-indentation au collage"),
    ("Auto-salvataggio", "Enregistrement automatique"),
    ("Autobackup automatico", "Sauvegarde automatique"),
    ("Autocompletamento", "Saisie semi-automatique"),
    ("Automatico (rileva il terminale installato)", "Automatique (détecte le terminal installé)"),
    ("Autore", "Auteur"),
    ("Avanti", "Vers le bas"),
    ("Avanzate", "Avancé"),
    ("Avvia la ricerca nei file della cartella selezionata", "Démarrer la recherche dans les fichiers du dossier sélectionné"),
    ("Avvia la ricerca nel documento aperto nell'editor corrente.
I risultati vengono aggiunti all'albero e sostituiscono quelli precedenti.
Funziona come il 'Trova tutto' ma integrato in questo pannello.", "Lance la recherche dans le document actuellement ouvert.
Les résultats remplacent les précédents.
Fonctionne comme 'Tout rechercher' mais intégré dans ce panneau."),
    ("Avvia la ricerca su Wikipedia", "Rechercher sur Wikipédia"),
    ("Avvio: {command}", "Démarrage : {command}"),
    ("Avvisi", "Avertissements"),
    ("Avviso formattazione", "Avertissement de mise en forme"),
    ("Avvolgi in Ambiente...", "Entourer d'un Environnement..."),
    ("Avvolgi in ambiente", "Encadrer dans un environnement"),
    ("Avvolgi selezione", "Envelopper la sélection"),
    ("Azione", "Action"),
    ("Backup automatico non riuscito per {path}: {error}", "La sauvegarde automatique a echoue pour {path} : {error}"),
    ("Barra degli strumenti", "Barre d'outils"),
    ("Barra di ricerca rapida", "Barre de recherche rapide"),
    ("Barra di stato", "Barre d'état"),
    ("Barra verticale  |", "Barre verticale  |"),
    ("Barrato", "Barré"),
    ("BibTeX Wizard", "Assistant BibTeX"),
    ("BibTeX Wizard...", "Assistant BibTeX..."),
    ("Bibliografia", "Bibliographie"),
    ("Binario", "Binaire"),
    ("Binario:", "Binaire:"),
    ("Blocco di codice", "Bloc de code"),
    ("Blu", "Bleu"),
    ("Bookmark precedente", "Signet précédent"),
    ("Bordo destro (ultima colonna):", "Bordure droite (dernière colonne) :"),
    ("Bordo inferiore (ultima riga)", "Bordure inférieure (dernière ligne)"),
    ("Bordo sinistro:", "Bordure gauche :"),
    ("Bordo superiore", "Bordure supérieure"),
    ("Build", "Générer"),
    ("C  —  centro adattivo  [tabulary]", "C  —  centre adaptatif  [tabulary]"),
    ("CARATTERI BASE
.       Qualsiasi carattere (tranne \\n)
\\d      Cifra [0-9]
\\D      Non-cifra
\\w      Parola [a-zA-Z0-9_]
\\W      Non-parola
\\s      Spazio bianco
\\S      Non-spazio
\\b      Confine di parola
\\B      Non-confine

QUANTIFICATORI
*       0 o più (greedy)
+       1 o più (greedy)
?       0 o 1 (greedy)
*?      0 o più (lazy)
+?      1 o più (lazy)
{n}     Esattamente n volte
{n,m}   Da n a m volte

ANCORE
^       Inizio riga/stringa
$       Fine riga/stringa
\\A      Inizio stringa
\\Z      Fine stringa

GRUPPI
(...)       Gruppo di cattura
(?:...)     Gruppo non catturante
(?P<n>...)  Gruppo con nome n
(?=...)     Lookahead positivo
(?!...)     Lookahead negativo
(?<=...)    Lookbehind positivo
(?<!...)    Lookbehind negativo

CLASSI
[abc]   a, b o c
[^abc]  Non a, b o c
[a-z]   Da a a z
[\\d\\w]  Cifre e parole

SOSTITUZIONE
\\1, \\2  Gruppo catturato per numero
\\g<n>   Gruppo catturato per nome n", "BASIC CHARACTERS
.       Any character (except \\n)
\\d      Digit [0-9]
\\D      Non-digit
\\w      Word char [a-zA-Z0-9_]
\\W      Non-word char
\\s      Whitespace
\\S      Non-whitespace
\\b      Word boundary
\\B      Non-boundary

QUANTIFIERS
*       0 or more (greedy)
+       1 or more (greedy)
?       0 or 1 (greedy)
*?      0 or more (lazy)
+?      1 or more (lazy)
{n}     Exactly n times
{n,m}   Between n and m times

ANCHORS
^       Line/string start
$       Line/string end
\\A      String start
\\Z      String end

GROUPS
(...)       Capturing group
(?:...)     Non-capturing group
(?P<n>...)  Named group n
(?=...)     Positive lookahead
(?!...)     Negative lookahead
(?<=...)    Positive lookbehind
(?<!...)    Negative lookbehind

CHARACTER CLASSES
[abc]   a, b or c
[^abc]  Not a, b or c
[a-z]   From a to z
[\\d\\w]  Digits and word chars

REPLACEMENT
\\1, \\2  Captured group by number
\\g<n>   Captured group by name n"),
    ("CJK (comuni)", "CJK (common)"),
    ("Campo di input del messaggio.
Puoi scrivere liberamente oppure usare i pulsanti sopra
per inserire automaticamente il codice come contesto.

Ctrl+Invio — invia il messaggio", "Champ de saisie du message.
Vous pouvez écrire librement ou utiliser les boutons ci-dessus
pour insérer automatiquement du code comme contexte.

Ctrl+Entrée — envoyer le message"),
    ("Campo di ricerca. Inserisci il testo da cercare.
Puoi usare espressioni regolari se l'opzione è attiva.", "Champ de recherche. Entrez le texte à trouver.
Les expressions régulières sont prises en charge si l'option est activée."),
    ("Cancella cronologia", "Effacer l'historique"),
    ("Cancella tutta la cronologia della conversazione e riparte da zero.
L'AI non ricorderà i messaggi precedenti dopo questa azione.", "Efface tout l'historique de la conversation et repart de zéro.
L'IA ne se souviendra plus des messages précédents après cette action."),
    ("Capitolo", "Chapitre"),
    ("Capitolo *", "Chapitre *"),
    ("Caption tabella", "Légende du tableau"),
    ("Caption:", "Légende :"),
    ("Carattere:", "Police :"),
    ("Carica macro...", "Charger une macro..."),
    ("Carica su FTP", "Envoyer vers FTP"),
    ("Caricamento…", "Chargement…"),
    ("Caricato solo il foglio attivo: «{sheet}».
Il supporto multi-foglio non è ancora disponibile.", "Only the active sheet was loaded: «{sheet}».
Multi-sheet support is not yet available."),
    ("Caricato solo il primo foglio: «{sheet}».
Il supporto multi-foglio non è ancora disponibile.", "Only the first sheet was loaded: «{sheet}».
Multi-sheet support is not yet available."),
    ("Cartella backup:", "Dossier de sauvegarde :"),
    ("Cartella in cui cercare i file", "Dossier dans lequel rechercher les fichiers"),
    ("Cartella radice corrente", "Dossier racine actuel"),
    ("Cartella superiore", "Dossier parent"),
    ("Centra", "Centrer"),
    ("Centra orizzontalmente", "Centrer horizontalement"),
    ("Centro", "Centre"),
    ("Cerca (es. 'arrow', 'euro', U+20AC)…", "Search (e.g. 'arrow', 'euro', U+20AC)…"),
    ("Cerca DOI", "Rechercher DOI"),
    ("Cerca PQ", "Recherche PQ"),
    ("Cerca anche nelle sottodirectory in modo ricorsivo", "Rechercher récursivement dans les sous-dossiers"),
    ("Cerca automaticamente mentre digiti (debounce 300 ms).
Disattiva per cercare solo con Invio / pulsante.", "Rechercher automatiquement en tapant (délai 300 ms).
Désactiver pour rechercher seulement avec Entrée / bouton."),
    ("Cerca azione...", "Search action..."),
    ("Cerca circolare", "Recherche circulaire"),
    ("Cerca comando…", "Search command…"),
    ("Cerca e Sostituisci nei documenti aperti", "Rechercher  Remplacer dans les documents ouverts"),
    ("Cerca e Sostituisci nella directory...", "Rechercher  Remplacer dans le dossier..."),
    ("Cerca file aperto… (>comando  :riga  @simbolo)", "Search open file… (>command  :line  @symbol)"),
    ("Cerca il testo in tutti i documenti aperti", "Rechercher le texte dans tous les documents ouverts"),
    ("Cerca in più file in una directory.
Specifica la directory base, un pattern glob opzionale e le opzioni.", "Rechercher dans plusieurs fichiers d'un répertoire."),
    ("Cerca in tutti i documenti aperti", "Rechercher dans tous les documents ouverts"),
    ("Cerca in tutti i file che corrispondono al pattern glob nella directory specificata.", "Rechercher dans tous les fichiers correspondants."),
    ("Cerca nei file", "Rechercher fichiers"),
    ("Cerca nel documento (Ctrl+F)", "Rechercher dans le document (Ctrl+F)"),
    ("Cerca precedente", "Rechercher le précédent"),
    ("Cerca ricorsivamente nelle sottodirectory.", "Rechercher récursivement dans les sous-dossiers."),
    ("Cerca solo nel testo attualmente selezionato nell'editor.", "Rechercher uniquement dans le texte sélectionné."),
    ("Cerca solo parole intere (es: \"il\" non trova \"filo\")", "Rechercher des mots entiers uniquement (ex : \"le\" ne trouvera pas \"les\")"),
    ("Cerca solo parole intere (word boundary).
Es: 'foo' non trova 'foobar' né 'barfoo', ma solo 'foo' come parola isolata.", "Rechercher uniquement les mots entiers (frontière de mot).
Ex. : 'foo' ne trouve ni 'foobar' ni 'barfoo', uniquement 'foo' comme mot isolé."),
    ("Cerca su Wikipedia…", "Rechercher sur Wikipédia…"),
    ("Cerca successivo", "Rechercher le suivant"),
    ("Cerca su…", "Rechercher sur…"),
    ("Cerca un argomento nel manuale…", "Rechercher un sujet dans le manuel…"),
    ("Cerca usando un'espressione regolare (regex Python)", "Rechercher avec une expression régulière (regexp Python)"),
    ("Cerca verso il basso (↓)", "Chercher vers le bas (↓)"),
    ("Cerca verso l'alto (↑)", "Chercher vers le haut (↑)"),
    ("Cerca...", "Rechercher..."),
    ("Cerca:", "Rechercher :"),
    ("Cerca: \"{query}\" — {total} occorrenz{suffix}  in {file_count} fil{file_suffix}", "Search: \"{query}\" — {total} occurrence{suffix}  in {file_count} file{file_suffix}"),
    ("Cerca…", "Search…"),
    ("Chiave di citazione:", "Clé de citation :"),
    ("Chiave di riferimento:", "Clé de référence :"),
    ("Chiave label:", "Clé d'étiquette :"),
    ("Chiavi duplicate: {keys}", "Clés en double : {keys}"),
    ("Chiede all'AI di riscrivere il codice migliorando
leggibilità e struttura senza cambiare il comportamento.", "Demande à l'IA de réécrire le code en améliorant
la lisibilité et la structure sans changer le comportement."),
    ("Chiedi all'AI", "Demander à l'IA"),
    ("Chiedi sul file corrente", "Demander sur le fichier actuel"),
    ("Chiedi sulla selezione", "Demander sur la sélection"),
    ("Chiudere tutti i {count} file aperti?", "Fermer les {count} fichiers ouverts ?"),
    ("Chiudi", "Fermer"),
    ("Chiudi (Esc)", "Fermer (Échap)"),
    ("Chiudi gli altri", "Fermer les autres"),
    ("Chiudi il tab", "Fermer l'onglet"),
    ("Chiudi pannello", "Fermer le panneau"),
    ("Chiudi split view", "Fermer la vue divisée"),
    ("Chiudi tutto", "Fermer tout"),
    ("ChkTeX automatico al salvataggio", "ChkTeX automatique à l'enregistrement"),
    ("ChkTeX non disponibile: installa chktex per il linting automatico.", "ChkTeX n'est pas disponible : installez chktex pour le linting automatique."),
    ("ChkTeX: nessun avviso", "ChkTeX : aucun avertissement"),
    ("ChkTeX: {count} avvisi ({errors} errori)", "ChkTeX : {count} avertissements ({errors} erreurs)"),
    ("Ci sono modifiche non salvate al profilo corrente. Chiudere senza salvare?", "Il y a des modifications non enregistrées dans le profil actuel. Fermer sans enregistrer?"),
    ("Cifra testo selezionato…", "Chiffrer le texte sélectionné…"),
    ("Cifra/Decifra", "Chiffrer/Déchiffrer"),
    ("Cifratura", "Chiffrement"),
    ("Cifratura AES-256-GCM, ChaCha20-Poly1305, AES-256/128-CBC, 3DES, DES, XOR e Caesar cipher sul testo selezionato.", "Chiffrement AES-256-GCM, ChaCha20-Poly1305, AES-256/128-CBC, 3DES, DES, XOR et chiffre de César sur le texte sélectionné."),
    ("Cirillico", "Cyrillic"),
    ("Cita / Bib", "Citer / Bib"),
    ("Citazione", "Citation"),
    ("Clona documento", "Cloner le document"),
    ("Codice generato", "Code généré"),
    ("Codice inline", "Code en ligne"),
    ("Codice sorgente su GitHub", "Code source sur GitHub"),
    ("Codifica", "Encodage"),
    ("Codifica impostata a {encoding}.", "Encodage défini sur {encoding}."),
    ("Codifica predefinita", "Encodage par défaut"),
    ("Colonna (0 = disabilitata):", "Colonne (0 = désactivée) :"),
    ("Colonna:", "Colonne :"),
    ("Colonne", "Colonnes"),
    ("Colonne:", "Colonnes :"),
    ("Column editor…", "Éditeur de colonnes…"),
    ("Comando", "Commande"),
    ("Comando custom:", "Commande personnalisée :"),
    ("Comando da eseguire (es. make test, npm run build, pytest)", "Commande à exécuter (ex. make test, npm run build, pytest)"),
    ("Comando personalizzato. {DIR} viene sostituito con la cartella del file corrente.
Esempio: xterm -e 'cd {DIR}; exec zsh'", "Commande personnalisée. {DIR} est remplacé par le dossier du fichier courant.
Exemple : xterm -e 'cd {DIR}; exec zsh'"),
    ("Commenta riga(e)", "Commenter la/les ligne(s)"),
    ("Commenta/Decommenta riga", "Commenter/Décommenter"),
    ("Commenti di revisione (changes)", "Commentaires de révision (changes)"),
    ("Compila", "Compiler"),
    ("Compila LaTeX nell'anteprima", "Compiler LaTeX dans l'aperçu"),
    ("Compila al salvataggio", "Compiler à la sauvegarde"),
    ("Compila durante la modifica", "Compiler pendant la saisie"),
    ("Compila e mostra", "Générer et afficher"),
    ("Compila quando cambiano file del progetto", "Compiler lorsque les fichiers du projet changent"),
    ("Compila/Esegui", "Compilation/Exécution"),
    ("Compilazione", "Génération"),
    ("Compilazione LaTeX non riuscita:
{message}", "Échec de la compilation LaTeX :
{message}"),
    ("Compilazione completata, ma il PDF non è stato trovato.", "Compilation terminée, mais le PDF est introuvable."),
    ("Completato con successo ({seconds}s).", "Terminé avec succès ({seconds}s)."),
    ("Comprimi tutto", "Tout réduire"),
    ("Conferma chiusura di più file", "Confirmer la fermeture de plusieurs fichiers"),
    ("Conferma eliminazione", "Confirm deletion"),
    ("Conferma sostituzione globale", "Confirmer tout remplacer"),
    ("Conferma sostituzione in tutti i file", "Confirmer remplacer dans tous les fichiers"),
    ("Configurazione profilo", "Configuration du profil"),
    ("Confronta con file salvato", "Comparer avec le fichier enregistré"),
    ("Confronta differenze", "Comparer les modifications"),
    ("Confronta due testi con evidenziazione delle differenze e merge interattivo.", "Compare deux textes avec mise en évidence des différences et fusion interactive."),
    ("Confronta e unisci…", "Comparer et fusionner…"),
    ("Confronta file...", "Comparer les fichiers..."),
    ("Connessione a {host}…", "Connexion à {host}…"),
    ("Connessioni salvate", "Connexions enregistrées"),
    ("Connessioni salvate…", "Connexions enregistrées…"),
    ("Connetti", "Connecter"),
    ("Conta le celle con valore numerico
Es: =COUNT(A1:A50)", "Count cells with numeric value
Ex: =COUNT(A1:A50)"),
    ("Conta righe", "Compter les lignes"),
    ("Conteggio", "Nombre"),
    ("Conteggio parole", "Nombre de mots"),
    ("Contesto", "Contexte"),
    ("Controlla aggiornamenti all'avvio", "Vérifier les mises à jour au démarrage"),
    ("Controlla aggiornamenti...", "Vérifier les mises à jour..."),
    ("Controlla chiavi duplicate", "Vérifier les clés en double"),
    ("Controllo Ortografico", "Vérification Orthographique"),
    ("Controllo ortografico attivato", "Correcteur orthographique activé"),
    ("Controllo ortografico completato.", "Vérification orthographique terminée."),
    ("Controllo ortografico disattivato", "Correcteur orthographique désactivé"),
    ("Controllo ortografico: {count} errori rimanenti.", "Orthographe : {count} erreurs restantes."),
    ("Converte il foglio in tabella Markdown", "Convert sheet to Markdown table"),
    ("Converti automaticamente virgolette in tipografiche (“”), -- in — e ... in …", "Convertir automatiquement les guillemets en typographiques («»), -- en — et ... en …"),
    ("Converti automaticamente virgolette in tipografiche, trattini doppi in em dash e tre punti in ellissi", "Convertit automatiquement les guillemets, tirets en tiret cadratin et points en points de suspension"),
    ("Converti in tabella", "Convertir en tableau"),
    ("Converti spazi in tab", "Convertir les espaces en tabulations"),
    ("Converti tab in spazi", "Convertir les tabulations en espaces"),
    ("Converti testo", "Convertir le texte"),
    ("Converti testo…", "Convertir le texte…"),
    ("Convertitore numeri", "Convertisseur de nombres"),
    ("Convertitore numeri...", "Convertisseur de nombres..."),
    ("Copia", "Copier"),
    ("Copia a Destra ⮕", "Copy to Right ⮕"),
    ("Copia nome", "Copier le nom"),
    ("Copia nome file", "Copier le nom du fichier"),
    ("Copia nome tabella", "Copier le nom de la table"),
    ("Copia pattern", "Copier le motif"),
    ("Copia percorso", "Copier le chemin"),
    ("Copia percorso file", "Copier le chemin du fichier"),
    ("Correggi bug", "Corriger bug"),
    ("Corsivo", "Italique"),
    ("Costo stimato per 1 milione di token in input e output.
Il costo effettivo dipende dalla lunghezza della conversazione.", "Coût estimé par million de tokens en entrée et en sortie.
Le coût réel dépend de la longueur de la conversation."),
    ("Crea backup al salvataggio (.bak)", "Créer une sauvegarde lors de l'enregistrement (.bak)"),
    ("Crea backup prima del salvataggio", "Créer une sauvegarde avant d'enregistrer"),
    ("Crea grafico", "Créer un graphique"),
    ("Crea periodicamente copie di backup con timestamp nella cartella specificata.
Le copie vengono nominate con data e ora per poter tornare a versioni precedenti.", "Crée périodiquement des copies de sauvegarde horodatées dans le dossier spécifié.
Les copies sont nommées avec la date et l'heure pour revenir à des versions antérieures."),
    ("Crea prima un gruppo con il pulsante '+Gruppo'.", "First create a group with the '+Group' button."),
    ("Crea un grafico dalla selezione corrente", "Create a chart from the current selection"),
    ("Creato:", "Créé:"),
    ("Creazione fallita:
{error}", "Création du dossier échouée :
{error}"),
    ("Creazione file fallita:
{error}", "Création du fichier échouée :
{error}"),
    ("Cronologia", "Historique"),
    ("Cronologia appunti", "Historique du presse-papier"),
    ("Cronologia appunti: mantiene gli ultimi 50 testi copiati con anteprima, ricerca e incolla rapido nell'editor.", "Historique du presse-papier : conserve les 50 derniers textes copiés avec aperçu, recherche et collage rapide."),
    ("Cronologia della conversazione con l'AI.", "Historique de la conversation avec l'IA."),
    ("Da quale tema:", "From which theme:"),
    ("Data", "Date"),
    ("Database", "Base de données"),
    ("Database:", "Base de données :"),
    ("Decifra testo selezionato…", "Déchiffrer le texte sélectionné…"),
    ("Decifratura", "Déchiffrement"),
    ("Decifratura fallita:
{error}

Verifica password e algoritmo.", "Déchiffrement échoué:
{error}

Vérifiez le mot de passe et l'algorithme."),
    ("Decimale", "Décimal"),
    ("Decimale:", "Décimal:"),
    ("Decommenta riga(e)", "Décommenter la/les ligne(s)"),
    ("Destra", "Droite"),
    ("Destra:", "Droite:"),
    ("Dettagli connessione", "Détails de la connexion"),
    ("Deviazione standard", "Écart-type"),
    ("Diacritici", "Diacritics"),
    ("Diagnostica", "Diagnostics"),
    ("Didascalia (opzionale)", "Légende (optionnelle)"),
    ("Didascalia breve (per il sommario figure)", "Légende courte (pour la liste des figures)"),
    ("Didascalia:", "Légende :"),
    ("Differenze trovate: {n}", "Différences trouvées: {n}"),
    ("Dimensione", "Taille"),
    ("Dimensione font", "Taille de police"),
    ("Dimensione tab", "Taille de la tabulation"),
    ("Dimensione tab:", "Taille tab :"),
    ("Dimensione testo", "Taille du texte"),
    ("Diminuisci indentazione", "Diminuer l'indentation"),
    ("Directory base da cui partire con la ricerca.
Usa il pulsante … per sfogliare.", "Répertoire de base pour la recherche."),
    ("Directory di lavoro", "Dossier de travail"),
    ("Directory padre", "Répertoire parent"),
    ("Directory remota:", "Répertoire distant :"),
    ("Directory:", "Répertoire :"),
    ("Disabilita", "Désactiver"),
    ("Disabilitata", "Désactivée"),
    ("Disconnesso", "Déconnecté"),
    ("Disconnetti", "Déconnecter"),
    ("Disinstalla", "Désinstaller"),
    ("Distingui maiuscole/minuscole", "Respecter la casse"),
    ("Dividi l'editor trascinando i file sui bordi", "Diviser l'éditeur en glissant les fichiers sur les bords"),
    ("Dividi vista (sinistra/destra)", "Diviser la vue (Gauche/Droite)"),
    ("Dividi vista (sopra/sotto)", "Diviser la vue (Haut/Bas)"),
    ("Dizionari API per linguaggio", "Dictionnaires API par langage"),
    ("Documento", "Document"),
    ("Documento / Riga", "Document / Ligne"),
    ("Dominio/Workgroup:", "Domaine/Groupe de travail :"),
    ("Doppio clic per incollare nell'editor", "Double-clic pour coller dans l'éditeur"),
    ("Doppio clic su una cella per modificarla: verrà generato e applicato un UPDATE.", "Double-cliquez sur une cellule pour la modifier : un UPDATE sera généré et appliqué."),
    ("Download Jodit fallito:
{exc}

Controlla la connessione internet.", "Échec du téléchargement de Jodit :
{exc}

Vérifiez votre connexion internet."),
    ("Download editor Jodit in corso…", "Téléchargement de l'éditeur Jodit…"),
    ("Download fallito:
{error}", "Téléchargement échoué :
{error}"),
    ("Download {path}…", "Téléchargement {path}…"),
    ("Driver mancante", "Pilote manquant"),
    ("Ebraico", "Hebrew"),
    ("Editor", "Éditeur"),
    ("Editor Rich Text", "Éditeur de texte enrichi"),
    ("Editor scorciatoie...", "Éditeur de raccourcis clavier..."),
    ("Editor tema non disponibile in questa versione.", "L'éditeur de thème n'est pas disponible dans cette version."),
    ("Editor tiling", "Éditeur en tuiles"),
    ("Elenco dei comandi...", "Liste des commandes..."),
    ("Elenco {path}…", "Liste {path}…"),
    ("Elimina", "Supprimer"),
    ("Elimina colonna", "Supprimer la colonne"),
    ("Elimina i file ausiliari del progetto corrente", "Supprime les fichiers auxiliaires du projet actuel"),
    ("Elimina le righe selezionate", "Delete selected rows"),
    ("Elimina profilo", "Supprimer le profil"),
    ("Elimina riga", "Supprimer la ligne"),
    ("Elimina sessione", "Supprimer la session"),
    ("Eliminare definitivamente \"{name}\"?", "Supprimer définitivement \"{name}\" ?"),
    ("Eliminare la connessione \"{name}\"?", "Supprimer la connexion \"{name}\" ?"),
    ("Eliminare la sessione '{name}'?", "Supprimer la session '{name}'?"),
    ("Eliminare {kind} '{name}'?
L'operazione non è reversibile.", "Delete {kind} '{name}'?
This operation cannot be undone."),
    ("Eliminare «{name}» dal server?", "Supprimer «{name}» du serveur ?"),
    ("Eliminazione fallita:
{error}", "Suppression échouée :
{error}"),
    ("Emoji comuni", "Common emoji"),
    ("Emoji viso/persone", "Face/people emoji"),
    ("Encoding e fine riga", "Encodage et fin de ligne"),
    ("Encoding predefinito:", "Encodage par défaut :"),
    ("Entità", "Entity"),
    ("Errore", "Erreur"),
    ("Errore caricamento foglio", "Sheet load error"),
    ("Errore caricamento plugin \"{name}\":
{error}", "Erreur lors du chargement de l'extension \"{name}\" :
{error}"),
    ("Errore cifratura", "Erreur de chiffrement"),
    ("Errore connessione", "Erreur de connexion"),
    ("Errore decifratura", "Erreur de déchiffrement"),
    ("Errore di connessione:
{error}", "Erreur de connexion :
{error}"),
    ("Errore di lettura: {error}", "Erreur de lecture : {error}"),
    ("Errore download", "Erreur de téléchargement"),
    ("Errore export", "Erreur d'export"),
    ("Errore lettura directory", "Erreur de lecture du répertoire"),
    ("Errore nel salvare {path}: {error}", "Erreur lors de l'enregistrement de {path} : {error}"),
    ("Errore precedente", "Erreur précédente"),
    ("Errore salvataggio", "Save error"),
    ("Errore sincronizzazione: {error}", "Erreur de synchronisation : {error}"),
    ("Errore sostituzione: {error}", "Erreur de remplacement: {error}"),
    ("Errore successivo", "Erreur suivante"),
    ("Errore:", "Erreur :"),
    ("Errori", "Erreurs"),
    ("Errori di compilazione", "Erreurs de compilation"),
    ("Errori rimanenti: {count}", "Erreurs restantes : {count}"),
    ("Errori unificati (LSP + Build)", "Erreurs unifiées (LSP + Build)"),
    ("Es. «Mostra i 10 clienti con più ordini nell'ultimo mese»", "E.g. «Show the 10 customers with most orders in the last month»"),
    ("Esadecimale", "Hexadécimal"),
    ("Esadecimale:", "Hexadécimal:"),
    ("Esci", "Quitter"),
    ("Esci senza distrazioni", "Quitter sans distraction"),
    ("Esecuzione…", "Exécution…"),
    ("Esegue automaticamente makeindex, makeglossaries e nomencl durante Build", "Exécuter automatiquement makeindex, makeglossaries et nomencl pendant la compilation"),
    ("Esegui", "Exécuter"),
    ("Esegui (F5)", "Exécuter (F5)"),
    ("Esegui automaticamente i tool ausiliari LaTeX", "Exécuter automatiquement les outils auxiliaires LaTeX"),
    ("Esegui automaticamente il build al salvataggio del file", "Exécuter automatiquement la commande de build lors de la sauvegarde d'un fichier"),
    ("Esegui il build LaTeX dopo una breve pausa nella digitazione", "Lancer la compilation LaTeX après une courte pause pendant la saisie"),
    ("Esegui macro", "Exécuter la macro"),
    ("Esegui macro N volte", "Exécuter la macro N fois"),
    ("Esegui macro N volte...", "Exécuter la macro N fois..."),
    ("Esegui prima una ricerca.", "Effectuez d'abord une recherche."),
    ("Esegui una ricerca nel documento aperto nell'editor corrente.
I risultati trovati vengono elencati nell'albero qui sotto.
Puoi scegliere la modalità: testo normale, espressione regolare (.*) o SQL LIKE (%LIKE%).
Premere Invio o il pulsante 'Cerca' per avviare la ricerca.", "Recherche dans le document actuellement ouvert dans l'éditeur.
Les résultats sont listés dans l'arbre ci-dessous.
Choisissez le mode : texte brut, expression régulière (.*) ou SQL LIKE (%LIKE%).
Appuyez sur Entrée ou sur le bouton 'Rechercher' pour lancer."),
    ("Esporta PDF", "Exporter en PDF"),
    ("Esporta anteprima come HTML...", "Exporter l'aperçu en HTML..."),
    ("Esporta come HTML", "Exporter en HTML"),
    ("Esporta come PDF", "Export as PDF"),
    ("Esporta come PDF Formattato", "Exporter en PDF formaté"),
    ("Esporta come…", "Exporter comme…"),
    ("Esporta il foglio corrente come PDF", "Export current sheet as PDF"),
    ("Esporta risultati", "Exporter les résultats"),
    ("Esporta tabella…", "Exporter la table…"),
    ("Esporta tema JSON...", "Exporter le thème en JSON..."),
    ("Esportate {n} righe", "{n} lignes exportées"),
    ("Esportazione PDF fallita.", "Échec de l'exportation PDF."),
    ("Esportazione come testo semplice, la formattazione andrà persa. Continuare?", "Export en texte brut, la mise en forme sera perdue. Continuer ?"),
    ("Esportazione completata: {path}", "Exportation terminée : {path}"),
    ("Espressione regolare", "Expression régulière"),
    ("Espressione regolare (Python re):
  .       qualsiasi carattere
  \\d      cifra  |  \\w  parola  |  \\s  spazio
  *       0 o più  |  +  1 o più  |  ?  0 o 1
  ^       inizio riga  |  $  fine riga
  [abc]   classe caratteri  |  [^abc]  negazione
  (...)   gruppo  |  (?:...)  gruppo non catturante
  \\1      riferimento al gruppo 1
  a|b     alternativa (a oppure b)
  \\b      confine di parola

Nel campo Sostituisci: \\1 \\2 ... per i gruppi catturati", "Expression régulière (Python re) :
  .       n'importe quel caractère
  \\d      chiffre  |  \\w  mot  |  \\s  espace
  *       0 ou plus  |  +  1 ou plus  |  ?  0 ou 1
  ^       début de ligne  |  $  fin de ligne
  [abc]   classe de caractères  |  [^abc]  négation
  (...)   groupe  |  (?:...)  groupe non-capturant
  \\1      référence arrière au groupe 1
  a|b     alternance (a ou b)
  \\b      limite de mot

Dans le champ Remplacer : \\1 \\2 ... pour les groupes capturés"),
    ("Espressione regolare non valida:
{error}", "Expression régulière invalide :
{error}"),
    ("Espressione regolare per catturare errori dall'output del compilatore. Usa gruppi di cattura: il primo gruppo () deve essere il percorso del file, il secondo il numero di riga. Es: File \"([^\"]+)\", line (\\d+)", "Expression régulière pour capturer les erreurs du compilateur. Groupes de capture: premier groupe () = chemin fichier, second = numéro de ligne. Ex.: File \"([^\"]+)\", line (\\d+)"),
    ("Estendi a coprire due colonne (figure*)", "Étendre sur deux colonnes (figure*)"),
    ("Estensioni file:", "Extensions de fichier:"),
    ("Etichetta (\\label):", "Étiquette (\\label) :"),
    ("Evidenzia in {color} (Ctrl+{num})", "Surligner en {color} (Ctrl+{num})"),
    ("Evidenzia tutte le occorrenze nel documento", "Surligner toutes les occurrences dans le document"),
    ("Evidenziazione automatica parola", "Surlignage automatique du mot"),
    ("F5 = esegui  |  Ctrl+Enter = esegui selezione", "F5 = exécuter  |  Ctrl+Entrée = exécuter la sélection"),
    ("Fallito", "Échoué"),
    ("Famiglia:", "Famille :"),
    ("Ferma", "Arrêter"),
    ("Ferma registrazione", "Arrêter l'enregistrement"),
    ("File / Riga", "Fichier / Ligne"),
    ("File B (Destra / Modificato)", "File B (Right / Modified)"),
    ("File BibTeX formattato.", "Fichier BibTeX formaté."),
    ("File BibTeX ordinato.", "Fichier BibTeX trié."),
    ("File Browser", "Navigateur de fichiers"),
    ("File immagine:", "Fichier image :"),
    ("File non trovato: {path}", "Fichier introuvable : {path}"),
    ("File recenti", "Fichiers récents"),
    ("File ricaricato dal disco.", "Fichier rechargé depuis le disque."),
    ("Filtra chiavi…", "Filtrer les clés…"),
    ("Filtra funzioni…", "Filtrer les fonctions…"),
    ("Filtra live i risultati già presenti nell'albero, senza eseguire una nuova ricerca.
È un filtro secondario: mostra solo le righe che corrispondono al testo inserito.
Support modalità grep (AND/NOT), regexp Python e SQL LIKE.", "Filtre en direct les résultats déjà affichés dans l'arbre, sans lancer une nouvelle recherche.
C'est un filtre secondaire : affiche uniquement les lignes correspondant au texte saisi.
Supporté : grep (AND/NOT), regexp Python et SQL LIKE."),
    ("Filtra usando espressione regolare (regex)", "Filtrer avec une expression régulière (regex)"),
    ("Filtra:", "Filtrer:"),
    ("Filtra…", "Filter…"),
    ("Filtro file (es: *.py;*.txt). Separa più pattern con punto e virgola.", "Filtre de fichiers (ex : *.py;*.txt). Séparez plusieurs modèles par un point-virgule."),
    ("Filtro file:", "Filtre de fichiers :"),
    ("Filtro rapido sui risultati già trovati (live, mentre digiti).

Modalità grep (default):
  Parole separate da spazio = AND (tutte devono essere presenti)
  -parola o !parola = NOT (esclude le righe con quella parola)
  Es: 'error -warning' → righe con 'error' ma senza 'warning'
  Es: 'foo bar' → righe che contengono sia 'foo' che 'bar'

Modalità .* (regexp Python):
  Usa espressioni regolari Python standard
  Es: '^def ' trova righe che iniziano con 'def '

Modalità %LIKE% (SQL LIKE):
  % = qualsiasi sequenza, _ = un carattere
  Es: '%Error%' trova tutto ciò che contiene 'Error'", "Filtre rapide sur les résultats déjà trouvés (en direct, pendant la saisie).

Mode grep (défaut) :
  Mots séparés par des espaces = AND (tous doivent être présents)
  -mot ou !mot = NOT (exclut les lignes avec ce mot)
  Ex. : 'error -warning' → lignes avec 'error' mais sans 'warning'
  Ex. : 'foo bar' → lignes contenant à la fois 'foo' et 'bar'

Mode .* (regexp Python) :
  Utilise les expressions régulières Python standard
  Ex. : '^def ' trouve les lignes commençant par 'def '

Mode %LIKE% (SQL LIKE) :
  % = toute séquence, _ = un caractère
  Ex. : '%Error%' trouve tout ce qui contient 'Error'"),
    ("Fine", "End"),
    ("Fine ambiente", "Fin d'environnement"),
    ("Fine riga", "Fin de ligne"),
    ("Fine riga predefinita", "Fin de ligne par défaut"),
    ("Fine riga predefinita:", "Fin de ligne par défaut :"),
    ("Finestre", "Fenêtres"),
    ("Fissa", "Épingler"),
    ("Fissa questo file per mantenerlo nella lista dei file recenti", "Épingler ce fichier pour le garder dans la liste des fichiers récents"),
    ("Focus paragrafo", "Focus paragraphe"),
    ("Focus paragrafo corrente (attenua il resto)", "Focus paragraphe (atténuer le reste)"),
    ("Foglio di calcolo", "Feuille de calcul"),
    ("Font", "Police"),
    ("Formato", "Format"),
    ("Formato:", "Format:"),
    ("Formatta", "Formater"),
    ("Formatta Testo", "Formater le Texte"),
    ("Formatta documento", "Formater le document"),
    ("Formatta documento (LSP)", "Formater le document (LSP)"),
    ("Formatta file .bib", "Formater le fichier .bib"),
    ("Formatta selezione", "Formater la sélection"),
    ("Formula LaTeX:", "Formule LaTeX :"),
    ("Formula matematica", "Formule mathématique"),
    ("Forza questo profilo come attivo per il file corrente,
indipendentemente dall'estensione.", "Forcer ce profil comme actif pour le fichier courant,
indépendamment de son extension."),
    ("Frasi per paragrafo:", "Phrases par paragraphe:"),
    ("Frecce", "Flèches"),
    ("Frequenza parole...", "Fréquence des mots..."),
    ("Function List", "Liste des fonctions"),
    ("Genera", "Générer"),
    ("Genera DROP TABLE", "Générer DROP TABLE"),
    ("Genera INSERT", "Générer INSERT"),
    ("Genera PDF", "Générer PDF"),
    ("Genera chiave", "Générer la clé"),
    ("Genera chiave da autore + anno (es. Einstein1905)", "Générer la clé à partir de auteur + année (ex. Einstein1905)"),
    ("Genera codice formula", "Générer le code de la formule"),
    ("Genera codice tabella", "Générer le code du tableau"),
    ("Genera testo segnaposto (Lorem Ipsum)…", "Insérer un texte de remplacement (Lorem Ipsum)…"),
    ("Genera una docstring professionale (parametri, return,
esempi) per la funzione o classe selezionata.", "Génère une docstring professionnelle (paramètres, retour,
exemples) pour la fonction ou classe sélectionnée."),
    ("Generatore testo segnaposto", "Générateur de texte fictif"),
    ("Generazione…", "Génération…"),
    ("Gestione driver", "Gestionnaire de pilotes"),
    ("Gestione driver…", "Gestion des pilotes…"),
    ("Gestione plugin...", "Gestionnaire d'extensions..."),
    ("Gestione progetti", "Gestionnaire de projets"),
    ("Gestione sessioni", "Gestionnaire de sessions"),
    ("Gestione sessioni...", "Gestionnaire de sessions..."),
    ("Git Blame inline (autore per riga)", "Git Blame Inline (auteur par ligne)"),
    ("Giù", "Bas"),
    ("Giù:", "Bas:"),
    ("Grassetto", "Gras"),
    ("Greco e Copto", "Greek and Coptic"),
    ("Hex MAIUSC:", "Hex UPPER:"),
    ("Hex minusc:", "Hex lower:"),
    ("Host:", "Hôte :"),
    ("I buffer sono identici.", "Les tampons sont identiques."),
    ("I risultati appariranno qui dopo l'esecuzione della query.", "Les résultats apparaîtront ici après l'exécution de la requête."),
    ("IPA / Fonetica", "IPA / Phonetics"),
    ("Ignora", "Ignorer"),
    ("Ignora maiuscole (i)", "Ignorer la casse (i)"),
    ("Il PDF sembra vuoto o non creato:
{path}", "PDF seems empty or not created:
{path}"),
    ("Il cambio lingua sarà applicato al riavvio dell'applicazione.", "Le changement de langue sera appliqué après le redémarrage de l'application."),
    ("Il cestino non è disponibile. L'elemento selezionato sarà eliminato definitivamente.", "La corbeille n'est pas disponible. L'élément sélectionné sera supprimé définitivement."),
    ("Il documento non è stato modificato.", "Le document n'a pas été modifié."),
    ("Il file \"{name}\" ha modifiche non salvate.
Salvare prima di chiudere?", "Le fichier \"{name}\" contient des modifications non enregistrées.
Enregistrer avant de fermer ?"),
    ("Il file \"{name}\" è stato eliminato dal disco. Cosa vuoi fare?", "Le fichier \"{name}\" a été supprimé du disque. Que souhaitez-vous faire ?"),
    ("Il file \"{name}\" è stato modificato da un altro programma. Cosa vuoi fare?", "Le fichier \"{name}\" a été modifié par un autre programme. Que voulez-vous faire?"),
    ("Il file \"{name}\" è stato modificato esternamente.
Ricaricare?", "Le fichier \"{name}\" a été modifié de manière externe.
Le recharger ?"),
    ("Il file '{name}' esiste già.", "File '{name}' already exists."),
    ("Il file PDF sembra vuoto o non è stato creato:
{path}", "Le fichier PDF semble vide ou n'a pas été créé :
{path}"),
    ("Il file contiene {count} fogli.
Scegli il foglio da aprire:", "Le fichier contient {count} feuilles.
Choisissez la feuille à ouvrir :"),
    ("Il file corrente non è stato aperto tramite FTP Browser.", "Le fichier actuel n'a pas été ouvert via le Navigateur FTP."),
    ("Il file non è ancora salvato localmente.", "Le fichier n'a pas encore été enregistré localement."),
    ("Il file è in modalità sola lettura.", "Le fichier est en mode lecture seule."),
    ("Il foglio '{name}' ha modifiche non salvate.
Salvare prima di chiudere?", "Sheet '{name}' has unsaved changes.
Save before closing?"),
    ("Il formatter ha segnalato un errore:

{err}", "Le formateur a signalé une erreur :

{err}"),
    ("Il profilo «{name}» è built-in e non può essere eliminato.", "Profile «{name}» is built-in and cannot be deleted."),
    ("Il progetto ha modifiche non salvate. Salvare?", "The project has unsaved changes. Save?"),
    ("Immagine", "Image"),
    ("Immagini (*.png *.jpg *.jpeg *.gif *.svg *.webp);;Tutti i file (*)", "Images (*.png *.jpg *.jpeg *.gif *.svg *.webp);;Tous les fichiers (*)"),
    ("Immagini (*.png *.jpg *.jpeg *.pdf *.eps *.svg *.gif);;Tutti i file (*)", "Images (*.png *.jpg *.jpeg *.pdf *.eps *.svg *.gif);;Tous les fichiers (*)"),
    ("Immagini PNG (*.png);;JPEG (*.jpg *.jpeg);;Tutti i file (*)", "Images PNG (*.png);;JPEG (*.jpg *.jpeg);;Tous les fichiers (*)"),
    ("Importa", "Importer"),
    ("Importa colori", "Importer les couleurs"),
    ("Importa colori da...", "Importer les couleurs de..."),
    ("Importa tema JSON...", "Importer un thème JSON..."),
    ("Importa: {name}", "Import: {name}"),
    ("Impossibile aprire il file:
{error}", "Impossible d'ouvrir le fichier :
{error}"),
    ("Impossibile aprire il file:
{err}", "Impossible d'ouvrir le fichier :
{err}"),
    ("Impossibile aprire il progetto:
{error}", "Cannot open project:
{error}"),
    ("Impossibile aprire il terminale: {error}", "Impossible d'ouvrir le terminal : {error}"),
    ("Impossibile avviare i giochi:", "Impossible de lancer les jeux :"),
    ("Impossibile caricare la sessione '{name}'.", "Impossible de charger la session '{name}'."),
    ("Impossibile controllare gli aggiornamenti al momento.
Verifica la tua connessione o riprova più tardi.

Dettaglio: {error}", "Impossible de vérifier les mises à jour pour le moment.
Veuillez vérifier votre connexion ou réessayer plus tard.

Détails : {error}"),
    ("Impossibile esportare il tema.", "Impossible d'exporter le thème."),
    ("Impossibile importare il tema.", "Impossible d'importer le thème."),
    ("Impossibile leggere il file:
{path}

Errore: {error}", "Impossible de lire le fichier :
{path}

Erreur : {error}"),
    ("Impossibile montare la share:

{error}

Suggerimenti:
• Linux: sudo apt install cifs-utils
• Verifica host, share, credenziali e firewall (porta 445)", "Impossible de monter le partage :

{error}

Conseils :
• Linux : sudo apt install cifs-utils
• Vérifiez l'hôte, le partage, les identifiants et le pare-feu (port 445)"),
    ("Impossibile ricaricare: {error}", "Impossible de recharger : {error}"),
    ("Impossibile rilevare la codifica del file. Verrà usato UTF-8.", "Impossible de détecter l'encodage du fichier. UTF-8 sera utilisé."),
    ("Impossibile salvare il file:
{path}

Errore: {error}", "Impossible d'enregistrer le fichier :
{path}

Erreur : {error}"),
    ("Impossibile salvare l'immagine in: {path}", "Impossible d'enregistrer l'image vers : {path}"),
    ("Impossibile salvare la sessione.", "Impossible d'enregistrer la session."),
    ("Impossibile salvare:
{error}", "Cannot save:
{error}"),
    ("Impossibile spostare la sezione.", "Impossible de déplacer la section."),
    ("Imposta cartella di confronto", "Set comparison folder"),
    ("Imposta codifica", "Définir l'encodage"),
    ("Imposta come attivo", "Définir comme actif"),
    ("Imposta come cartella radice", "Set as root folder"),
    ("Imposta fine riga", "Définir la fin de ligne"),
    ("Imposta tipo di file", "Définir le type de fichier"),
    ("Impostazioni Ricerca Web", "Paramètres de recherche Web"),
    ("Impostazioni Ricerca Web…", "Paramètres de recherche Web…"),
    ("Impostazioni pagina", "Mise en page"),
    ("Includi file e directory nascosti (che iniziano con .).", "Inclure les fichiers et dossiers cachés."),
    ("Includi riga di intestazione", "Inclure la ligne d'en-tête"),
    ("Incolla", "Coller"),
    ("Incolla immagine in LaTeX…", "Coller l'image en LaTeX…"),
    ("Incolla qui il testo su cui testare la regex...", "Paste here the text to test the regex against..."),
    ("Indentazione", "Indentation"),
    ("Indentazione automatica", "Indentation automatique"),
    ("Indentazione intelligente", "Indentation intelligente"),
    ("Indietro", "Vers le haut"),
    ("Informazioni di sistema", "Informations système"),
    ("Informazioni su NotePadPQ...", "À propos de NotePadPQ..."),
    ("Informazioni su Qt...", "À propos de Qt..."),
    ("Ingrandisci", "Zoom avant"),
    ("Inizio", "Start"),
    ("Inizio ambiente", "Début d'environnement"),
    ("Input:", "Entrée:"),
    ("Inserire il nome della share SMB.", "Veuillez saisir le nom du partage SMB."),
    ("Inserire l'host.", "Veuillez saisir l'hôte."),
    ("Inserire una password.", "Veuillez entrer un mot de passe."),
    ("Inserisce l'intero file aperto come contesto nel campo di input,
poi sposta il cursore alla fine così puoi scrivere la domanda.

Usa questo pulsante quando vuoi chiedere qualcosa sul file corrente,
ad esempio: «Spiega questa funzione» o «Ci sono bug qui?»", "Insère l'intégralité du fichier ouvert comme contexte dans le champ de saisie,
puis déplace le curseur à la fin pour que vous puissiez écrire votre question.

Utilisez ce bouton lorsque vous voulez poser une question sur le fichier courant,
par exemple : «Explique cette fonction» ou «Y a-t-il des bugs ici ?»"),
    ("Inserisce solo il testo selezionato nell'editor come contesto.
Se non c'è nulla di selezionato, usa tutto il file.

Seleziona una funzione o un blocco, poi clicca qui
e scrivi la domanda specifica su quel frammento.", "Insère uniquement le texte sélectionné dans l'éditeur comme contexte.
Si rien n'est sélectionné, utilise tout le fichier.

Sélectionnez une fonction ou un bloc, puis cliquez ici
et écrivez la question spécifique sur ce fragment."),
    ("Inserisci", "Insérer"),
    ("Inserisci \\bibliography{…}", "Insert \\bibliography{…}"),
    ("Inserisci colonna a destra", "Insérer une colonne à droite"),
    ("Inserisci colonna a sinistra", "Insérer une colonne à gauche"),
    ("Inserisci colore:", "Saisir une couleur:"),
    ("Inserisci data/ora", "Insérer la date/l'heure"),
    ("Inserisci file…", "Insert file…"),
    ("Inserisci funzione…
Mostra l'elenco delle funzioni disponibili", "Insert function…
Shows the list of available functions"),
    ("Inserisci il testo da cercare nel documento aperto nell'editor corrente.

In modalità TEXT la ricerca è intelligente (AND/NOT):
  jira prob        → righe con ENTRAMBE le parole (AND)
  jira -prob       → righe con 'jira' ma NON 'prob' (-parola o !parola = NOT)
  java error null  → righe con tutte e 3 le parole

Nota: usa .* per cercare letterali come '-v' o '!important'

Altre modalità (menu a discesa):
• .* — espressione regolare Python (es: \\bfoo\\b, [A-Z]+, foo.*bar)
• %LIKE% — sintassi SQL LIKE (% = qualsiasi sequenza, _ = un carattere; es: %foo%)

Opzioni:
• Aa — distingue maiuscole/minuscole
• \\b — solo parole intere

Premere Invio o il pulsante 'Cerca' per avviare.", "Saisissez le texte à rechercher dans le document actuellement ouvert.

En mode TEXT la recherche est intelligente (AND/NOT) :
  jira prob        → lignes avec LES DEUX mots (AND)
  jira -prob       → lignes avec 'jira' mais PAS 'prob' (-mot ou !mot = NOT)
  java error null  → lignes contenant les 3 mots

Note : utilisez .* pour chercher des littéraux comme '-v' ou '!important'

Autres modes (menu déroulant) :
• .* — expression régulière Python (ex. : \\bfoo\\b, [A-Z]+, foo.*bar)
• %LIKE% — syntaxe SQL LIKE (% = toute séquence, _ = un caractère)

Options :
• Aa — sensible à la casse
• \\b — mots entiers seulement

Appuyez sur Entrée ou 'Rechercher' pour lancer."),
    ("Inserisci il testo sostitutivo nel campo qui sopra.", "Entrez le texte de remplacement dans le champ ci-dessus."),
    ("Inserisci immagine", "Insérer une image"),
    ("Inserisci in un ambiente figure", "Insérer dans un environnement figure"),
    ("Inserisci nel documento", "Insérer dans le document"),
    ("Inserisci nell'editor", "Insérer dans l'éditeur"),
    ("Inserisci nome e URL. Usa {query} come segnaposto per la parola cercata.
Esempio: https://example.com/search?q={query}", "Entrez le nom et l'URL. Utilisez {query} comme espace réservé pour le mot recherché.
Exemple: https://example.com/search?q={query}"),
    ("Inserisci numeri incrementali", "Insérer des nombres incrémentaux"),
    ("Inserisci prima un percorso di directory.", "Entrez d'abord un chemin de répertoire."),
    ("Inserisci riferimento all'etichetta precedente", "Insérer référence à l'étiquette précédente"),
    ("Inserisci riferimento all'etichetta successiva", "Insérer référence à l'étiquette suivante"),
    ("Inserisci riga sopra", "Insérer une ligne au-dessus"),
    ("Inserisci riga sotto", "Insérer une ligne en dessous"),
    ("Inserisci un DOI (es. 10.1000/xyz) per caricare
automaticamente i dati bibliografici da Crossref.", "Saisir un DOI (ex. 10.1000/xyz) pour récupérer
les données bibliographiques de Crossref."),
    ("Inserisci un nome per la connessione.", "Enter a name for the connection."),
    ("Inserisci un numero di riga", "Saisir un numéro de ligne"),
    ("Inserisci wikilink Markdown", "Insérer un wikilink Markdown"),
    ("Inserisci/aggiorna indice Markdown", "Insérer/mettre à jour la table des matières Markdown"),
    ("Inserisci/includi File", "Insérer/inclure un fichier"),
    ("Installa", "Installer"),
    ("Installa driver selezionato", "Installer le pilote sélectionné"),
    ("Installa htmldocx o python-docx per salvare in DOCX:
pip install htmldocx", "Installez htmldocx ou python-docx pour enregistrer en DOCX :
pip install htmldocx"),
    ("Intera pagina", "Page entière"),
    ("Intero documento", "Document entier"),
    ("Interrompi", "Arrêter"),
    ("Interrotto", "Interrompu"),
    ("Interrotto dall'utente.", "Arrêté par l'utilisateur."),
    ("Interruzione riga", "Insérer un saut de ligne"),
    ("Intervallo in minuti tra un backup automatico e il successivo.
Valori bassi aumentano la protezione ma producono più file.", "Intervalle en minutes entre les sauvegardes automatiques.
Des valeurs faibles augmentent la protection mais génèrent plus de fichiers."),
    ("Intervallo:", "Intervalle :"),
    ("Intestazione", "Titre"),
    ("Intestazione (header)", "En-tête"),
    ("Intestazione 1", "Titre 1"),
    ("Intestazione 2", "Titre 2"),
    ("Intestazione 3", "Titre 3"),
    ("Invia all'AI", "Envoyer à l'IA"),
    ("Invia il codice selezionato (o il file) con la richiesta
di spiegarlo in modo chiaro e dettagliato.", "Envoie le code sélectionné (ou le fichier) avec la demande
de l'expliquer clairement et en détail."),
    ("Invia il log di compilazione all'AI per analisi", "Envoyer le journal de compilation à l'IA pour analyse"),
    ("Invia il messaggio all'AI e attendi la risposta.
Scorciatoia: Ctrl+Invio dal campo di input.", "Envoyer le message à l'IA et attendre la réponse.
Raccourci : Ctrl+Entrée depuis le champ de saisie."),
    ("Istruzione:", "Instruction :"),
    ("Italiano", "Français"),
    ("Jodit non disponibile. Usa Plugin → Editor Rich Text → Scarica dipendenze.", "Jodit non disponible. Plugin → Éditeur de texte enrichi → Télécharger les dépendances."),
    ("Jodit scaricato con successo.", "Jodit téléchargé avec succès."),
    ("Jodit è già disponibile.", "Jodit est déjà disponible."),
    ("L  —  sinistra adattiva  [tabulary]", "L  —  gauche adaptatif  [tabulary]"),
    ("L'UPDATE avrebbe modificato {n} righe (atteso 1); annullato.", "L'UPDATE aurait modifié {n} lignes (1 attendue) ; annulé."),
    ("L'apertura di file .doc, .docx e .odt potrebbe non preservare tutta la formattazione originale.
Tabelle complesse, stili, immagini e altre strutture potrebbero essere alterate o perdute.
Lo stesso vale per il salvataggio.", "L'ouverture de fichiers .doc, .docx et .odt peut ne pas conserver toute la mise en forme originale.
Les tableaux complexes, les styles, les images et d'autres structures peuvent être modifiés ou perdus.
Il en va de même lors de l'enregistrement."),
    ("LSP (Language Server Protocol, se installato)", "LSP (Protocole de serveur de langage, si installé)"),
    ("La cartella '{name}' esiste già.", "Folder '{name}' already exists."),
    ("La ricerca distingue maiuscole e minuscole (es: \"Ciao\" ≠ \"ciao\")", "Recherche sensible à la casse (ex : \"Bonjour\" ≠ \"bonjour\")"),
    ("La ricerca nei documenti aperti distingue maiuscole e minuscole", "Recherche sensible à la casse dans tous les documents ouverts"),
    ("La ricerca nei file distingue maiuscole e minuscole", "Recherche sensible à la casse dans les fichiers"),
    ("La selezione non è stata modificata.", "La sélection n'a pas été modifiée."),
    ("La share  \\\\{host}\\{share}  non risulta montata.

Vuoi montarla ora con le credenziali del profilo?
  Utente: {domain}\\{user}
  Host:   {host}", "Le partage  \\\\{host}\\{share}  n'est pas monté.

Voulez-vous le monter maintenant avec les identifiants du profil ?
  Utilisateur : {domain}\\{user}
  Hôte : {host}"),
    ("La share è già accessibile in:
{path}

Puoi aprire i file direttamente da quel percorso.", "Le partage est déjà accessible à :
{path}

Vous pouvez ouvrir les fichiers directement depuis cet emplacement."),
    ("LaTeX — elementi visibili", "LaTeX — éléments visibles"),
    ("Larghezza indentazione", "Largeur de l'indentation"),
    ("Larghezza pagina", "Largeur de page"),
    ("Larghezza tab:", "Largeur de la tabulation :"),
    ("Larghezza:", "Largeur :"),
    ("Latino base", "Basic Latin"),
    ("Latino esteso-A", "Latin Extended-A"),
    ("Latino esteso-B", "Latin Extended-B"),
    ("Lente di ingrandimento: clicca per attivare, passa il mouse sul PDF per zoommare sui dettagli. Clicca di nuovo o premi un tasto per disattivare.", "Loupe : cliquer pour activer, survoler le PDF pour zoomer."),
    ("Licenza EUPL 1.2", "Licence EUPL 1.2"),
    ("Limita la ricerca al testo selezionato", "Limiter la recherche au texte sélectionné"),
    ("Linea orizzontale", "Règle horizontale"),
    ("Linea separatrice sopra il piè di pagina", "Ligne de séparation au-dessus du pied de page"),
    ("Linea separatrice sotto l'intestazione", "Ligne de séparation sous l'en-tête"),
    ("Lingua", "Langue"),
    ("Lingua cambiata. Riavviare per applicare tutte le modifiche.", "Langue modifiée. Redémarrez pour appliquer tous les changements."),
    ("Lingua del dizionario", "Langue du dictionnaire"),
    ("Lingua dizionario", "Langue du dictionnaire"),
    ("Lingua impostata a {lang}.", "Langue définie sur {lang}."),
    ("Lingua interfaccia", "Langue de l'interface"),
    ("Lingua:", "Langue :"),
    ("Linguaggio non riconosciuto o nessun formatter disponibile per questo file.", "Langue non reconnue ou aucun formateur disponible pour ce fichier."),
    ("Link", "Lien"),
    ("Lista attività", "Liste de tâches"),
    ("Lista degli include", "Include List"),
    ("Lista delle funzioni", "Liste des fonctions"),
    ("Lista numerata", "Liste numérotée"),
    ("Lista puntata", "Liste à puces"),
    ("Log", "Journal"),
    ("Log troncato per la visualizzazione — verrà inviato intero all'AI", "Journal tronqué pour l'affichage — le journal complet sera envoyé à l'IA"),
    ("MAIUSCOLO", "MAJUSCULES"),
    ("Macro salvata in \"{name}\".", "Macro enregistrée sous \"{name}\"."),
    ("Maiuscole/minuscole", "Respecter la casse"),
    ("Mantieni aperto", "Garder ouvert"),
    ("Mantieni i file .synctex.gz durante la pulizia", "Conserver les fichiers .synctex.gz lors du nettoyage"),
    ("Mantieni il file .synctex.gz", "Conserver le fichier .synctex.gz"),
    ("Mantieni proporzioni (altezza automatica)", "Conserver les proportions (hauteur automatique)"),
    ("Mantieni righe uniche", "Conserver les lignes uniques"),
    ("Manuale", "Manuel"),
    ("Manuale non trovato.", "Manuel introuvable."),
    ("Mappa del documento", "Carte du document"),
    ("Margine code folding", "Marge de pliage"),
    ("Margine piega", "Marge de pliage"),
    ("Massimo", "Maximum"),
    ("Match e gruppi", "Correspondances et groupes"),
    ("Matematica inline  $…$", "Maths en ligne  $…$"),
    ("Media", "Moyenne"),
    ("Media aritmetica dei valori
Es: =AVERAGE(B1:B5)", "Arithmetic mean of values
Ex: =AVERAGE(B1:B5)"),
    ("Media: {val}", "Mean: {val}"),
    ("Mediana", "Médiane"),
    ("Messaggio", "Message"),
    ("Minimap", "Minicarte"),
    ("Minimap — clic per navigare", "Minimap — cliquer pour naviguer"),
    ("Minimap: anteprima hover", "Minimap: aperçu au survol"),
    ("Minimappa", "Minicarte"),
    ("Minimo", "Minimum"),
    ("Moda", "Mode"),
    ("Modalità", "Mode"),
    ("Modalità Draft: compilazione LaTeX più veloce con output PDF. Disabilita protrusione/espansione microtype, spaziatura sloppy, immagini placeholder.", "Mode brouillon : vérification rapide de la syntaxe sans sortie PDF."),
    ("Modalità dattilografo (riga centrata)", "Mode machine à écrire (ligne centrée)"),
    ("Modalità del filtro sui risultati:
• grep — AND/NOT con parole separate da spazio (-parola = NOT)
• .* — espressione regolare Python
• %LIKE% — sintassi SQL LIKE (% = qualsiasi sequenza, _ = un carattere)", "Mode de filtre pour les résultats :
• grep — AND/NOT avec des mots séparés par des espaces (-mot = NOT)
• .* — expression régulière Python
• %LIKE% — syntaxe SQL LIKE (% = toute séquence, _ = un caractère)"),
    ("Modalità di ricerca nel documento:
• text — ricerca intelligente multi-parola:
   spazio = AND (tutte le parole devono essere presenti)
   -parola o !parola = NOT (la parola NON deve essere presente)
   Es: 'jira prob' → righe con jira E prob
   Es: 'jira -prob' → righe con jira ma NON prob
   (usa .* per cercare letterali come '-v' o '!important')
• .* — espressione regolare Python
   Es: \\bdef\\s+\\w+ trova tutte le definizioni di funzione
• %LIKE% — sintassi SQL LIKE
   % = qualsiasi sequenza di caratteri
   _ = esattamente un carattere
   Es: %Error% trova tutto ciò che contiene 'Error'", "Mode de recherche dans le document :
• text — recherche multi-mots intelligente :
   espace = AND (tous les mots doivent être présents)
   -mot ou !mot = NOT (le mot NE doit PAS être présent)
   Ex. : 'jira prob' → lignes avec jira ET prob
   Ex. : 'jira -prob' → lignes avec jira mais PAS prob
   (utilisez .* pour les littéraux comme '-v' ou '!important')
• .* — expression régulière Python
   Ex. : \\bdef\\s+\\w+ trouve toutes les définitions de fonctions
• %LIKE% — syntaxe SQL LIKE
   % = toute séquence de caractères
   _ = exactement un caractère
   Ex. : %Error% trouve tout ce qui contient 'Error'"),
    ("Modalità inline edit: dopo l'invio, la risposta AI
sostituisce automaticamente la selezione corrente nell'editor
(o l'intero file se non c'è nulla di selezionato).

Se la risposta contiene un unico blocco codice, viene estratto automaticamente.", "Mode édition inline : après l'envoi, la réponse IA
remplace automatiquement la sélection actuelle dans l'éditeur
(ou le fichier entier si rien n'est sélectionné).

Si la réponse contient exactement un bloc de code, il est extrait automatiquement."),
    ("Modalità scrittura (senza distrazioni)", "Mode focus (sans distraction)"),
    ("Modalità testo semplice", "Mode texte brut"),
    ("Modello da usare per la risposta.
I modelli più grandi (Opus, GPT-4o) sono più capaci ma più lenti e costosi.
I modelli flash/mini sono più veloci ed economici per compiti semplici.", "Modèle à utiliser pour la réponse.
Les grands modèles (Opus, GPT-4o) sont plus performants mais plus lents et coûteux.
Les modèles flash/mini sont plus rapides et économiques pour les tâches simples."),
    ("Modello:", "Modèle :"),
    ("Modifica non applicata:
{error}", "Modification non appliquée :
{error}"),
    ("Modifica profilo", "Modifier le profil"),
    ("Modifica tabelle", "Modifier les tableaux"),
    ("Modifica tema...", "Modifier le thème..."),
    ("Modificato:", "Modifié:"),
    ("Modifiche Git a margine (gutter)", "Modifications Git en marge (gutter)"),
    ("Modifiche non salvate", "Modifications non enregistrées"),
    ("Mostra backlink Markdown", "Afficher les liens retour Markdown"),
    ("Mostra diagnostici", "Afficher les diagnostics"),
    ("Mostra fine riga", "Afficher les fins de ligne"),
    ("Mostra le diagnostiche LSP insieme agli errori di build", "Afficher les diagnostics LSP avec les erreurs de build"),
    ("Mostra modifiche Git a margine", "Afficher les modifications Git dans la marge"),
    ("Mostra password", "Afficher le mot de passe"),
    ("Mostra riferimenti", "Trouver les références"),
    ("Mostra spazi e tab", "Afficher les espaces"),
    ("Mostra spazi/tab", "Afficher les espaces"),
    ("Mostra struttura", "Afficher la structure"),
    ("Mostra/Nascondi anteprima", "Afficher/Masquer l'aperçu"),
    ("Mostra/nascondi chiave", "Afficher/masquer la clé"),
    ("Mostra/nascondi hyperlink nel PDF (🔗 attivo = link evidenziati in blu)", "Afficher/masquer les hyperliens dans le PDF (🔗 actif = liens surlignés en bleu)"),
    ("Mostra/nascondi hyperlink nel documento", "Afficher/masquer les hyperliens dans le document"),
    ("Mostra/nascondi pannello miniature e segnalibri", "Afficher/masquer le panneau miniatures et signets"),
    ("Motori integrati", "Moteurs intégrés"),
    ("Motori personalizzati", "Moteurs personnalisés"),
    ("Mount {host}/{share}…", "Montage {host}/{share}…"),
    ("Multi-cursore", "Multi-curseur"),
    ("Multiriga (m)", "Multiligne (m)"),
    ("Nascosti", "Cachés"),
    ("Navigatore FTP/SFTP/SMB", "Navigateur FTP/SFTP/SMB"),
    ("Nella selezione", "Dans la sélection"),
    ("Nessun dato", "Aucune donnée"),
    ("Nessun dato numerico nella selezione", "No numeric data in selection"),
    ("Nessun delimitatore matematico sotto il cursore.", "Aucun délimiteur mathématique sous le curseur."),
    ("Nessun editor", "Aucun éditeur"),
    ("Nessun editor aperto", "No editor open"),
    ("Nessun errore di compilazione.", "Aucune erreur de compilation."),
    ("Nessun file ausiliario da eliminare.", "Aucun fichier auxiliaire à supprimer."),
    ("Nessun file corrisponde in {path} con glob '{glob}'.", "Aucun fichier trouvé dans {path} avec le glob '{glob}'."),
    ("Nessun foglio trovato", "No sheet found"),
    ("Nessun include trovato", "No includes found"),
    ("Nessun numero trovato", "Aucun nombre trouvé"),
    ("Nessun problema rilevato", "Aucun problème détecté"),
    ("Nessun riferimento trovato.", "Aucune référence trouvée."),
    ("Nessun risultato", "Aucun résultat"),
    ("Nessun risultato da esportare. Esegui prima una query che restituisca delle righe.", "Aucun résultat à exporter. Exécutez d'abord une requête qui renvoie des lignes."),
    ("Nessun risultato per \"{query}\" in {path}.", "Aucun résultat pour \"{query}\" dans {path}."),
    ("Nessun risultato per \"{query}\" nel documento corrente.", "Aucun résultat pour \"{query}\" dans le document actuel."),
    ("Nessun risultato per il file corrente. Esegui prima una ricerca.", "Aucun résultat pour le fichier actuel."),
    ("Nessun risultato per «{query}»", "Aucun résultat pour « {query} »"),
    ("Nessun risultato trovato per \"{query}\".", "Aucun résultat trouvé pour \"{query}\"."),
    ("Nessun risultato trovato.", "Aucun résultat trouvé."),
    ("Nessun risultato.", "Aucun résultat."),
    ("Nessun terminale supportato trovato.", "Aucun terminal compatible trouvé."),
    ("Nessun terminale supportato trovato.
Configurane uno in Preferenze → Build.", "Aucun terminal compatible trouvé.
Veuillez en configurer un dans Préférences → Build."),
    ("Nessuna anteprima disponibile per questo tipo di file.", "Aucun aperçu disponible pour ce type de fichier."),
    ("Nessuna cartella", "No folder set"),
    ("Nessuna cartella FTP aperta nel browser.", "Aucun dossier FTP ouvert dans le navigateur."),
    ("Nessuna chiave duplicata.", "Aucune clé en double."),
    ("Nessuna connessione FTP attiva.", "Aucune connexion FTP active."),
    ("Nessuna corrispondenza — avvia prima la ricerca", "Aucune correspondance — lancez d'abord la recherche"),
    ("Nessuna estensione file, impossibile rilevare il linguaggio.", "Pas d'extension de fichier, impossible de détecter le langage."),
    ("Nessuna funzione trovata", "Aucune fonction trouvée"),
    ("Nessuna macro registrata.", "Aucune macro enregistrée."),
    ("Nessuna modifica necessaria.", "Aucune modification nécessaire."),
    ("Nessuna parentesi corrispondente trovata.", "Aucune parenthèse correspondante trouvée."),
    ("Nessuna ricerca effettuata.", "Aucune recherche effectuée."),
    ("Nessuno", "Aucun"),
    ("No", "Non"),
    ("Nome", "Nom"),
    ("Nome HTML/CSS:", "HTML/CSS name:"),
    ("Nome ambiente:", "Nom de l'environnement :"),
    ("Nome connessione:", "Nom de la connexion :"),
    ("Nome del file:", "File name:"),
    ("Nome del gruppo:", "Group name:"),
    ("Nome del progetto:", "Project name:"),
    ("Nome della cartella:", "Folder name:"),
    ("Nome file", "Nom du fichier"),
    ("Nome file .bib (senza estensione):", "Nom du fichier .bib (sans extension) :"),
    ("Nome file | Data | Pagina", "Nom du fichier | Date | Page"),
    ("Nome file:", "Nom du fichier :"),
    ("Nome macro:", "Nom de la macro :"),
    ("Nome profilo", "Nom du profil"),
    ("Nome sessione:", "Nom de la session:"),
    ("Nome:", "Nom :"),
    ("Non connesso", "Non connecté"),
    ("Non connesso.", "Non connecté."),
    ("Non inclusi dalla cartella", "Not included from folder"),
    ("Non mostrare più questo avviso", "Ne plus afficher cet avertissement"),
    ("Non salvare", "Ignorer"),
    ("Nota a piè di pagina  \\footnote{}", "Note de bas de page  \\footnote{}"),
    ("NotePadPQ {version}
Editor di testo avanzato per Linux, FreeBSD e Windows.

Basato su PyQt6 + QScintilla.", "NotePadPQ {version}
Éditeur de texte avancé pour Linux, FreeBSD et Windows.

Basé sur PyQt6 + QScintilla."),
    ("NotePadPQ è aggiornato.", "NotePadPQ est à jour."),
    ("Numeri di riga", "Numéros de ligne"),
    ("Numero di caratteri della stringa
Es: =LEN(A1)", "Number of characters in string
Ex: =LEN(A1)"),
    ("Numero di colonne", "Nombre de colonnes"),
    ("Numero di righe", "Nombre de lignes"),
    ("Numero di righe entro cui il cursore non provoca uno scorrimento automatico in modalità dattilografo.", "Nombre de lignes autour du centre dans lesquelles le curseur ne déclenche pas de défilement automatique en mode machine à écrire."),
    ("Numero di ripetizioni:", "Nombre de répétitions :"),
    ("Numero massimo:", "Nombre maximum :"),
    ("Numero pagina", "Numéro de page"),
    ("Nuova cartella…", "Nouveau dossier…"),
    ("Nuova connessione", "Nouvelle connexion"),
    ("Nuova connessione…", "Nouvelle connexion…"),
    ("Nuova finestra", "Nouvelle fenêtre"),
    ("Nuova scorciatoia:", "New shortcut:"),
    ("Nuova voce", "Nouvelle entrée"),
    ("Nuovo", "Nouveau"),
    ("Nuovo da modello", "Nouveau depuis un modèle"),
    ("Nuovo documento", "Nouveau document"),
    ("Nuovo file…", "Nouveau fichier…"),
    ("Nuovo profilo", "Nouveau profil"),
    ("Nuovo progetto", "New project"),
    ("Nuovo tema", "Nouveau thème"),
    ("OVR", "RFP"),
    ("Obiettivo di scrittura...", "Objectif d'écriture..."),
    ("Obiettivo in parole (0 = disabilitato):", "Objectif en mots (0 = désactivé) :"),
    ("Operatori matematici", "Opérateurs mathématiques"),
    ("Operazioni sulle righe", "Opérations sur les lignes"),
    ("Opzioni", "Options"),
    ("Opzioni aggiuntive", "Additional options"),
    ("Opzioni di stampa", "Options d'impression"),
    ("Opzioni immagine", "Options de l'image"),
    ("Opzioni numeri", "Number options"),
    ("Opzioni testo", "Text options"),
    ("Ora", "Heure"),
    ("Ordina A-Z / per riga", "Trier A-Z / par ligne"),
    ("Ordina casualmente", "Trier aléatoirement"),
    ("Ordina per anno (discendente)", "Trier par année (décroissant)"),
    ("Ordina per chiave", "Trier par clé"),
    ("Ordina per lunghezza (↑)", "Trier par longueur (↑)"),
    ("Ordina per lunghezza (↓)", "Trier par longueur (↓)"),
    ("Ordina righe crescente", "Trier les lignes (croissant)"),
    ("Ordina righe decrescente", "Trier les lignes (décroissant)"),
    ("Ordina righe...", "Trier les lignes..."),
    ("Ottale", "Octal"),
    ("Ottale:", "Octal:"),
    ("Ottimizza", "Optimiser"),
    ("Output", "Sortie"),
    ("Output compilazione", "Sortie de génération"),
    ("Output:", "Sortie:"),
    ("Override:", "Remplacer:"),
    ("PDF esportato con successo:
{path}", "PDF exporté avec succès :
{path}"),
    ("PDF esportato:
{path}", "PDF exported:
{path}"),
    ("Pacchetti AMS", "Paquets AMS"),
    ("Pagina corrente", "Page actuelle"),
    ("Pagina non trovata su Wikipedia", "Page introuvable sur Wikipédia"),
    ("Pagina precedente", "Page précédente"),
    ("Pagina precedente  [PgUp]", "Page précédente  [PgPréc]"),
    ("Pagina successiva", "Page suivante"),
    ("Pagina successiva  [PgDn]", "Page suivante  [PgSuiv]"),
    ("Pagina {page} di {pages}", "Page {page} sur {pages}"),
    ("Pandoc non trovato. Installa pandoc o mammoth per aprire questo formato.", "Pandoc introuvable. Installez pandoc ou mammoth pour ce format."),
    ("Pandoc non trovato. Installalo per abilitare la conversione documenti.", "Pandoc introuvable. Installez-le pour activer la conversion de documents."),
    ("Pannello anteprima", "Panneau d'aperçu"),
    ("Pannello compilazione e terminale", "Panneau compilation et terminal"),
    ("Pannello di Compilazione", "Afficher toujours le panneau de compilation"),
    ("Pannello di navigazione e trasferimento file FTP/SFTP; terminale SSH interattivo; helper mount SMB.", "Panneau de navigation et de transfert de fichiers FTP/SFTP ; terminal SSH interactif ; assistant de montage SMB."),
    ("Pannello dock con terminale integrato (xterm.js + shell).", "Panneau ancrable avec terminal intégré (xterm.js + shell)."),
    ("Pannello {n}", "Panneau {n}"),
    ("Paragrafi:", "Paragraphes:"),
    ("Parola intera", "Mot entier"),
    ("Parola non trovata nel dizionario", "Mot non trouvé dans le dictionnaire"),
    ("Parole da tutti i tab aperti", "Mots de tous les onglets ouverts"),
    ("Part", "Partie"),
    ("Part *", "Partie *"),
    ("Passa tra le schede aperte", "Basculer entre les onglets ouverts"),
    ("Pattern glob per filtrare i file (es. *.py, **/*.txt).
Vuoto = tutti i file.", "Motif glob pour filtrer les fichiers (ex. *.py, **/*.txt)."),
    ("Pattern visibili", "Motifs visibles"),
    ("Percorso a sinistra | Ora a destra", "Chemin à gauche | Heure à droite"),
    ("Percorso completo", "Chemin complet"),
    ("Percorso directory…", "Chemin du répertoire…"),
    ("Percorso immagine…", "Chemin de l'image…"),
    ("Percorso non trovato:
{path}", "Chemin introuvable :
{path}"),
    ("Personalizza barra degli strumenti…", "Personnaliser la barre d'outils…"),
    ("Personalizzato…", "Personnalisé…"),
    ("Piega tutto", "Tout plier"),
    ("Piega/Espandi", "Plier/Déplier"),
    ("Piè di pagina (footer)", "Pied de page"),
    ("Plugin \"{name}\" caricato.", "Extension \"{name}\" chargée."),
    ("Plugin \"{name}\" disabilitato.", "Extension \"{name}\" désactivée."),
    ("Porta:", "Port :"),
    ("Posiziona il cursore all'interno di una tabella", "Placez le curseur à l'intérieur d'un tableau"),
    ("Posizione", "Position"),
    ("Posizione didascalia:", "Position de la légende :"),
    ("Posizione:", "Position :"),
    ("Potrà essere ripristinato dal cestino.", "Il peut être restauré depuis la corbeille."),
    ("Precedente (Shift+F3)", "Précédent (Maj+F3)"),
    ("Predefinite", "Par défaut"),
    ("Preferenze", "Préférences"),
    ("Preferenze plugin...", "Préférences des extensions..."),
    ("Preferenze...", "Préférences..."),
    ("Premi Salva per applicarle.", "Press Save to apply."),
    ("Premi la combinazione di tasti...", "Press the key combination..."),
    ("Preset disponibili", "Préréglages disponibles"),
    ("Preset:", "Préréglage :"),
    ("Prima Lettera Maiuscola", "Casse De Titre"),
    ("Prima di ogni salvataggio crea una copia del file con estensione .bak nella stessa cartella.
Permette di recuperare la versione precedente in caso di errore.", "Crée une copie .bak du fichier dans le même dossier avant chaque enregistrement.
Permet de récupérer la version précédente en cas de problème."),
    ("Prima riga come intestazione", "Première ligne comme en-tête"),
    ("Prime N righe:", "Premières N lignes :"),
    ("Primi n caratteri da sinistra
Es: =LEFT(A1,3)", "First n characters from left
Ex: =LEFT(A1,3)"),
    ("Primo elemento", "Premier élément"),
    ("Primo paragrafo classico", "Premier paragraphe classique"),
    ("Profili di compilazione...", "Profils de génération..."),
    ("Profili disponibili:", "Profils disponibles:"),
    ("Profilo automatico (da estensione file) o selezione manuale", "Profil automatique (selon l'extension du fichier) ou sélection manuelle"),
    ("Profilo built-in (non eliminabile)", "Profil intégré (non supprimable)"),
    ("Profilo connessione", "Profil de connexion"),
    ("Profilo selezionato automaticamente dal tipo di file.
Puoi sovrascriverlo con il combo a destra.", "Profil sélectionné automatiquement selon le type de fichier.
Vous pouvez le remplacer avec la liste déroulante à droite."),
    ("Profilo selezionato automaticamente in base all'estensione del file aperto", "Profil sélectionné automatiquement selon l'extension du fichier ouvert"),
    ("Profilo utente", "Profil utilisateur"),
    ("Profilo:", "Profil:"),
    ("Progetti", "Projets"),
    ("Progetti LaTeX multi-file: usa il parser di progetto", "Projets LaTeX multi-fichiers : utiliser l'analyseur du projet"),
    ("Promuovi sezione", "Promouvoir la section"),
    ("Pronto.", "Prêt."),
    ("Proprietà", "Propriétés"),
    ("Prossimo bookmark", "Signet suivant"),
    ("Protocollo:", "Protocole :"),
    ("Provider:", "Fournisseur :"),
    ("Pulisci", "Effacer"),
    ("Pulisci cronologia", "Effacer l'historique"),
    ("Pulisci e rilancia automaticamente se gli ausiliari LaTeX sono corrotti", "Nettoyer automatiquement les fichiers auxiliaires LaTeX obsolètes et réessayer"),
    ("Pulisci file ausiliari LaTeX dopo la compilazione", "Nettoyer les fichiers auxiliaires LaTeX après la compilation"),
    ("Pulisci file ausiliari LaTeX prima della compilazione", "Nettoyer les fichiers auxiliaires LaTeX avant la compilation"),
    ("Pulisci file ausiliari ora", "Nettoyer les fichiers auxiliaires maintenant"),
    ("Pulisci i file ausiliari dopo una compilazione riuscita", "Nettoyer les fichiers auxiliaires après compilation réussie"),
    ("Pulisci i file ausiliari prima della compilazione", "Nettoyer les fichiers auxiliaires avant la compilation"),
    ("Pulisci schermo", "Effacer l'écran"),
    ("Pulisci tutti i risultati", "Effacer tous les résultats"),
    ("Pulisci tutto", "Tout effacer"),
    ("Punteggiatura gen.", "General punctuation"),
    ("Punto e virgola  ;", "Point-virgule  ;"),
    ("Punto=tutto (s)", "Point = tout (s)"),
    ("PyQt6-WebEngine non è installato.
pip install PyQt6-WebEngine", "PyQt6-WebEngine n'est pas installé.
pip install PyQt6-WebEngine"),
    ("Quando attivo, l'Outline di un progetto con \\input/\\include usa il parser multi-file invece del preset regex. Disattivalo per tornare al comportamento precedente.", "Lorsqu'il est activé, le plan d'un projet avec \\input/\\include utilise l'analyseur multi-fichiers au lieu du preset regex. Désactivez-le pour revenir au comportement précédent."),
    ("Query eseguite di recente", "Requêtes récentes"),
    ("Questa azione richiede risultati da più file.
Usa 'Cerca nei file' prima.", "Cette action nécessite des résultats de plusieurs fichiers."),
    ("R  —  destra adattiva  [tabulary]", "R  —  droite adaptatif  [tabulary]"),
    ("RGB decimale:", "RGB decimal:"),
    ("Regex errori:", "Regex d'erreurs:"),
    ("Regex non valida: {error}", "Regex invalide : {error}"),
    ("Regex valida", "Regex valide"),
    ("Registra macro", "Enregistrer une macro"),
    ("Registrazione macro avviata.", "Enregistrement macro démarré."),
    ("Registrazione macro fermata.", "Enregistrement macro arrêté."),
    ("Registrazione macro in corso...", "Enregistrement de la macro en cours..."),
    ("Regola il livello di opacità della finestra Cerca", "Régler le niveau d'opacité de la fenêtre Rechercher"),
    ("Rendering diagrammi Mermaid (```mermaid)", "Rendu des diagrammes Mermaid (```mermaid)"),
    ("Rendi la finestra Cerca semi-trasparente per vedere il testo sotto (torna opaca quando ci passi sopra col mouse)", "Rendre la fenêtre Rechercher semi-transparente pour voir le texte en dessous (redevient opaque au survol de la souris)"),
    ("Reset azione", "Réinitialiser l'action"),
    ("Reset tutti", "Tout réinitialiser"),
    ("Review", "Revue de code"),
    ("Revisione Ortografica", "Révision Orthographique"),
    ("Revisione ortografica...", "Révision orthographique..."),
    ("Riavvia", "Redémarrer"),
    ("Riavvia la sessione terminale", "Redémarrer la session terminal"),
    ("Ricarica automaticamente i file modificati esternamente (senza chiedere)", "Recharger automatiquement les fichiers modifiés en externe (sans demander)"),
    ("Ricarica con codifica...", "Recharger avec encodage..."),
    ("Ricarica configurazione", "Recharger la configuration"),
    ("Ricarica dal disco", "Recharger depuis le disque"),
    ("Ricarica task dal progetto", "Recharger les tâches depuis le projet"),
    ("Ricerca Web", "Recherche Web"),
    ("Ricerca auto", "Recherche auto"),
    ("Ricerca con distinzione maiuscole/minuscole (case sensitive).
Quando attivo: 'Foo' e 'foo' sono trattati come parole diverse.", "Recherche sensible à la casse (case sensitive).
Lorsqu'actif : 'Foo' et 'foo' sont traités comme des mots différents."),
    ("Ricerca in corso...", "Recherche..."),
    ("Ricerca in {count} file…", "Recherche dans {count} fichiers…"),
    ("Ricerca incrementale", "Recherche incrémentale"),
    ("Ricerca intelligente", "Recherche intelligente"),
    ("Ricerca rapida...", "Recherche rapide..."),
    ("Ricerche recenti", "Recherches récentes"),
    ("Richiede che tutti i termini compaiano sulla stessa riga, anche se separati da altro testo.", "Tous les termes doivent apparaître sur la même ligne, même séparés par d'autres mots."),
    ("Ricompila quando un file incluso (.tex, .bib, immagini) cambia fuori dall'editor. Dopo la prima compilazione i file realmente letti da TeX vengono scoperti dal .fls. Il salvataggio del file attivo è escluso.", "Recompiler lorsqu'un fichier inclus (.tex, .bib, images) change hors de l'éditeur. Après la première compilation, les fichiers réellement lus par TeX sont découverts depuis le .fls. L'enregistrement du fichier actif est exclu."),
    ("Riconnessione a {host}…", "Reconnexion à {host}…"),
    ("Ricorsivo", "Récursif"),
    ("Riduci zoom (−25%)", "Réduire le zoom (−25%)"),
    ("Riferimenti", "Références"),
    ("Riferimenti LaTeX", "Références LaTeX"),
    ("Riferimenti LaTeX globali", "Références LaTeX globales"),
    ("Riferimenti incrociati", "Références croisées"),
    ("Riferimento sintassi", "Référence de syntaxe"),
    ("Riflusso righe/blocco", "Renvoyer à la ligne/bloc"),
    ("Riga 1, Col 1", "Ligne 1, Col 1"),
    ("Riga aggiornata", "Ligne mise à jour"),
    ("Riga guida verticale", "Ligne guide verticale"),
    ("Riga vuota (\\n\\n)", "Blank line (\\n\\n)"),
    ("Riga {line} fuori intervallo (1 – {max}).", "Ligne {line} hors limites (1 – {max})."),
    ("Riga {n}", "Ligne {n}"),
    ("Riga:", "Ligne :"),
    ("Righe", "Lignes"),
    ("Righe da esportare", "Lignes à exporter"),
    ("Righe:", "Lignes :"),
    ("Rimossi {n} file ausiliari.", "Supprimés {n} fichiers auxiliaires."),
    ("Rimpicciolisci", "Zoom arrière"),
    ("Rimuove automaticamente gli ausiliari .aux/.toc/.lot/.lof/.out corrotti e rilancia la compilazione una sola volta.", "Supprime automatiquement les fichiers .aux/.toc/.lot/.lof/.out corrompus et relance une fois la compilation."),
    ("Rimuove automaticamente spazi e tabulazioni superflue alla fine di ogni riga prima del salvataggio.
Raccomandato per mantenere il codice pulito e i diff leggibili.", "Supprime automatiquement les espaces et tabulations en fin de ligne avant l'enregistrement.
Recommandé pour un code propre et des diffs lisibles."),
    ("Rimuovi cartella", "Remove folder"),
    ("Rimuovi cursori extra", "Supprimer les curseurs supplémentaires"),
    ("Rimuovi dalla toolbar", "Remove from toolbar"),
    ("Rimuovi indicatori di errore", "Supprimer les indicateurs d'erreur"),
    ("Rimuovi marcatori", "Supprimer les marqueurs"),
    ("Rimuovi ogni N-esima riga (N):", "Supprimer chaque N-ième ligne (N):"),
    ("Rimuovi ogni N-esima riga...", "Supprimer chaque N-ième ligne..."),
    ("Rimuovi righe duplicate (in ordine)", "Supprimer les lignes en double (ordonnées)"),
    ("Rimuovi righe duplicate (ordinate)", "Supprimer les lignes en double (triées)"),
    ("Rimuovi righe solo spazi", "Supprimer les lignes d'espaces"),
    ("Rimuovi righe uniche", "Supprimer les lignes uniques"),
    ("Rimuovi righe vuote", "Supprimer les lignes vides"),
    ("Rimuovi selezionato", "Remove selected"),
    ("Rimuovi spazi finali", "Supprimer les espaces de fin"),
    ("Rimuovi spazi finali al salvataggio", "Supprimer les espaces de fin lors de l'enregistrement"),
    ("Rimuovi spazi in coda al salvataggio", "Supprimer les espaces de fin lors de l'enregistrement"),
    ("Rimuovi tutti i bookmark", "Effacer tous les signets"),
    ("Rimuovi tutti i mark", "Effacer toutes les marques"),
    ("Rinomina colonna", "Rename column"),
    ("Rinomina colonna…", "Rename column…"),
    ("Rinomina fallita:
{error}", "Renommage échoué :
{error}"),
    ("Rinomina simbolo", "Renommer le symbole"),
    ("Rinomina…", "Renommer…"),
    ("Riparte dall'inizio quando si raggiunge la fine del documento", "Revenir au début lorsque la fin du document est atteinte"),
    ("Ripeti", "Rétablir"),
    ("Ripristina come", "Restaurer sous"),
    ("Ripristina default", "Restaurer les valeurs par défaut"),
    ("Ripristina documenti non salvati all'avvio", "Restaurer les documents non enregistrés au démarrage"),
    ("Ripristina sessione all'avvio", "Restaurer la session au démarrage"),
    ("Ripristinare tutte le scorciatoie ai valori predefiniti?", "Réinitialiser tous les raccourcis aux valeurs par défaut?"),
    ("Risultati ricerca nei file", "Résultats de la recherche"),
    ("Risultato precedente", "Résultat précédent"),
    ("Risultato precedente  (Shift+F4)", "Résultat précédent  (Shift+F4)"),
    ("Risultato sostituzione:", "Résultat du remplacement:"),
    ("Risultato successivo", "Résultat suivant"),
    ("Risultato successivo  (F4)", "Résultat suivant  (F4)"),
    ("Risultato…", "Result…"),
    ("Ritardo aggiornamento (ms)", "Délai de mise à jour (ms)"),
    ("Ritardo aggiornamento:", "Délai de mise à jour :"),
    ("Rosso", "Rouge"),
    ("Ruota split view", "Faire pivoter la division"),
    ("SELECT * (tutto)", "SELECT * (tout)"),
    ("SMB — Errore mount", "SMB — Erreur de montage"),
    ("SMB — Mount share", "SMB — Monter le partage"),
    ("SOLA LETTURA", "LECTURE SEULE"),
    ("Salta", "Ignorer"),
    ("Salva", "Enregistrer"),
    ("Salva automaticamente ogni file modificato (già presente su disco) nel momento in cui l'applicazione perde il fuoco.
Non è necessario premere Ctrl+S per non perdere le modifiche.", "Enregistre automatiquement chaque fichier modifié (déjà sur le disque) lorsque l'application perd le focus.
Les modifications ne sont jamais perdues sans avoir à appuyer sur Ctrl+S."),
    ("Salva automaticamente prima di compilare", "Enregistrer automatiquement avant de générer"),
    ("Salva automaticamente quando la finestra perde il fuoco", "Enregistrer automatiquement quand la fenêtre perd le focus"),
    ("Salva come...", "Enregistrer sous..."),
    ("Salva come…", "Enregistrer sous…"),
    ("Salva foglio come…", "Save sheet as…"),
    ("Salva grafico", "Save chart"),
    ("Salva il foglio in un nuovo file scegliendo il formato", "Save the sheet to a new file choosing the format"),
    ("Salva il foglio sul disco (Ctrl+S)", "Save sheet to disk (Ctrl+S)"),
    ("Salva immagine clipboard", "Enregistrer l'image du presse-papier"),
    ("Salva macro...", "Enregistrer la macro..."),
    ("Salva prima il file per confrontarlo con la versione su disco.", "Enregistrez d'abord le fichier pour comparer avec la version disque."),
    ("Salva progetto", "Save project"),
    ("Salva sessione", "Enregistrer la session"),
    ("Salva subito una copia del file nella cartella backup quando viene aperto o salvato.
La copia viene aggiornata anche dal timer autobackup periodico.", "Enregistre immédiatement une copie du fichier dans le dossier de sauvegarde à l'ouverture ou à l'enregistrement.
La copie est également mise à jour par le minuteur de sauvegarde automatique périodique."),
    ("Salva tutto", "Enregistrer tout"),
    ("Salvataggio", "Enregistrement"),
    ("Salvataggio automatico nella cartella backup", "Enregistrement automatique dans le dossier de sauvegarde"),
    ("Salvataggio fallito:
{err}", "Échec de l'enregistrement :
{err}"),
    ("Sblocca", "Détacher"),
    ("Scarica dipendenze Jodit…", "Télécharger les dépendances Jodit…"),
    ("Scatole", "Boîtes"),
    ("Scegli cartella di confronto", "Choose comparison folder"),
    ("Scegli cartella...", "Choisir un dossier..."),
    ("Scegli colore", "Choisir une couleur"),
    ("Scegli colore…", "Choisir une couleur…"),
    ("Scegli il servizio AI da usare.
Ogni provider richiede una propria chiave API (tranne Ollama, che è locale).", "Choisir le service IA à utiliser.
Chaque fournisseur nécessite sa propre clé API (sauf Ollama, qui est local)."),
    ("Schede aperte", "Onglets ouverts"),
    ("Schermo intero", "Plein écran"),
    ("Scorciatoia", "Raccourci"),
    ("Scorciatoie", "Raccourcis"),
    ("Scrittura", "Écriture"),
    ("Scrivi BOM Unicode", "Écrire la nomenclature Unicode (BOM)"),
    ("Scroll continuo / Pagina singola — in modalità pagina singola la rotella del mouse cambia pagina", "Défilement continu / Page unique — en mode page unique, la molette change les pages"),
    ("Scroll continuo / Pagina singola — in modalità scroll continuo tutte le pagine sono visibili e SyncTeX funziona in entrambe le modalità", "Défilement continu / Page unique — en mode défilement continu toutes les pages sont visibles et SyncTeX fonctionne dans les deux modes"),
    ("Se attivo, i risultati della nuova ricerca vengono ACCODATI a quelli già presenti,
senza cancellare le ricerche precedenti.
Puoi così vedere la cronologia di tutte le ricerche fatte.
Clicca sul titolo di una ricerca precedente (riga in blu) per ripristinarne i parametri nei campi.", "Si actif, les nouveaux résultats de recherche sont AJOUTÉS aux existants,
sans effacer les recherches précédentes.
Vous pouvez ainsi voir l'historique de toutes les recherches effectuées.
Cliquez sur le titre d'une recherche précédente (ligne bleue) pour restaurer ses paramètres dans les champs."),
    ("Se cond è vera restituisce vero, altrimenti falso", "If cond is true returns true_val, otherwise false_val"),
    ("Se il file non termina con una riga vuota, la aggiunge automaticamente al salvataggio.
Richiesto da molti tool Unix e standard come POSIX.", "Ajoute une ligne vide à la fin si le fichier n'en a pas.
Exigé par de nombreux outils Unix et la norme POSIX."),
    ("Se un file aperto viene modificato da un altro programma, lo ricarica automaticamente senza chiedere conferma.
Attenzione: eventuali modifiche non salvate in NotePadPQ vengono perse.", "Si un fichier ouvert est modifié par un autre programme, le recharge automatiquement sans demander.
Attention : les modifications non enregistrées dans NotePadPQ seront perdues."),
    ("Secondo elemento", "Deuxième élément"),
    ("Segna o deseleziona l'attività sulla riga corrente.
Funziona su righe con - [ ] o - [x].", "Cocher ou décocher la tâche sur la ligne courante.
Fonctionne sur les lignes avec - [ ] ou - [x]."),
    ("Segna tutto", "Tout marquer"),
    ("Segna/desegna attività", "Basculer tâche"),
    ("Segnate {count} occorrenze.", "{count} occurrence(s) marquée(s)."),
    ("Segui il file (tail -f)", "Suivre le fichier (tail -f)"),
    ("Selettore colori...", "Sélecteur de couleurs..."),
    ("Selettore schede", "Sélecteur d'onglets"),
    ("Seleziona colore", "Sélectionner une couleur"),
    ("Seleziona directory", "Sélectionner un répertoire"),
    ("Seleziona directory di ricerca", "Sélectionner le répertoire"),
    ("Seleziona foglio", "Sélectionner une feuille"),
    ("Seleziona i preset da usare nella lista delle funzioni. I preset abilitati sostituiscono i parser integrati per quel linguaggio.", "Sélectionnez les préréglages à utiliser dans la liste des fonctions. Les préréglages activés remplacent les analyseurs intégrés pour ce langage."),
    ("Seleziona immagine", "Sélectionner une image"),
    ("Seleziona prima il testo da formattare.", "Veuillez d'abord sélectionner le texte à formater."),
    ("Seleziona prima un risultato nell'elenco.", "Sélectionnez d'abord un résultat dans la liste."),
    ("Seleziona prossima occorrenza", "Sélectionner l'occurrence suivante"),
    ("Seleziona tutte le occorrenze", "Sélectionner toutes les occurrences"),
    ("Seleziona tutto", "Sélectionner tout"),
    ("Seleziona un ambiente da inserire:", "Sélectionnez un environnement à insérer :"),
    ("Seleziona un profilo.", "Veuillez sélectionner un profil."),
    ("Seleziona uno o più file dal disco (non serve che siano aperti come tab)
e ne aggiunge il contenuto come contesto nel campo di input.", "Sélectionne un ou plusieurs fichiers depuis le disque (pas besoin qu'ils soient ouverts en onglets)
et ajoute leur contenu comme contexte dans le champ de saisie."),
    ("Selezione: {n} caratteri", "Sélection: {n} caractères"),
    ("Selezione: {rows}r × {cols}c ({cells} celle)", "Selection: {rows}r × {cols}c ({cells} cells)"),
    ("Separatore", "Séparateur"),
    ("Separatore di colonna", "Column delimiter"),
    ("Separatore:", "Séparateur:"),
    ("Server LSP non disponibile.", "Serveur LSP non disponible."),
    ("Sessioni salvate:", "Sessions enregistrées:"),
    ("Sezionamento", "Sectionnement"),
    ("Sezione", "Section"),
    ("Sezione *", "Section *"),
    ("Sfoglia directory", "Parcourir un répertoire"),
    ("Sfoglia e seleziona la cartella di ricerca", "Parcourir et sélectionner le dossier de recherche"),
    ("Sfoglia...", "Parcourir..."),
    ("Sfoglia…", "Parcourir…"),
    ("Share SMB:", "Partage SMB :"),
    ("Simboli folding", "Folding symbols"),
    ("Simboli letterali", "Letterlike symbols"),
    ("Simboli miscellanei", "Miscellaneous symbols"),
    ("Simboli rapidi:", "Symboles rapides :"),
    ("Simboli valuta", "Symboles monétaires"),
    ("Sincronizza cursore", "Synchroniser le curseur"),
    ("Sincronizza cursore tra pannelli", "Synchroniser le curseur entre les panneaux"),
    ("Sincronizza zoom tra pannelli", "Synchroniser le zoom entre les panneaux"),
    ("Sincronizzazione FTP fallita — controlla il pannello FTP", "Synchronisation FTP échouée — vérifier le panneau FTP"),
    ("Sincronizzazione cursore ↔ anteprima", "Synchronisation curseur ↔ aperçu"),
    ("Singola riga (\\n)", "Single line (\\n)"),
    ("Sinistra", "Gauche"),
    ("Sinistra:", "Gauche:"),
    ("Sistema", "Système"),
    ("Snippet per linguaggio", "Extraits de code (Snippets)"),
    ("Sola lettura", "Lecture seule"),
    ("Solo pagina", "Page uniquement"),
    ("Somma", "Somme"),
    ("Somma tutti i valori nel range
Es: =SUM(A1:A10)", "Sum all values in range
Ex: =SUM(A1:A10)"),
    ("Somma: {val}", "Sum: {val}"),
    ("Sopra", "Au-dessus"),
    ("Sostituire tutte le occorrenze di \"{query}\" in {count} file?

Verranno SCRITTI {count} file su disco.", "Remplacer toutes les occurrences de \"{query}\" dans {count} fichiers ?

{count} fichiers seront ÉCRITS sur le disque."),
    ("Sostituire {count} occorrenze di \"{query}\" in '{file}'?", "Remplacer {count} occurrences de \"{query}\" dans '{file}' ?"),
    ("Sostituisce \\hline con i comandi booktabs:
  riga 0 → \\toprule
  righe intermedie → \\midrule
  riga finale → \\bottomrule
Richiede \\usepackage{booktabs}", "Remplace \\hline par les commandes booktabs:
  ligne 0 → \\toprule
  lignes intermédiaires → \\midrule
  dernière ligne → \\bottomrule
Nécessite \\usepackage{booktabs}"),
    ("Sostituisce il contenuto dell'editor attivo con l'ultima risposta AI.
Se la risposta contiene un unico blocco codice, viene estratto automaticamente;
altrimenti viene usato il testo completo.

L'operazione è annullabile con Ctrl+Z.", "Remplace le contenu de l'éditeur actif par la dernière réponse IA.
Si la réponse contient exactement un bloc de code, il est extrait automatiquement ;
sinon le texte complet est utilisé.

L'opération peut être annulée avec Ctrl+Z."),
    ("Sostituisce il testo in tutti i documenti aperti", "Remplacer le texte dans tous les documents ouverts"),
    ("Sostituisce la prossima occorrenza trovata", "Remplacer la prochaine occurrence trouvée"),
    ("Sostituisce la query trovata nel risultato selezionato con il testo del campo qui sopra", "Remplace la requête trouvée dans le résultat sélectionné par le texte du champ ci-dessus"),
    ("Sostituisce le corrispondenze una alla volta, con conferma per ciascuna", "Remplacer les correspondances une par une, avec confirmation"),
    ("Sostituisce tutte le corrispondenze nei file su disco", "Remplacer toutes les correspondances dans les fichiers sur disque"),
    ("Sostituisce tutte le occorrenze della query nell'editor corrente con il testo del campo qui sopra", "Remplace toutes les occurrences de la requête dans l'éditeur actuel par le texte du champ ci-dessus"),
    ("Sostituisce tutte le occorrenze nel documento", "Remplacer toutes les occurrences dans le document"),
    ("Sostituisci", "Remplacer"),
    ("Sostituisci con", "Remplacer par"),
    ("Sostituisci con:", "Remplacer par :"),
    ("Sostituisci in tutti i documenti aperti", "Remplacer dans tous les documents ouverts"),
    ("Sostituisci in tutti i file", "Remplacer dans tous les fichiers"),
    ("Sostituisci nei file", "Remplacer dans les fichiers"),
    ("Sostituisci questa corrispondenza", "Remplacer cette correspondance"),
    ("Sostituisci selezionato", "Remplacer la sélection"),
    ("Sostituisci tutte le corrispondenze in questo file", "Remplacer toutes les correspondances dans ce fichier"),
    ("Sostituisci tutte le occorrenze in TUTTI i file dei risultati.
ATTENZIONE: scrive i file su disco.", "Remplacer dans TOUS les fichiers des résultats.
ATTENTION : écrit les fichiers sur le disque."),
    ("Sostituisci tutti", "Tout remplacer"),
    ("Sostituisci tutto", "Remplacer tout"),
    ("Sostituisci uno per uno", "Remplacer un par un"),
    ("Sostituisci...", "Remplacer..."),
    ("Sostituite {count} occorrenze in {n_files} file.", "{count} occurrences remplacées dans {n_files} fichiers."),
    ("Sostituzione (backreference)", "Remplacement (référence arrière)"),
    ("Sostituzione in corso...", "Remplacement..."),
    ("Sotto", "En dessous"),
    ("Sotto-sottosezione", "Sous-sous-section"),
    ("Sotto-sottosezione *", "Sous-sous-section *"),
    ("Sottodirectory", "Sous-dossiers"),
    ("Sottolineato", "Souligné"),
    ("Sottosezione", "Sous-section"),
    ("Sottosezione *", "Sous-section *"),
    ("Sottostringa: n caratteri da posizione start
Es: =MID(A1,2,5)", "Substring: n chars from position start
Ex: =MID(A1,2,5)"),
    ("Sovrascrivi", "Écraser"),
    ("Spaziatura verticale", "Espace vertical"),
    ("Spazio Orizzontale", "Espace horizontal"),
    ("Spiega", "Expliquer"),
    ("Sposta giù", "Descendre"),
    ("Sposta il mouse sulla griglia", "Déplacer la souris sur la grille"),
    ("Sposta minimap a sinistra/destra", "Déplacer la minicarte (gauche/droite)"),
    ("Sposta su", "Monter"),
    ("Sposta tab nell'altro pannello", "Déplacer l'onglet vers l'autre panneau"),
    ("Spostare il file '{name}' nel cestino?", "Déplacer le fichier '{name}' dans la corbeille ?"),
    ("Spostare la cartella '{name}' e tutto il suo contenuto nel cestino?", "Déplacer le dossier '{name}' et tout son contenu dans la corbeille ?"),
    ("Stai usando l'ultima versione disponibile ({current}).
Nessun aggiornamento necessario.", "Vous utilisez la dernière version disponible ({current}).
Aucune mise à jour nécessaire."),
    ("Stampa", "Imprimer"),
    ("Stampa il documento PDF", "Imprimer le document PDF"),
    ("Stampa...", "Imprimer..."),
    ("Statistica", "Statistique"),
    ("Statistiche colonna…", "Statistiques de colonne…"),
    ("Stile bibliografia", "Style de bibliographie"),
    ("Stile:", "Style :"),
    ("Stili di carattere", "Styles de caractère"),
    ("Strumenti", "Outils"),
    ("Struttura", "Structure"),
    ("Struttura JSON/XML", "Structure JSON/XML"),
    ("Struttura LaTeX", "Structure LaTeX"),
    ("Struttura documento", "Structure du document"),
    ("Struttura sezione", "Niveau de section"),
    ("Su", "Haut"),
    ("Su:", "Haut:"),
    ("Successivo (F3)", "Suivant (F3)"),
    ("Suggerimenti", "Suggestions"),
    ("Supporta il progetto (PayPal)...", "Soutenir le projet (PayPal)..."),
    ("SyncTeX attivo: clicca sul PDF per andare alla riga nel sorgente", "SyncTeX actif : cliquez sur le PDF pour aller à la ligne source"),
    ("Sì", "Oui"),
    ("Sì → git stash push  (salva le modifiche non committate)
No → git stash pop   (ripristina le modifiche salvate)", "Oui → git stash push  (sauvegarder les modifications non commitées)
Non → git stash pop   (restaurer les modifications sauvegardées)"),
    ("Tabella", "Tableau"),
    ("Tabella Markdown", "Markdown table"),
    ("Tabella caricata: usa il pulsante 'Esporta' per salvarla su file.", "Table chargée : utilisez le bouton « Exporter » pour l'enregistrer dans un fichier."),
    ("Tabella rapida", "Tableau rapide"),
    ("Tabulazione  \\t", "Tabulation  \\t"),
    ("Taglia", "Couper"),
    ("Taglia margini bianchi", "Rogner les marges blanches"),
    ("Taglio a Destra (Right)", "Rognage à droite"),
    ("Taglio a Sinistra (Left)", "Rognage à gauche"),
    ("Taglio in Alto (Top)", "Rognage en haut"),
    ("Taglio in Basso (Bottom)", "Rognage en bas"),
    ("Task", "Tâche"),
    ("Task completato", "Tâche terminée"),
    ("Task fallito", "Tâche échouée"),
    ("Tema", "Thème"),
    ("Tema attivo:", "Thème actif :"),
    ("Tema esportato in {path}", "Thème exporté vers {path}"),
    ("Tema importato: {name}", "Thème importé : {name}"),
    ("Termina processo", "Terminer le processus"),
    ("Terminale", "Terminal"),
    ("Terminale esterno", "Terminal externe"),
    ("Terminale non disponibile: inizializzazione OpenGL fallita (GLX/EGL).
Imposta LIBGL_ALWAYS_SOFTWARE=1 prima del lancio se mancano i driver GPU.", "Terminal indisponible : échec d'initialisation OpenGL (GLX/EGL).
Définir LIBGL_ALWAYS_SOFTWARE=1 avant le lancement si les pilotes GPU manquent."),
    ("Terminale:", "Terminal :"),
    ("Terminato con errore (codice {code}).", "Terminé avec une erreur (code {code})."),
    ("Terminatore di riga impostato a {ending}.", "Fin de ligne définie sur {ending}."),
    ("Terzo elemento", "Troisième élément"),
    ("Test unitari", "Tests unitaires"),
    ("Testa", "Tester"),
    ("Testa connessione", "Tester la connexion"),
    ("Tester Espressioni Regolari", "Testeur d'expressions régulières"),
    ("Tester espressioni regolari...", "Testeur d'expressions régulières..."),
    ("Testo (smart)", "Texte (smart)"),
    ("Testo alt:", "Texte alt :"),
    ("Testo completo", "Texte complet"),
    ("Testo da cercare in tutti i documenti aperti", "Texte à rechercher dans tous les documents ouverts"),
    ("Testo da cercare nei file. Supporta espressioni regolari se l'opzione è attiva.", "Texte à chercher dans les fichiers. Supporte les expressions régulières si activé."),
    ("Testo da inserire su ogni riga…", "Text to insert on each line…"),
    ("Testo del link:", "Texte du lien :"),
    ("Testo dell'abstract.", "Texte du résumé."),
    ("Testo di input…", "Input text…"),
    ("Testo di test", "Texte de test"),
    ("Testo esteso della didascalia (opzionale)", "Texte de légende étendu (optionnel)"),
    ("Testo esteso:", "Texte étendu :"),
    ("Testo normale", "Texte brut"),
    ("Testo sostitutivo da applicare a tutti i documenti aperti", "Texte de remplacement à appliquer dans tous les documents ouverts"),
    ("Testo sostitutivo. Lascia vuoto per eliminare le corrispondenze.", "Texte de remplacement. Laissez vide pour supprimer les correspondances."),
    ("Testo sostitutivo. Puoi usare \\1, \\2… per i gruppi regex.", "Texte de remplacement. Utilisez \\1, \\2… pour les références de groupes regex."),
    ("Testo sostituzione…", "Texte de remplacement…"),
    ("Testo su due colonne.", "Texte sur deux colonnes."),
    ("Testo:", "Texte:"),
    ("Tipo", "Type"),
    ("Tipo di indentazione", "Type d'indentation"),
    ("Tipografia intelligente", "Typographie intelligente"),
    ("Tipografia intelligente (virgolette, em dash, ellissi)", "Typographie intelligente (guillemets, tiret, points de suspension)"),
    ("Token disponibili: {tokens}", "Jetons disponibles : {tokens}"),
    ("Toolbar linguaggio (LaTeX/Markdown)", "Barre d'outils langue (LaTeX/Markdown)"),
    ("Totale pagine", "Nombre total de pages"),
    ("Traduci commenti", "Traduire les commentaires"),
    ("Traduttore colori", "Traducteur de couleurs"),
    ("Trascina un file dal pannello file: al centro lo apri qui, su un bordo crei un nuovo pannello", "Glissez un fichier depuis l'explorateur : au centre il s'ouvre ici, sur un bord un nouveau panneau est créé"),
    ("Trascinare qui i file da aprire.", "Déposez les fichiers ici pour les ouvrir."),
    ("Trasparente", "Transparent"),
    ("Trova l'occorrenza precedente (Shift+F3)", "Trouver l'occurrence précédente (Shift+F3)"),
    ("Trova la prossima occorrenza (F3)", "Trouver l'occurrence suivante (F3)"),
    ("Trova precedente", "Précédent"),
    ("Trova successivo", "Suivant"),
    ("Trova tutte le occorrenze e mostrale per la sostituzione selettiva", "Trouver toutes les occurrences et les lister pour remplacement sélectif"),
    ("Trova tutto", "Tout trouver"),
    ("Trovate {count} corrispondenze in {files} file.
Sostituire tutte? I file su disco verranno modificati.", "{count} correspondance(s) trouvée(s) dans {files} fichier(s).
Remplacer tout ? Les fichiers sur disque seront modifiés."),
    ("Trovato! Compila i campi dalla scheda \"Nuova voce\".", "Trouvé ! Remplissez les champs dans \"Nouvelle entrée\"."),
    ("Tu", "Vous"),
    ("Tutte le righe (ri-esegue la query senza limite)", "Toutes les lignes (réexécute la requête sans limite)"),
    ("Tutte le righe come dati", "Toutes les lignes comme données"),
    ("Tutti i file (*)", "Tous les fichiers (*)"),
    ("URL del motore di ricerca. Usa {query} come segnaposto per la parola cercata.
Esempio: https://example.com/search?q={query}", "URL du moteur de recherche. Utilise {query} comme espace réservé pour le mot recherché.
Exemple: https://example.com/search?q={query}"),
    ("URL:", "URL :"),
    ("Ultimi n caratteri da destra
Es: =RIGHT(A1,4)", "Last n characters from right
Ex: =RIGHT(A1,4)"),
    ("Unisce due o più stringhe
Es: =CONCAT(A1,\" \",B1)", "Join two or more strings
Ex: =CONCAT(A1,\" \",B1)"),
    ("Unisci colonne:", "Fusionner les colonnes :"),
    ("Unisci righe", "Joindre les lignes"),
    ("Upload fallito — vedi barra di stato.", "Envoi échoué — voir la barre d'état."),
    ("Upload fallito: {error}", "Envoi échoué : {error}"),
    ("Usa booktabs  (\\toprule / \\midrule / \\bottomrule)", "Utiliser booktabs  (\\toprule / \\midrule / \\bottomrule)"),
    ("Usa booktabs (\\toprule, \\midrule, \\bottomrule)", "Utiliser booktabs (\\toprule, \\midrule, \\bottomrule)"),
    ("Usa espressioni regolari nella ricerca nei file", "Utiliser des expressions régulières lors de la recherche dans les fichiers"),
    ("Usa espressioni regolari nella ricerca su tutti i documenti aperti", "Utiliser des expressions régulières dans tous les documents ouverts"),
    ("Usa spazi al posto di tab", "Utiliser des espaces au lieu des tabulations"),
    ("Usa tabulazioni (invece di spazi)", "Utiliser des tabulations (au lieu d'espaces)"),
    ("Utente:", "Utilisateur :"),
    ("Utilità", "Outils"),
    ("Vai a pagina {n}", "Aller à la page {n}"),
    ("Vai a... (file, riga, simbolo)", "Aller à... (fichier, ligne, symbole)"),
    ("Vai all'errore precedente", "Aller à l'erreur de compilation précédente"),
    ("Vai all'errore successivo", "Aller à l'erreur de compilation suivante"),
    ("Vai alla corrispondenza (parentesi/ambiente)", "Aller à la parenthèse correspondante"),
    ("Vai alla definizione", "Aller à la définition"),
    ("Vai alla home", "Aller au répertoire personnel"),
    ("Vai alla riga", "Go to line"),
    ("Vai alla riga (1 – {max}):", "Aller à la ligne (1 – {max}) :"),
    ("Vai alla riga...", "Aller à la ligne..."),
    ("Valore", "Value"),
    ("Valore assoluto
Es: =ABS(A1)", "Absolute value
Ex: =ABS(A1)"),
    ("Valore attributo", "Attribute value"),
    ("Valore iniziale:", "Valeur initiale:"),
    ("Valore massimo nel range
Es: =MAX(C1:C100)", "Maximum value in range
Ex: =MAX(C1:C100)"),
    ("Valore minimo nel range
Es: =MIN(C1:C100)", "Minimum value in range
Ex: =MIN(C1:C100)"),
    ("Valori tutti zero", "All values are zero"),
    ("Variabili disponibili", "Variables disponibles"),
    ("Varianza", "Variance"),
    ("Varie tecniche", "Miscellaneous technical"),
    ("Verbose (x)", "Verbeux (x)"),
    ("Verde", "Vert"),
    ("Versione", "Version"),
    ("Versione su disco aperta per confronto.", "Version disque ouverte pour comparaison."),
    ("Versione {version} disponibile.", "La version {version} est disponible."),
    ("Viola", "Violet"),
    ("Virgola  ,", "Virgule  ,"),
    ("Vista divisa", "Vue divisée"),
    ("Visualizza", "Affichage"),
    ("Visualizzatore Hex", "Visionneuse Hex"),
    ("Visualizzatore PDF", "Visionneuse PDF"),
    ("Visualizzazione", "Affichage"),
    ("Vuoto", "Vide"),
    ("WORKGROUP  oppure  DOMINIO.LOCAL", "WORKGROUP  ou  DOMAINE.LOCAL"),
    ("X  —  auto-width  [tabularx]", "X  —  largeur auto  [tabularx]"),
    ("Zona di split:", "Zone de division :"),
    ("Zona morta modalità dattilografo:", "Zone morte mode machine à écrire:"),
    ("Zoom avanti  [Ctrl++]", "Zoom avant  [Ctrl++]"),
    ("Zoom indietro  [Ctrl+-]", "Zoom arrière  [Ctrl+-]"),
    ("Zoom predefinito", "Réinitialiser le zoom"),
    ("[Errore] {error}", "[Erreur] {error}"),
    ("[Nessun comando '{action}' nel profilo {profile}]", "[Aucune commande '{action}' dans le profil {profile}]"),
    ("[Nessun profilo per {suffix}]", "[Aucun profil pour {suffix}]"),
    ("\\[…\\]  (blocco)", "\\[…\\]  (bloc)"),
    ("\\begin{align}  (allineata)", "\\begin{align}  (aligné)"),
    ("\\begin{equation}  (equazione numerata)", "\\begin{equation}  (numérotée)"),
    ("\\begin{gather}  (raccolta)", "\\begin{gather}  (rassemblement)"),
    ("\\label{}  (etichetta)", "\\label{}  (étiquette)"),
    ("\\ref{}  (riferimento)", "\\ref{}  (référence)"),
    ("align (multi-riga numerata)", "align (multiligne numéroté)"),
    ("align* (multi-riga non numerata)", "align* (multiligne non numéroté)"),
    ("c  —  centro", "c  —  centre"),
    ("capitolo", "chapitre"),
    ("caratteri", "caractères"),
    ("centrato", "centré"),
    ("colonna corrente del cursore", "colonne courante du curseur"),
    ("destra", "droite"),
    ("directory del file", "répertoire du fichier"),
    ("eq:etichetta (opzionale)", "eq:étiquette (optionnel)"),
    ("equation (numerata)", "equation (numérotée)"),
    ("equation* (non numerata)", "equation* (non numérotée)"),
    ("es.  red   #FF5500   255,85,0   rgb(0,128,255)   hsl(200,80%,50%)", "e.g.  red   #FF5500   255,85,0   rgb(0,128,255)   hsl(200,80%,50%)"),
    ("es. (\\w+)\\s+(\\d+)", "e.g. (\\w+)\\s+(\\d+)"),
    ("es. 11111111", "e.g. 11111111"),
    ("es. 255", "e.g. 255"),
    ("es. 377", "e.g. 377"),
    ("es. 400 oppure 50%", "ex. 400 ou 50%"),
    ("es. E = mc^2  oppure  \\frac{a}{b} = \\sqrt{c^2 - d^2}", "ex. E = mc^2  ou  \\frac{a}{b} = \\sqrt{c^2 - d^2}"),
    ("es. FF", "e.g. FF"),
    ("es. \\1 - \\2  oppure  \\g<nome>", "e.g. \\1 - \\2  or  \\g<name>"),
    ("es. documents  oppure  homes", "ex. documents  ou  homes"),
    ("es. llr  o  l|c|r", "ex. llr  ou  l|c|r"),
    ("es. myterm --workdir {DIR}", "ex. myterm --workdir {DIR}"),
    ("estensione con punto", "extension avec point"),
    ("file corrente", "fichier actuel"),
    ("file,riga,colonna,testo", "fichier,ligne,colonne,texte"),
    ("git add . + git commit — Apre un dialog per scegliere
i file da includere e scrivere il messaggio di commit.", "git add . + git commit — Ouvre une boîte de dialogue pour choisir
les fichiers à inclure et écrire le message de commit."),
    ("git pull — Scarica e integra le modifiche dal remote.
Mantiene il repo locale sincronizzato con il server.", "git pull — Télécharger et intégrer les modifications depuis le serveur distant.
Garde le dépôt local synchronisé avec le serveur."),
    ("git push — Carica i commit locali sul remote.
Richiede almeno un remote configurato (es. origin).", "git push — Envoyer les commits locaux vers le serveur distant.
Nécessite au moins un remote configuré (ex. origin)."),
    ("gruppo {n}", "group {n}"),
    ("iNVERTI mAIUSCOLO/mINUSCOLO", "iNVERSER LA cASSE"),
    ("immagine", "image"),
    ("it", "fr"),
    ("l  —  sinistra", "l  —  gauche"),
    ("link", "lien"),
    ("minuscolo", "minuscules"),
    ("minuti", "minutes"),
    ("modificato", "modifié"),
    ("mount.cifs non trovato.
Installa: sudo apt install cifs-utils", "mount.cifs introuvable.
Installez : sudo apt install cifs-utils"),
    ("nessuno", "aucun"),
    ("nome file con estensione", "nom de fichier avec extension"),
    ("nome file senza estensione", "nom de fichier sans extension"),
    ("o", "ou"),
    ("paragrafo", "paragraphe"),
    ("paramiko non installato.
Esegui: pip install paramiko", "paramiko n'est pas installé.
Exécutez : pip install paramiko"),
    ("parole", "mots"),
    ("parte", "partie"),
    ("percorso completo del file", "chemin complet du fichier"),
    ("percorso completo senza estensione", "chemin complet sans extension"),
    ("piccola", "petite"),
    ("p{3cm}  —  paragrafo", "p{3cm}  —  paragraphe"),
    ("r  —  destra", "r  —  droite"),
    ("riga corrente del cursore", "ligne courante du curseur"),
    ("riga {line:>5}  col {col}", "ligne {line:>5}  col {col}"),
    ("righe", "lignes"),
    ("selezione", "sélection"),
    ("senza_nome", "sans_titre"),
    ("sezione", "section"),
    ("sinistra", "gauche"),
    ("sintassi", "syntaxe"),
    ("sottoparagrafo", "sous-paragraphe"),
    ("sottosezione", "sous-section"),
    ("sottosottosezione", "sous-sous-section"),
    ("tab:etichetta", "tab:étiquette"),
    ("tabularx  —  larghezza fissa (col X)", "tabularx  —  largeur fixe (col. X)"),
    ("tabulary  —  colonne adattive (L/C/R)", "tabulary  —  colonnes adaptatives (L/C/R)"),
    ("testo letterale qui", "texte littéral ici"),
    ("vuoto = non applicabile", "vide = non applicable"),
    ("xltabular  —  multipage + larghezza fissa", "xltabular  —  multipage + largeur fixe"),
    ("{DIR} = cartella del file corrente", "{DIR} = dossier du fichier courant"),
    ("{count} elementi in {path}", "{count} éléments dans {path}"),
    ("{count} file hanno modifiche non salvate.
Salvare tutto prima di chiudere?", "{count} fichiers contiennent des modifications non enregistrées.
Tout enregistrer avant de fermer ?"),
    ("{count} parole", "{count} mots"),
    ("{count} simboli trovati  {lang}", "{count} symbols found  {lang}"),
    ("{current} di {total}", "{current} sur {total}"),
    ("{matches} corrispondenze", "{matches} correspondances"),
    ("{n} file ausiliari rimossi: {files}", "{n} fichiers auxiliaires supprimés : {files}"),
    ("{n} match trovati", "{n} correspondances"),
    ("{n} numeri trovati", "{n} nombres trouvés"),
    ("{n} pagine", "{n} pages"),
    ("|  —  singolo", "|  —  simple"),
    ("||  —  doppio", "||  —  double"),
    ("È disponibile una nuova versione!
Versione corrente: {current}
Nuova versione: {latest}

Vuoi aprire la pagina per scaricare l'aggiornamento?", "Une nouvelle version est disponible !
Version actuelle : {current}
Nouvelle version : {latest}

Voulez-vous ouvrir la page pour télécharger la mise à jour ?"),
    ("— Nessun profilo —", "— Aucun profil —"),
    ("— automatico —", "— automatique —"),
    ("… {n} problemi in altri file del workspace (non mostrati)", "… {n} problèmes dans d'autres fichiers de l'espace de travail (masqués)"),
    ("↗ Vai alla riga", "↗ Aller à la ligne"),
    ("↵ Enter o doppio click per aprire la sezione nel manuale", "↵ Entrée ou double-clic pour ouvrir la section dans le manuel"),
    ("⇅ Scambia", "⇅ Échanger"),
    ("− Righe sel.", "− Del. rows"),
    ("⌫ Pulisci", "⌫ Clear"),
    ("① Pannello 1", "① Panneau 1"),
    ("② Pannello 2", "② Panneau 2"),
    ("─────── Separatore ───────", "─────── Separator ───────"),
    ("▶  Profilo attivo:  <b>{name}</b>", "▶  Profil actif:  <b>{name}</b>"),
    ("▶ Esegui", "▶ Exécuter"),
    ("▶ {action} in corso — profilo: {profile} …", "▶ {action} en cours — profil: {profile} …"),
    ("⚠  Modifiche non salvate", "⚠  Modifications non enregistrées"),
    ("⚠ 'cryptography' non installata.
Solo XOR e Caesar disponibili.
Installa con: pip install cryptography", "⚠ 'cryptography' non installé.
Seuls XOR et Caesar sont disponibles.
Installer avec: pip install cryptography"),
    ("⚠ Con dimensioni specificate viene inserito HTML (<img>): non tutti i renderer Markdown supportano questo formato.", "⚠ Avec des dimensions spécifiées, du HTML est inséré (<img>) : tous les rendus Markdown ne supportent pas ce format."),
    ("⚠ Conflitto con: {action}", "⚠ Conflit avec: {action}"),
    ("⚠ Directory non valida", "⚠ Répertoire non valide"),
    ("⚠ Inserisci il testo da cercare", "⚠ Saisissez le texte à rechercher"),
    ("⚠ Regex non valida: {error}", "⚠ Expression régulière invalide : {error}"),
    ("⚠ ollama non raggiungibile", "⚠ ollama inaccessible"),
    ("⚠️ [Magic Comment ignorato: il file root '{file}' non esiste in {dir}]", "⚠️ [Magic Comment ignoré : le fichier racine '{file}' n'existe pas dans {dir}]"),
    ("⚠️ [Magic Comment richiede '{program}', ma nessun profilo di build corrisponde: uso il profilo configurato]", "⚠️ [Magic Comment demande '{program}', mais aucun profil de compilation correspondant : utilisation du profil configuré]"),
    ("⚡ Modalità Draft (nessun pdf prodotto)", "⚡ Mode Brouillon (pas de PDF)"),
    ("✅ Applica modifiche e Chiudi", "✅ Apply changes and Close"),
    ("✏ Chiedi sulla selezione", "✏ Demander sur la sélection"),
    ("✏ Sostituisci questa occorrenza", "✏ Remplacer cette occurrence"),
    ("✏ Sostituisci tutte le occorrenze", "✏ Remplacer toutes les occurrences"),
    ("✓  Override salvato (sovrascrive il built-in)", "✓  Remplacement enregistré (remplace le built-in)"),
    ("✓  Profilo salvato", "✓  Profil enregistré"),
    ("✓ Aperto: {path}", "✓ Ouvert : {path}"),
    ("✓ Caricato: {path}", "✓ Envoyé : {path}"),
    ("✓ Connesso a {user}@{host}:{port}", "✓ Connecté à {user}@{host}:{port}"),
    ("✓ Creato: {path}", "✓ Créé : {path}"),
    ("✓ Montata: {path}", "✓ Monté : {path}"),
    ("✓ Share montata con successo:
{path}", "✓ Partage monté avec succès :
{path}"),
    ("✓ Share montata in:
{path}

Puoi aprire i file direttamente da quella cartella.", "✓ Partage monté dans :
{path}

Vous pouvez ouvrir les fichiers directement depuis ce dossier."),
    ("✓ Sostituite {count} occorrenze in {files} file", "✓ {count} occurrence(s) remplacée(s) dans {files} fichier(s)"),
    ("✓ {count} occorrenze", "✓ {count} occurrences"),
    ("✓ {matches} corrispondenze", "✓ {matches} correspondances"),
    ("✓ {matches} corrispondenze in {files} file", "✓ {matches} correspondances dans {files} fichier(s)"),
    ("✔ Profilo attivo (impostato manualmente)", "✔ Profil actif (défini manuellement)"),
    ("✔ Profilo attivo per il file corrente", "✔ Profil actif pour le fichier courant"),
    ("✕ Annulla", "✕ Cancel"),
    ("✗  Inserisci un nome per il profilo", "✗  Enter a name for the profile"),
    ("✗  PDF non trovato  — profilo: {profile}", "✗  PDF not found  — profile: {profile}"),
    ("✗ Pulisci", "✗ Clear"),
    ("✦ Installa ora", "✦ Installer maintenant"),
    ("✨ Genera SQL", "✨ Generate SQL"),
    ("⬅ Copia a Sinistra", "⬅ Copy to Left"),
    ("⬇ Esporta…", "⬇ Export…"),
    ("🎨 Colore {color_num}: {count} occorrenze evidenziate", "🎨 Couleur {color_num} : {count} occurrences surlignées"),
    ("🎨 Tutti i mark rimossi", "🎨 Toutes les marques effacées"),
    ("💾  Salva corrente...", "💾  Enregistrer actuelle..."),
    ("💾 Salva", "💾 Enregistrer"),
    ("💾 Salva immagine…", "💾 Save image…"),
    ("📁 Nuova cartella", "📁 Nouveau dossier"),
    ("📂  Carica", "📂  Charger"),
    ("📂 Cerca nei file", "📂 Rechercher dans les fichiers"),
    ("📄 Chiedi sul file", "📄 Demander sur le fichier"),
    ("📄 Nuovo file", "📄 Nouveau fichier"),
    ("📊 Column Statistics  (copiato)", "📊 Column Statistics  (copié)"),
    ("📋 Copia come CSV", "📋 Copier en CSV"),
    ("📋 Copia output", "📋 Copier la sortie"),
    ("📋 Copia posizione (file:riga)", "📋 Copier la position (fichier:ligne)"),
    ("📋 Copia tutto", "📋 Tout copier"),
    ("📤 Esporta/Salva come…", "📤 Export/Save as…"),
    ("🔍  Filtra oggetti…", "🔍  Filter objects…"),
    ("🔍 \"{query}\"  ({total} occorrenze in {n_files} file)", "🔍 \"{query}\"  ({total} occurrences dans {n_files} fichiers)"),
    ("🔍 \"{query}\" — 1 occorrenza in 1 file", "🔍 \"{query}\" — 1 occurrence dans 1 fichier"),
    ("🔍 \"{query}\" — {total} occorrenz{s} in {n_files} file{fs}", "🔍 \"{query}\" — {total} occurrence{s} dans {n_files} fichier{fs}"),
    ("🔍 Cerca nei risultati…", "🔍 Rechercher dans les résultats…"),
    ("🔍 Cerca nel documento", "🔍 Rechercher dans le document"),
    ("🔍 Cerca nel documento aperto…", "🔍 Rechercher dans le document ouvert…"),
    ("🔍 Filtra nei risultati", "🔍 Filtrer les résultats"),
    ("🔍 Filtra risultati…", "🔍 Filtrer les résultats…"),
    ("🔍 Filtra:", "🔍 Filter:"),
    ("🔍 Ricerca in corso…", "🔍 Recherche en cours…"),
    ("🗑  Elimina", "🗑  Supprimer"),
    ("🗑 Pulisci", "🗑 Effacer"),
    ("🪄 [Magic Comment rilevato: compilo file root -> {root}]", "🪄 [Magic Comment détecté : compilation du fichier racine -> {root}]"),
    ("🪄 [Magic Comment: compilo con {program} (profilo: {profile})]", "🪄 [Magic Comment : compilation avec {program} (profil : {profile})]"),
];

pub const PL: &[(&str, &str)] = &[
    ("$…$  (inline)", "$…$  (liniowy)"),
    ("(apri un file per scoprire i task del progetto)", "(otwórz plik, aby odkryć zadania projektu)"),
    ("(cartella predefinita dati utente)", "(domyślny folder danych użytkownika)"),
    ("(disabilitato)", "(wyłączony)"),
    ("(in fondo se nessuna riga è selezionata)", "(na końcu, jeśli nie zaznaczono wiersza)"),
    ("(nessun comando build per questo profilo)", "(brak polecenia budowania dla tego profilu)"),
    ("(nessun comando compile per questo profilo)", "(brak polecenia kompilacji dla tego profilu)"),
    ("(nessun comando run per questo profilo)", "(brak polecenia uruchomienia dla tego profilu)"),
    ("(nessun file aperto — profilo non determinato)", "(brak otwartego pliku — profil nieokreślony)"),
    ("(nessun profilo)", "(brak profilu)"),
    ("(nessun suggerimento)", "(brak sugestii)"),
    ("(nessun task trovato in {dir})", "(nie znaleziono zadania w {dir})"),
    ("(nessuna query recente)", "(brak ostatnich zapytań)"),
    ("(prime {max_items} righe mostrate)", "(pierwsze {max_items} wierszy)"),
    ("(solo LaTeX e Markdown)", "(Tylko LaTeX i Markdown)"),
    ("(vuoto)", "(puste)"),
    ("+ Accoda", "+ Dołącz"),
    ("+ Nuova…", "+ Nowe…"),
    ("+ Separatore", "+ Separator"),
    ("+File", "+Plik"),
    ("+Gruppo", "+Grupa"),
    ("0 match trovati", "Znaleziono 0 dopasowań"),
    ("0 risultati per «{query}»", "0 wyników dla «{query}»"),
    ("1 match trovato", "Znaleziono 1 dopasowanie"),
    ("A capo automatico", "Zawijanie wyrazów"),
    ("Abbassa sezione", "Obniż poziom sekcji"),
    ("Abilita", "Włącz"),
    ("Abilita autobackup periodico", "Włącz okresową automatyczną kopię zapasową"),
    ("Abilita autocompletamento", "Włącz autouzupełnianie"),
    ("Abilita il ragionamento esteso di Claude (Opus 4.7 e Sonnet 4.5-thinking).

Con questa opzione attiva, il modello 'pensa' prima di rispondere:
analizza il problema da più angolazioni e produce risposte più accurate
su matematica, logica, codice complesso e pianificazione.

Svantaggio: usa molti più token e la risposta arriva più lentamente.", "Włącz rozszerzone rozumowanie Claude (Opus 4.7 i Sonnet 4.5-thinking).

Z tą włączoną opcją model 'myśli' przed udzieleniem odpowiedzi:
analizuje problem z wielu perspektyw i tworzy dokładniejsze odpowiedzi
dla matematyki, logiki, złożonego kodu i planowania.

Wada: zużywa znacznie więcej tokenów, a odpowiedź pojawia się wolniej."),
    ("Abilita il rendering di diagrammi Mermaid nei blocchi mermaid)", "Włącz renderowanie diagramów Mermaid w blokach mermaid)"),
    ("Abilita intestazione", "Włącz nagłówek"),
    ("Abilita pannello anteprima laterale", "Włącz boczny panel podglądu"),
    ("Abilita piè di pagina", "Włącz stopkę"),
    ("Abilitato", "Włączona"),
    ("Accenti internazionali", "Akcenty międzynarodowe"),
    ("Adatta alla larghezza", "Dopasuj do szerokości"),
    ("Adatta alla pagina intera", "Dopasuj do całej strony"),
    ("Aggiorna", "Odśwież"),
    ("Aggiorna (F5)", "Odśwież (F5)"),
    ("Aggiorna albero", "Odśwież drzewo"),
    ("Aggiorna lista", "Odśwież listę"),
    ("Aggiorna lista file", "Odśwież listę plików"),
    ("Aggiorna schema", "Odśwież schemat"),
    ("Aggiunge il testo selezionato (o il file intero se nulla è selezionato)
direttamente nel punto in cui si trova il cursore nel campo di input.

Utile per aggiungere contesto in mezzo a un messaggio già scritto.", "Dodaje zaznaczony tekst (lub cały plik, jeśli nic nie wybrano)
bezpośrednio w pozycji kursora w polu wprowadzania.

Przydatne do dodawania kontekstu w środku już pisanej wiadomości."),
    ("Aggiungi", "Dodaj"),
    ("Aggiungi al dizionario", "Dodaj do słownika"),
    ("Aggiungi alla toolbar", "Dodaj do paska narzędzi"),
    ("Aggiungi commenti magici…", "Dodaj komentarze magiczne…"),
    ("Aggiungi cursore sopra", "Dodaj kursor powyżej"),
    ("Aggiungi cursore sotto", "Dodaj kursor poniżej"),
    ("Aggiungi file", "Dodaj plik"),
    ("Aggiungi file al progetto", "Dodaj plik do projektu"),
    ("Aggiungi file…", "Dodaj plik…"),
    ("Aggiungi gruppo", "Dodaj grupę"),
    ("Aggiungi gruppo…", "Dodaj grupę…"),
    ("Aggiungi margine verticale per ogni riga", "Dodaj pionowy margines dla każdego wiersza"),
    ("Aggiungi nuova riga a fine file", "Dodaj nową linię na końcu pliku"),
    ("Aggiungi riga vuota a fine file", "Dodaj nową linię na końcu pliku"),
    ("Aggiungi/Rimuovi bookmark", "Przełącz zakładkę"),
    ("Aiuto", "Pomoc"),
    ("Aiuto contestuale", "Pomoc kontekstowa"),
    ("Algoritmo:", "Algorytm:"),
    ("All'avvio recupera anche il contenuto dei documenti che non erano stati salvati (hot exit).
Il testo digitato non viene mai perso, anche senza Ctrl+S.", "Przy starcie odtwarza też zawartość niezapisanych dokumentów (hot exit).
Żadna praca nie jest tracona, nawet bez Ctrl+S."),
    ("All'avvio riapre tutti i file che erano aperti nell'ultima sessione.
Solo i file già presenti su disco vengono ripristinati.", "Przy starcie otwiera ponownie wszystkie pliki z ostatniej sesji.
Przywracane są tylko pliki nadal istniejące na dysku."),
    ("Allinea Tabella", "Wyrównaj tabelę"),
    ("Allinea a destra", "Wyrównaj do prawej"),
    ("Allinea a sinistra", "Wyrównaj do lewej"),
    ("Allineamento colonne:", "Wyrównanie kolumn:"),
    ("Allineamento:", "Wyrównanie:"),
    ("Alterna delimitatori matematica", "Przełącz ograniczniki matematyczne"),
    ("Altezza:", "Wysokość:"),
    ("Altro ▾", "Więcej ▾"),
    ("Ambiente", "Środowisko"),
    ("Ambiente:", "Środowisko:"),
    ("Ambienti", "Środowiska"),
    ("Ambienti lista", "Środowiska list"),
    ("Ambienti tabella", "Środowiska tabel"),
    ("Ampiezza della zona di bordo che attiva lo split", "Szerokość strefy krawędzi wyzwalającej podział"),
    ("Analizza il codice alla ricerca di bug e propone
la versione corretta con spiegazione degli errori trovati.", "Analizuje kod pod kątem błędów i proponuje
poprawioną wersję z wyjaśnieniem znalezionych problemów."),
    ("Analizza log con AI", "Analizuj log z AI"),
    ("Analizza questo log di compilazione, spiega gli errori e suggerisci come correggerli.", "Przeanalizuj ten log kompilacji, wyjaśnij błędy i zasugeruj jak je naprawić."),
    ("Annullata.", "Anulowano."),
    ("Anteprima", "Podgląd"),
    ("Anteprima (prime 5 righe):", "Podgląd (pierwsze 5 wierszy):"),
    ("Anteprima BibTeX", "Podgląd BibTeX"),
    ("Anteprima HTML", "Podgląd HTML"),
    ("Anteprima Markdown", "Podgląd Markdown"),
    ("Anteprima abilitata.", "Podgląd włączony."),
    ("Anteprima di stampa", "Podgląd wydruku"),
    ("Anteprima disabilitata.", "Podgląd wyłączony."),
    ("Anteprima log:", "Podgląd logu:"),
    ("Anteprima tabella (prime 10 righe dati)", "Podgląd tabeli (pierwsze 10 wierszy danych)"),
    ("Anteprima testo grezzo (prime 15 righe)", "Podgląd surowego tekstu (pierwsze 15 wierszy)"),
    ("Applica", "Zastosuj"),
    ("Applica a tutte le colonne", "Zastosuj do wszystkich kolumn"),
    ("Applica a tutte le righe", "Zastosuj do wszystkich wierszy"),
    ("Applica font", "Zastosuj czcionkę"),
    ("Apre il terminale di sistema nella cartella del file corrente.
Se nessun file è aperto, usa la cartella di NotePadPQ.", "Otwiera terminal systemowy w folderze bieżącego pliku.
Jeśli żaden plik nie jest otwarty, używa folderu NotePadPQ."),
    ("Apre l'ultima risposta AI in un nuovo tab vuoto.
Contiene il testo completo della risposta, inclusi spiegazione e codice.", "Otwiera ostatnią odpowiedź AI w nowej pustej karcie.
Zawiera pełny tekst odpowiedzi, w tym wyjaśnienia i kod."),
    ("Apre la pagina Wikipedia completa nel browser predefinito", "Otwórz pełną stronę Wikipedii w domyślnej przeglądarce"),
    ("Apre un menu con altre azioni contestuali:
Ottimizza, Test unitari, Review, Traduci commenti…", "Otwiera menu z dodatkowymi akcjami kontekstowymi:
Optymalizacja, Testy jednostkowe, Code Review, Tłumaczenie komentarzy…"),
    ("Apri", "Otwórz"),
    ("Apri PDF", "Otwórz PDF"),
    ("Apri PDF…", "Otwórz PDF…"),
    ("Apri come testo", "Otwórz jako tekst"),
    ("Apri directory contenente", "Otwórz folder zawierający"),
    ("Apri documento rich text", "Otwórz dokument sformatowany"),
    ("Apri documento…", "Otwórz dokument…"),
    ("Apri file", "Otwórz plik"),
    ("Apri file selezionato", "Otwórz zaznaczony plik"),
    ("Apri foglio di calcolo", "Otwórz arkusz kalkulacyjny"),
    ("Apri foglio...", "Otwórz arkusz..."),
    ("Apri il PDF con il visualizzatore esterno predefinito", "Otwórz PDF w domyślnej zewnętrznej przeglądarce"),
    ("Apri il PDF generato nel pannello anteprima", "Otwórz wygenerowany PDF w panelu podglądu"),
    ("Apri il PDF nel pannello web Qt integrato (modalità browser)", "Otwórz PDF we wbudowanym panelu Qt Web (tryb przeglądarki)"),
    ("Apri le impostazioni per configurare le chiavi API.
Ogni provider (Anthropic, OpenAI, Gemini) richiede una chiave separata.
Per Ollama non serve nessuna chiave.", "Otwórz ustawienia, aby skonfigurować klucze API.
Każdy dostawca (Anthropic, OpenAI, Gemini) wymaga osobnego klucza.
Ollama nie wymaga klucza."),
    ("Apri nel browser", "Otwórz w przeglądarce"),
    ("Apri progetto", "Otwórz projekt"),
    ("Apri progetto…", "Otwórz projekt…"),
    ("Apri terminale qui", "Otwórz terminal tutaj"),
    ("Apri un file .bib per usare questo comando.", "Otwórz plik .bib, aby użyć tego polecenia."),
    ("Apri un file per attivare il profilo di compilazione", "Otwórz plik, aby aktywować profil kompilacji"),
    ("Apri un nuovo tab di query", "Otwórz nową kartę zapytania"),
    ("Apri un terminale sotto l'output di compilazione", "Otwórz terminal pod wynikiem kompilacji"),
    ("Apri...", "Otwórz..."),
    ("Apri/chiudi il campo System Prompt.

Il system prompt è una istruzione permanente che il modello segue
per tutta la conversazione, prima di qualsiasi messaggio dell'utente.

Esempi utili:
  • «Rispondi sempre in italiano»
  • «Sei un esperto di Python. Sii conciso.»
  • «Non usare mai elenchi puntati nelle risposte»", "Otwórz/zamknij pole System Prompt.

Znak systemowy (system prompt) to stała instrukcja, której model przestrzega
przez całą rozmowę, przed każdą wiadomością użytkownika.

Przydatne przykłady:
  • «Zawsze odpowiadaj po polsku»
  • «Jesteś ekspertem w Pythonie. Bądź zwięzły.»
  • «Nigdy nie używaj punktatorów w odpowiedziach»"),
    ("Apri: {name}", "Otwórz: {name}"),
    ("Arabo", "Arabski"),
    ("Arancione", "Pomarańczowy"),
    ("Aspetto", "Wygląd"),
    ("Assegna", "Przypisz"),
    ("Attenua il testo fuori dal paragrafo corrente per aiutare la concentrazione", "Przyćmi tekst poza bieżącym akapitem"),
    ("Attenua il testo fuori dal paragrafo corrente. Attivabile dal menu Documento.", "Przyćmi tekst poza bieżącym akapitem. Można włączyć z menu Dokument."),
    ("Attiva automaticamente", "Włącz automatycznie"),
    ("Attiva dopo:", "Wyzwalaj po:"),
    ("Attiva tail mode: scorrimento automatico a fine output", "Tryb tail: automatyczne przewijanie do końca wyjścia"),
    ("Attiva/disattiva la sincronizzazione navigazione PDF ↔ TeX", "Włącz/wyłącz synchronizację nawigacji PDF ↔ TeX"),
    ("Aumenta indentazione", "Zwiększ wcięcie"),
    ("Aumenta zoom (+25%)", "Zwiększ zoom (+25%)"),
    ("Auto-chiusura parentesi/virgolette", "Auto-zamykanie nawiasów/cudzysłowów"),
    ("Auto-indenta su incolla", "Auto-wcięcie przy wklejaniu"),
    ("Auto-salvataggio", "Autozapis"),
    ("Autobackup automatico", "Automatyczna kopia zapasowa"),
    ("Autocompletamento", "Autouzupełnianie"),
    ("Automatico (rileva il terminale installato)", "Automatyczny (wykrywa zainstalowany terminal)"),
    ("Autore", "Autor"),
    ("Avanti", "Do przodu"),
    ("Avanzate", "Zaawansowane"),
    ("Avvia la ricerca nei file della cartella selezionata", "Rozpocznij wyszukiwanie w plikach z wybranego folderu"),
    ("Avvia la ricerca nel documento aperto nell'editor corrente.
I risultati vengono aggiunti all'albero e sostituiscono quelli precedenti.
Funziona come il 'Trova tutto' ma integrato in questo pannello.", "Rozpocznij wyszukiwanie w aktualnie otwartym dokumencie.
Wyniki zastępują poprzednie.
Działa jak 'Znajdź wszystko', ale jest zintegrowane w tym panelu."),
    ("Avvia la ricerca su Wikipedia", "Szukaj w Wikipedii"),
    ("Avvio: {command}", "Uruchamianie: {command}"),
    ("Avvisi", "Ostrzeżenia"),
    ("Avviso formattazione", "Ostrzeżenie o formatowaniu"),
    ("Avvolgi in Ambiente...", "Owiń w środowisko..."),
    ("Avvolgi in ambiente", "Owiń w środowisko"),
    ("Avvolgi selezione", "Otocz zaznaczenie"),
    ("Azione", "Akcja"),
    ("Backup automatico non riuscito per {path}: {error}", "Automatyczna kopia zapasowa pliku {path} nie powiodła się: {error}"),
    ("Barra degli strumenti", "Pasek narzędzi"),
    ("Barra di ricerca rapida", "Pasek szybkiego wyszukiwania"),
    ("Barra di stato", "Pasek stanu"),
    ("Barra verticale  |", "Kreska pionowa  |"),
    ("Barrato", "Przekreślenie"),
    ("BibTeX Wizard", "Asystent BibTeX"),
    ("BibTeX Wizard...", "Asystent BibTeX..."),
    ("Binario", "Dwójkowy"),
    ("Binario:", "Dwójkowy:"),
    ("Blocco di codice", "Blok kodu"),
    ("Blu", "Niebieski"),
    ("Bookmark precedente", "Poprzednia zakładka"),
    ("Bordo destro (ultima colonna):", "Prawa krawędź (ostatnia kolumna):"),
    ("Bordo inferiore (ultima riga)", "Dolna krawędź (ostatni wiersz)"),
    ("Bordo sinistro:", "Lewa krawędź:"),
    ("Bordo superiore", "Górna krawędź"),
    ("Build", "Zbuduj"),
    ("C  —  centro adattivo  [tabulary]", "C  —  adaptacyjnie środek  [tabulary]"),
    ("CARATTERI BASE
.       Qualsiasi carattere (tranne \\n)
\\d      Cifra [0-9]
\\D      Non-cifra
\\w      Parola [a-zA-Z0-9_]
\\W      Non-parola
\\s      Spazio bianco
\\S      Non-spazio
\\b      Confine di parola
\\B      Non-confine

QUANTIFICATORI
*       0 o più (greedy)
+       1 o più (greedy)
?       0 o 1 (greedy)
*?      0 o più (lazy)
+?      1 o più (lazy)
{n}     Esattamente n volte
{n,m}   Da n a m volte

ANCORE
^       Inizio riga/stringa
$       Fine riga/stringa
\\A      Inizio stringa
\\Z      Fine stringa

GRUPPI
(...)       Gruppo di cattura
(?:...)     Gruppo non catturante
(?P<n>...)  Gruppo con nome n
(?=...)     Lookahead positivo
(?!...)     Lookahead negativo
(?<=...)    Lookbehind positivo
(?<!...)    Lookbehind negativo

CLASSI
[abc]   a, b o c
[^abc]  Non a, b o c
[a-z]   Da a a z
[\\d\\w]  Cifre e parole

SOSTITUZIONE
\\1, \\2  Gruppo catturato per numero
\\g<n>   Gruppo catturato per nome n", "ZNAKI PODSTAWOWE
.       Dowolny znak (oprócz \\n)
\\d      Cyfra [0-9]
\\D      Znak niebędący cyfrą
\\w      Znak słowa [a-zA-Z0-9_]
\\W      Znak niebędący znakiem słowa
\\s      Biały znak
\\S      Znak niebędący białym znakiem
\\b      Granica słowa
\\B      Brak granicy słowa

KWANTYFIKATORY
* 0 lub więcej (zachłanny)
+       1 lub więcej (zachłanny)
?       0 lub 1 (zachłanny)
*?      0 lub więcej (leniwy)
+?      1 lub więcej (leniwy)
{n}     Dokładnie n razy
{n,m}   Od n do m razy

KOTWICE
^       Początek wiersza/ciągu
$       Koniec wiersza/ciągu
\\A      Początek ciągu
\\Z      Koniec ciągu

GRUPY
(...)       Grupa przechwytująca
(?:...)     Grupa nieprzechwytująca
(?P<n>...)  Nazwana grupa n
(?=...)     Pozytywne wyprzedzenie (lookahead)
(?!...)     Negatywne wyprzedzenie
(?<=...)    Pozytywne wsteczne (lookbehind)
(?<!...)    Negatywne wsteczne

KLASY ZNAKÓW
[abc]   a, b lub c
[^abc]  Nie a, b lub c
[a-z]   Od a do z
[\\d\\w]  Cyfry i znaki słowa

ZASTĘPOWANIE
\\1, \\2  Przechwycona grupa przez numer
\\g<n>   Przechwycona grupa przez nazwę n"),
    ("CJK (comuni)", "CJK (wspólne)"),
    ("Campo di input del messaggio.
Puoi scrivere liberamente oppure usare i pulsanti sopra
per inserire automaticamente il codice come contesto.

Ctrl+Invio — invia il messaggio", "Pole wprowadzania wiadomości.
Możesz pisać swobodnie lub użyć powyższych przycisków,
aby automatycznie wstawić kod jako kontekst.

Ctrl+Enter — wyślij wiadomość"),
    ("Campo di ricerca. Inserisci il testo da cercare.
Puoi usare espressioni regolari se l'opzione è attiva.", "Pole wyszukiwania. Wprowadź tekst do znalezienia.
Wyrażenia regularne są obsługiwane, gdy opcja jest włączona."),
    ("Cancella cronologia", "Wyczyść historię"),
    ("Cancella tutta la cronologia della conversazione e riparte da zero.
L'AI non ricorderà i messaggi precedenti dopo questa azione.", "Czyści całą historię rozmowy i zaczyna od nowa.
AI nie będzie pamiętać poprzednich wiadomości po tej akcji."),
    ("Capitolo", "Rozdział"),
    ("Capitolo *", "Rozdział *"),
    ("Caption tabella", "Podpis tabeli"),
    ("Caption:", "Podpis:"),
    ("Carattere:", "Czcionka:"),
    ("Carica macro...", "Wczytaj makro..."),
    ("Carica su FTP", "Wyślij na FTP"),
    ("Caricamento…", "Wczytywanie…"),
    ("Caricato solo il foglio attivo: «{sheet}».
Il supporto multi-foglio non è ancora disponibile.", "Wczytano tylko aktywny arkusz: «{sheet}».
Obsługa wielu arkuszy nie jest jeszcze dostępna."),
    ("Caricato solo il primo foglio: «{sheet}».
Il supporto multi-foglio non è ancora disponibile.", "Wczytano tylko pierwszy arkusz: «{sheet}».
Obsługa wielu arkuszy nie jest jeszcze dostępna."),
    ("Cartella backup:", "Folder kopii zapasowych:"),
    ("Cartella in cui cercare i file", "Folder do przeszukania"),
    ("Cartella radice corrente", "Bieżący folder główny"),
    ("Cartella superiore", "Folder nadrzędny"),
    ("Centra", "Wyśrodkuj"),
    ("Centra orizzontalmente", "Wyśrodkuj w poziomie"),
    ("Centro", "Środek"),
    ("Cerca", "Szukaj"),
    ("Cerca (es. 'arrow', 'euro', U+20AC)…", "Szukaj (np. 'arrow', 'euro', U+20AC)…"),
    ("Cerca DOI", "Szukaj DOI"),
    ("Cerca PQ", "Szukaj w PQ"),
    ("Cerca anche nelle sottodirectory in modo ricorsivo", "Szukaj rekursywnie w podkatalogach"),
    ("Cerca automaticamente mentre digiti (debounce 300 ms).
Disattiva per cercare solo con Invio / pulsante.", "Szukaj automatycznie podczas pisania (opóźnienie 300 ms).
Wyłącz, aby szukać tylko Enter / przyciskiem."),
    ("Cerca azione...", "Szukaj akcji..."),
    ("Cerca circolare", "Zawijaj"),
    ("Cerca comando…", "Szukaj polecenia…"),
    ("Cerca e Sostituisci nei documenti aperti", "Znajdź i zastąp w otwartych dokumentach"),
    ("Cerca e Sostituisci nella directory...", "Znajdź i zastąp w katalogu..."),
    ("Cerca file aperto… (>comando  :riga  @simbolo)", "Szukaj w otwartym pliku… (>polecenie  :wiersz  @symbol)"),
    ("Cerca il testo in tutti i documenti aperti", "Szukaj tekstu we wszystkich otwartych dokumentach"),
    ("Cerca in più file in una directory.
Specifica la directory base, un pattern glob opzionale e le opzioni.", "Szukaj w wielu plikach w katalogu."),
    ("Cerca in tutti i documenti aperti", "Znajdź we wszystkich otwartych dokumentach"),
    ("Cerca in tutti i file che corrispondono al pattern glob nella directory specificata.", "Szukaj we wszystkich pasujących plikach."),
    ("Cerca nei file", "Szukaj plików"),
    ("Cerca nel documento (Ctrl+F)", "Szukaj w dokumencie (Ctrl+F)"),
    ("Cerca precedente", "Znajdź poprzedni"),
    ("Cerca ricorsivamente nelle sottodirectory.", "Szukaj rekurencyjnie w podkatalogach."),
    ("Cerca solo nel testo attualmente selezionato nell'editor.", "Szukaj tylko w zaznaczonym tekście."),
    ("Cerca solo parole intere (es: \"il\" non trova \"filo\")", "Dopasuj tylko całe słowa (np. \"ten\" nie będzie pasować do \"tenis\")"),
    ("Cerca solo parole intere (word boundary).
Es: 'foo' non trova 'foobar' né 'barfoo', ma solo 'foo' come parola isolata.", "Szukaj tylko całych słów (granica słowa).
Np: 'foo' nie pasuje do 'foobar' ani 'barfoo', tylko do samodzielnego słowa 'foo'."),
    ("Cerca su Wikipedia…", "Szukaj w Wikipedii…"),
    ("Cerca successivo", "Znajdź następny"),
    ("Cerca su…", "Szukaj w…"),
    ("Cerca un argomento nel manuale…", "Szukaj tematu w instrukcji…"),
    ("Cerca usando un'espressione regolare (regex Python)", "Szukaj przy użyciu wyrażenia regularnego (regex Pythona)"),
    ("Cerca verso il basso (↓)", "Szukaj w przód (↓)"),
    ("Cerca verso l'alto (↑)", "Szukaj wstecz (↑)"),
    ("Cerca...", "Znajdź..."),
    ("Cerca:", "Znajdź:"),
    ("Cerca: \"{query}\" — {total} occorrenz{suffix}  in {file_count} fil{file_suffix}", "Szukaj: \"{query}\" — {total} wystąpień{suffix} w {file_count} pliku{file_suffix}"),
    ("Cerca…", "Szukaj…"),
    ("Chiave di citazione:", "Klucz cytowania:"),
    ("Chiave di riferimento:", "Klucz odniesienia:"),
    ("Chiave label:", "Klucz etykiety:"),
    ("Chiavi duplicate: {keys}", "Zduplikowane klucze: {keys}"),
    ("Chiede all'AI di riscrivere il codice migliorando
leggibilità e struttura senza cambiare il comportamento.", "Prosi AI o przepisanie kodu w celu poprawy
czytelności i struktury bez zmiany jego zachowania."),
    ("Chiedi all'AI", "Zapytaj AI"),
    ("Chiedi sul file corrente", "Zapytaj o bieżący plik"),
    ("Chiedi sulla selezione", "Zapytaj o zaznaczenie"),
    ("Chiudere tutti i {count} file aperti?", "Zamknąć wszystkie {count} otwarte pliki?"),
    ("Chiudi", "Zamknij"),
    ("Chiudi (Esc)", "Zamknij (Esc)"),
    ("Chiudi gli altri", "Zamknij pozostałe"),
    ("Chiudi il tab", "Zamknij kartę"),
    ("Chiudi pannello", "Zamknij panel"),
    ("Chiudi split view", "Zamknij widok podzielony"),
    ("Chiudi tutto", "Zamknij wszystko"),
    ("ChkTeX automatico al salvataggio", "Automatyczny ChkTeX przy zapisie"),
    ("ChkTeX non disponibile: installa chktex per il linting automatico.", "ChkTeX nie jest dostępny: zainstaluj chktex, aby włączyć automatyczne lintowanie."),
    ("ChkTeX: nessun avviso", "ChkTeX: brak ostrzeżeń"),
    ("ChkTeX: {count} avvisi ({errors} errori)", "ChkTeX: {count} ostrzeżeń ({errors} błędów)"),
    ("Ci sono modifiche non salvate al profilo corrente. Chiudere senza salvare?", "Bieżący profil ma niezapisane zmiany. Zamknąć bez zapisywania?"),
    ("Cifra testo selezionato…", "Szyfruj zaznaczony tekst…"),
    ("Cifra/Decifra", "Szyfrowanie/Deszyfrowanie"),
    ("Cifratura", "Szyfrowanie"),
    ("Cifratura AES-256-GCM, ChaCha20-Poly1305, AES-256/128-CBC, 3DES, DES, XOR e Caesar cipher sul testo selezionato.", "Szyfrowanie AES-256-GCM, ChaCha20-Poly1305, AES-256/128-CBC, 3DES, DES, XOR i szyfrem Cezara na zaznaczonym tekście."),
    ("Cirillico", "Cyrylica"),
    ("Cita / Bib", "Cytuj / Bib"),
    ("Citazione", "Cytat blokowy"),
    ("Clona documento", "Klonuj dokument"),
    ("Codice generato", "Wygenerowany kod"),
    ("Codice inline", "Kod w linii"),
    ("Codice sorgente su GitHub", "Kod źródłowy na GitHub"),
    ("Codifica", "Kodowanie"),
    ("Codifica impostata a {encoding}.", "Kodowanie ustawione na {encoding}."),
    ("Codifica predefinita", "Domyślne kodowanie"),
    ("Col", "K"),
    ("Col {n}", "Kol. {n}"),
    ("Colonna (0 = disabilitata):", "Kolumna (0 = wyłączona):"),
    ("Colonna:", "Kolumna:"),
    ("Colonne", "Kolumny"),
    ("Colonne:", "Kolumny:"),
    ("Column editor…", "Edytor kolumn…"),
    ("Comando", "Polecenie"),
    ("Comando custom:", "Niestandardowe polecenie:"),
    ("Comando da eseguire (es. make test, npm run build, pytest)", "Polecenie do uruchomienia (np. make test, npm run build, pytest)"),
    ("Comando personalizzato. {DIR} viene sostituito con la cartella del file corrente.
Esempio: xterm -e 'cd {DIR}; exec zsh'", "Niestandardowe polecenie. {DIR} jest zastępowane folderem bieżącego pliku.
Przykład: xterm -e 'cd {DIR}; exec zsh'"),
    ("Commenta riga(e)", "Skomentuj wiersze"),
    ("Commenta/Decommenta riga", "Przełącz komentarz"),
    ("Commenti di revisione (changes)", "Komentarze redakcyjne (changes)"),
    ("Compila", "Kompiluj"),
    ("Compila LaTeX nell'anteprima", "Kompiluj LaTeX w podglądzie"),
    ("Compila al salvataggio", "Kompiluj przy zapisie"),
    ("Compila durante la modifica", "Kompiluj podczas edycji"),
    ("Compila e mostra", "Zbuduj i pokaż"),
    ("Compila quando cambiano file del progetto", "Kompiluj przy zmianie plików projektu"),
    ("Compila/Esegui", "Kompilacja/Uruchom"),
    ("Compilazione", "Kompilacja"),
    ("Compilazione LaTeX non riuscita:
{message}", "Kompilacja LaTeX nie powiodła się:
{message}"),
    ("Compilazione completata, ma il PDF non è stato trovato.", "Kompilacja zakończona, ale nie znaleziono pliku PDF."),
    ("Completato con successo ({seconds}s).", "Ukończono pomyślnie ({seconds}s)."),
    ("Comprimi tutto", "Zwiń wszystko"),
    ("Conferma chiusura di più file", "Potwierdź zamknięcie wielu plików"),
    ("Conferma eliminazione", "Potwierdź usunięcie"),
    ("Conferma sostituzione globale", "Potwierdź zamianę wszystkich"),
    ("Conferma sostituzione in tutti i file", "Potwierdź zamianę we wszystkich plikach"),
    ("Configurazione profilo", "Konfiguracja profilu"),
    ("Confronta con file salvato", "Różnica z zapisanym plikiem"),
    ("Confronta differenze", "Porównaj zmiany"),
    ("Confronta due testi con evidenziazione delle differenze e merge interattivo.", "Porównaj dwa teksty z podświetlaniem różnic (diff) i interaktywnym scalaniem."),
    ("Confronta e unisci…", "Porównaj i scal…"),
    ("Confronta file...", "Porównaj pliki..."),
    ("Connessione a {host}…", "Łączenie z {host}…"),
    ("Connessioni salvate", "Zapisane połączenia"),
    ("Connessioni salvate…", "Zapisane połączenia…"),
    ("Connetti", "Połącz"),
    ("Conta le celle con valore numerico
Es: =COUNT(A1:A50)", "Liczba komórek z wartością liczbową
Np: =COUNT(A1:A50)"),
    ("Conta righe", "Policz wiersze"),
    ("Conteggio", "Liczba"),
    ("Conteggio parole", "Liczba słów"),
    ("Contesto", "Kontekst"),
    ("Controlla aggiornamenti all'avvio", "Sprawdź aktualizacje przy uruchomieniu"),
    ("Controlla aggiornamenti...", "Sprawdź aktualizacje..."),
    ("Controlla chiavi duplicate", "Sprawdź zduplikowane klucze"),
    ("Controllo Ortografico", "Sprawdzanie pisowni"),
    ("Controllo ortografico attivato", "Sprawdzanie pisowni włączone"),
    ("Controllo ortografico completato.", "Sprawdzanie pisowni zakończone."),
    ("Controllo ortografico disattivato", "Sprawdzanie pisowni wyłączone"),
    ("Controllo ortografico: {count} errori rimanenti.", "Pisownia: pozostało {count} błędów."),
    ("Converte il foglio in tabella Markdown", "Konwertuj arkusz na tabelę Markdown"),
    ("Converti automaticamente virgolette in tipografiche (“”), -- in — e ... in …", "Automatycznie zamów cudzysłowy na typograficzne („”), -- na — i ... na …"),
    ("Converti automaticamente virgolette in tipografiche, trattini doppi in em dash e tre punti in ellissi", "Automatycznie konwertuje cudzysłowy, podwójne myślniki na myślnik i kropki na wielokropek"),
    ("Converti in tabella", "Konwertuj na tabelę"),
    ("Converti spazi in tab", "Konwertuj spacje na tabulacje"),
    ("Converti tab in spazi", "Konwertuj tabulacje na spacje"),
    ("Converti testo", "Konwertuj tekst"),
    ("Converti testo…", "Konwertuj tekst…"),
    ("Convertitore numeri", "Konwerter liczb"),
    ("Convertitore numeri...", "Konwerter liczb..."),
    ("Copia", "Kopiuj"),
    ("Copia a Destra ⮕", "Kopiuj w prawo ⮕"),
    ("Copia nome", "Kopiuj nazwę"),
    ("Copia nome file", "Kopiuj nazwę pliku"),
    ("Copia nome tabella", "Kopiuj nazwę tabeli"),
    ("Copia pattern", "Kopiuj wzorzec"),
    ("Copia percorso", "Kopiuj ścieżkę"),
    ("Copia percorso file", "Kopiuj ścieżkę pliku"),
    ("Correggi bug", "Napraw błąd"),
    ("Corsivo", "Kursywa"),
    ("Costo stimato per 1 milione di token in input e output.
Il costo effettivo dipende dalla lunghezza della conversazione.", "Szacunkowy koszt za 1 milion tokenów wejściowych i wyjściowych.
Rzeczywisty koszt zależy od długości rozmowy."),
    ("Crea backup al salvataggio (.bak)", "Utwórz kopię zapasową przy zapisie (.bak)"),
    ("Crea backup prima del salvataggio", "Utwórz kopię zapasową przed zapisaniem"),
    ("Crea grafico", "Utwórz wykres"),
    ("Crea periodicamente copie di backup con timestamp nella cartella specificata.
Le copie vengono nominate con data e ora per poter tornare a versioni precedenti.", "Okresowo tworzy kopie zapasowe z sygnaturą czasową w podanym folderze.
Kopie są nazwane datą i godziną, aby można było wrócić do wcześniejszych wersji."),
    ("Crea prima un gruppo con il pulsante '+Gruppo'.", "Najpierw utwórz grupę za pomocą przycisku '+Grupa'."),
    ("Crea un grafico dalla selezione corrente", "Utwórz wykres z bieżącego zaznaczenia"),
    ("Creato:", "Utworzono:"),
    ("Creazione fallita:
{error}", "Tworzenie folderu nie powiodło się:
{error}"),
    ("Creazione file fallita:
{error}", "Tworzenie pliku nie powiodło się:
{error}"),
    ("Cronologia", "Historia"),
    ("Cronologia appunti", "Historia schowka"),
    ("Cronologia appunti: mantiene gli ultimi 50 testi copiati con anteprima, ricerca e incolla rapido nell'editor.", "Historia schowka: przechowuje 50 ostatnio skopiowanych tekstów z podglądem, wyszukiwaniem i szybkim wklejaniem."),
    ("Cronologia della conversazione con l'AI.", "Historia rozmowy z AI."),
    ("Da quale tema:", "Z którego motywu:"),
    ("Database", "Baza danych"),
    ("Database:", "Baza danych:"),
    ("Decifra testo selezionato…", "Deszyfruj zaznaczony tekst…"),
    ("Decifratura", "Deszyfrowanie"),
    ("Decifratura fallita:
{error}

Verifica password e algoritmo.", "Deszyfrowanie nie powiodło się:
{error}

Sprawdź hasło i algorytm."),
    ("Decimale", "Dziesiętny"),
    ("Decimale:", "Dziesiętny:"),
    ("Decommenta riga(e)", "Odkomentuj wiersze"),
    ("Default", "Domyślny"),
    ("Destra:", "Prawa:"),
    ("Dettagli connessione", "Szczegóły połączenia"),
    ("Deviazione standard", "Odchylenie standardowe"),
    ("Diacritici", "Znaki diakrytyczne"),
    ("Diagnostica", "Diagnostyka"),
    ("Didascalia (opzionale)", "Podpis (opcjonalny)"),
    ("Didascalia breve (per il sommario figure)", "Krótki podpis (dla spisu rysunków)"),
    ("Didascalia:", "Podpis:"),
    ("Differenze trovate: {n}", "Znaleziono różnice: {n}"),
    ("Dimensione", "Rozmiar"),
    ("Dimensione font", "Rozmiar czcionki"),
    ("Dimensione tab", "Rozmiar tabulacji"),
    ("Dimensione tab:", "Rozmiar tab:"),
    ("Dimensione testo", "Rozmiar tekstu"),
    ("Dimensione:", "Rozmiar:"),
    ("Diminuisci indentazione", "Zmniejsz wcięcie"),
    ("Directory base da cui partire con la ricerca.
Usa il pulsante … per sfogliare.", "Katalog bazowy do wyszukiwania."),
    ("Directory di lavoro", "Katalog roboczy"),
    ("Directory padre", "Katalog nadrzędny"),
    ("Directory remota:", "Zdalny katalog:"),
    ("Directory:", "Katalog:"),
    ("Disabilita", "Wyłącz"),
    ("Disabilitata", "Wyłączona"),
    ("Disconnesso", "Rozłączono"),
    ("Disconnetti", "Rozłącz"),
    ("Disinstalla", "Odinstaluj"),
    ("Distingui maiuscole/minuscole", "Rozróżniaj wielkość liter"),
    ("Dividi l'editor trascinando i file sui bordi", "Dziel edytor przez przeciąganie plików na krawędzie"),
    ("Dividi vista (sinistra/destra)", "Widok podzielony (lewo/prawo)"),
    ("Dividi vista (sopra/sotto)", "Widok podzielony (góra/dół)"),
    ("Dizionari API per linguaggio", "Słowniki API języka"),
    ("Documento", "Dokument"),
    ("Documento / Riga", "Dokument / Wiersz"),
    ("Dominio/Workgroup:", "Domena/Grupa robocza:"),
    ("Doppio clic per incollare nell'editor", "Kliknij dwukrotnie, aby wkleić do edytora"),
    ("Doppio clic su una cella per modificarla: verrà generato e applicato un UPDATE.", "Kliknij dwukrotnie komórkę, aby ją edytować: zostanie wygenerowany i zastosowany UPDATE."),
    ("Download Jodit fallito:
{exc}

Controlla la connessione internet.", "Pobieranie Jodit nie powiodło się:
{exc}

Sprawdź swoje połączenie z internetem."),
    ("Download editor Jodit in corso…", "Pobieranie edytora Jodit…"),
    ("Download fallito:
{error}", "Pobieranie nie powiodło się:
{error}"),
    ("Download {path}…", "Pobieranie {path}…"),
    ("Driver mancante", "Brak sterownika"),
    ("Ebraico", "Hebrajski"),
    ("Editor", "Edytor"),
    ("Editor Rich Text", "Edytor Rich Text"),
    ("Editor scorciatoie...", "Edytor skrótów klawiszowych..."),
    ("Editor tema non disponibile in questa versione.", "Edytor motywów niedostępny w tej wersji."),
    ("Editor tiling", "Editor mozaikowy"),
    ("Elenco dei comandi...", "Lista poleceń..."),
    ("Elenco {path}…", "Lista {path}…"),
    ("Elimina", "Usuń"),
    ("Elimina colonna", "Usuń kolumnę"),
    ("Elimina i file ausiliari del progetto corrente", "Usuwa pliki pomocnicze bieżącego projektu"),
    ("Elimina le righe selezionate", "Usuń zaznaczone wiersze"),
    ("Elimina profilo", "Usuń profil"),
    ("Elimina riga", "Usuń wiersz"),
    ("Elimina sessione", "Usuń sesję"),
    ("Eliminare definitivamente \"{name}\"?", "Trwale usunąć \"{name}\"?"),
    ("Eliminare il profilo «{name}»?", "Usunąć profil «{name}»?"),
    ("Eliminare la connessione \"{name}\"?", "Czy na pewno usunąć połączenie \"{name}\"?"),
    ("Eliminare la sessione '{name}'?", "Usunąć sesję '{name}'?"),
    ("Eliminare {kind} '{name}'?
L'operazione non è reversibile.", "Usunąć {kind} '{name}'?
Tej operacji nie można cofnąć."),
    ("Eliminare «{name}» dal server?", "Usunąć «{name}» z serwera?"),
    ("Eliminazione fallita:
{error}", "Usuwanie nie powiodło się:
{error}"),
    ("Emoji comuni", "Popularne emoji"),
    ("Emoji viso/persone", "Emoji: Twarze i ludzie"),
    ("Encoding e fine riga", "Kodowanie i końcówki wierszy"),
    ("Encoding predefinito:", "Domyślne kodowanie:"),
    ("Entità", "Encja"),
    ("Errore", "Błąd"),
    ("Errore caricamento foglio", "Błąd ładowania arkusza"),
    ("Errore caricamento plugin \"{name}\":
{error}", "Błąd wczytywania wtyczki \"{name}\":
{error}"),
    ("Errore cifratura", "Błąd szyfrowania"),
    ("Errore connessione", "Błąd połączenia"),
    ("Errore decifratura", "Błąd deszyfrowania"),
    ("Errore di connessione:
{error}", "Błąd połączenia:
{error}"),
    ("Errore di lettura: {error}", "Błąd odczytu: {error}"),
    ("Errore download", "Błąd pobierania"),
    ("Errore export", "Błąd eksportu"),
    ("Errore lettura directory", "Błąd odczytu katalogu"),
    ("Errore nel salvare {path}: {error}", "Błąd podczas zapisywania {path}: {error}"),
    ("Errore precedente", "Poprzedni błąd"),
    ("Errore salvataggio", "Błąd zapisu"),
    ("Errore sincronizzazione: {error}", "Błąd synchronizacji: {error}"),
    ("Errore sostituzione: {error}", "Błąd zastępowania: {error}"),
    ("Errore successivo", "Następny błąd"),
    ("Errore:", "Błąd:"),
    ("Errore: {error}", "Błąd: {error}"),
    ("Errori", "Błędy"),
    ("Errori di compilazione", "Błędy kompilacji"),
    ("Errori rimanenti: {count}", "Pozostałe błędy: {count}"),
    ("Errori unificati (LSP + Build)", "Ujednolicone błędy (LSP + Build)"),
    ("Es. «Mostra i 10 clienti con più ordini nell'ultimo mese»", "Np. «Pokaż 10 klientów z największą liczbą zamówień w ostatnim miesiącu»"),
    ("Esadecimale", "Szesnastkowy"),
    ("Esadecimale:", "Szesnastkowy:"),
    ("Esci", "Zakończ"),
    ("Esci senza distrazioni", "Wyjdź bez rozpraszania"),
    ("Esecuzione…", "Wykonywanie…"),
    ("Esegue automaticamente makeindex, makeglossaries e nomencl durante Build", "Automatycznie uruchamiaj makeindex, makeglossaries i nomencl podczas builda"),
    ("Esegui", "Uruchom"),
    ("Esegui (F5)", "Uruchom (F5)"),
    ("Esegui automaticamente i tool ausiliari LaTeX", "Uruchamiaj automatycznie narzędzia pomocnicze LaTeX"),
    ("Esegui automaticamente il build al salvataggio del file", "Automatycznie uruchamiaj polecenie build podczas zapisywania pliku"),
    ("Esegui il build LaTeX dopo una breve pausa nella digitazione", "Uruchom kompilację LaTeX po krótkiej pauzie podczas pisania"),
    ("Esegui macro", "Odtwórz makro"),
    ("Esegui macro N volte", "Uruchom makro N razy"),
    ("Esegui macro N volte...", "Uruchom makro N razy..."),
    ("Esegui prima una ricerca.", "Najpierw uruchom wyszukiwanie."),
    ("Esegui una ricerca nel documento aperto nell'editor corrente.
I risultati trovati vengono elencati nell'albero qui sotto.
Puoi scegliere la modalità: testo normale, espressione regolare (.*) o SQL LIKE (%LIKE%).
Premere Invio o il pulsante 'Cerca' per avviare la ricerca.", "Przeszukaj otwarty dokument w edytorze.
Wyniki zostaną wyświetlone w drzewie poniżej.
Wybierz tryb: zwykły tekst, wyrażenie regularne (.*) lub SQL LIKE (%LIKE%).
Naciśnij Enter lub przycisk 'Szukaj', aby rozpocząć."),
    ("Espandi tutto", "Rozwiń wszystko"),
    ("Esporta PDF", "Eksportuj jako PDF"),
    ("Esporta anteprima come HTML...", "Eksportuj podgląd jako HTML..."),
    ("Esporta come HTML", "Eksportuj jako HTML"),
    ("Esporta come PDF", "Eksportuj jako PDF"),
    ("Esporta come PDF Formattato", "Eksportuj jako sformatowany PDF"),
    ("Esporta come…", "Eksportuj jako…"),
    ("Esporta il foglio corrente come PDF", "Eksportuj bieżący arkusz jako PDF"),
    ("Esporta risultati", "Eksportuj wyniki"),
    ("Esporta tabella…", "Eksportuj tabelę…"),
    ("Esporta tema JSON...", "Eksportuj motyw JSON..."),
    ("Esportate {n} righe", "Wyeksportowano {n} wierszy"),
    ("Esportazione PDF fallita.", "Eksport PDF nie powiódł się."),
    ("Esportazione come testo semplice, la formattazione andrà persa. Continuare?", "Eksport jako zwykły tekst, formatowanie zostanie utracone. Kontynuować?"),
    ("Esportazione completata: {path}", "Eksport zakończony: {path}"),
    ("Espressione regolare", "Wyrażenie regularne"),
    ("Espressione regolare (Python re):
  .       qualsiasi carattere
  \\d      cifra  |  \\w  parola  |  \\s  spazio
  *       0 o più  |  +  1 o più  |  ?  0 o 1
  ^       inizio riga  |  $  fine riga
  [abc]   classe caratteri  |  [^abc]  negazione
  (...)   gruppo  |  (?:...)  gruppo non catturante
  \\1      riferimento al gruppo 1
  a|b     alternativa (a oppure b)
  \\b      confine di parola

Nel campo Sostituisci: \\1 \\2 ... per i gruppi catturati", "Wyrażenie regularne (Python re):
  .       dowolny znak
  \\d      cyfra  |  \\w  znak słowa  |  \\s  spacja
  * 0 lub więcej  |  +  1 lub więcej  |  ?  0 lub 1
  ^       początek wiersza  |  $  koniec wiersza
  [abc]   klasa znaków  |  [^abc]  negacja
  (...)   grupa  |  (?:...)  grupa nieprzechwytująca
  \\1      odwołanie do grupy 1
  a|b     alternatywa (a lub b)
  \\b      granica słowa

W polu Zastąp: \\1 \\2 ... dla przechwyconych grup"),
    ("Espressione regolare non valida:
{error}", "Nieprawidłowe wyrażenie regularne:
{error}"),
    ("Espressione regolare per catturare errori dall'output del compilatore. Usa gruppi di cattura: il primo gruppo () deve essere il percorso del file, il secondo il numero di riga. Es: File \"([^\"]+)\", line (\\d+)", "Wyrażenie regularne do przechwytywania błędów kompilatora. Grupy: pierwsza () = ścieżka pliku, druga = numer linii. Np.: File \"([^\"]+)\", line (\\d+)"),
    ("Estendi a coprire due colonne (figure*)", "Rozciągnij na dwie kolumny (figure*)"),
    ("Estensioni file:", "Rozszerzenia pliku:"),
    ("Etichetta (\\label):", "Etykieta (\\label):"),
    ("Evidenzia in {color} (Ctrl+{num})", "Podświetl na {color} (Ctrl+{num})"),
    ("Evidenzia tutte le occorrenze nel documento", "Podświetl wszystkie wystąpienia w dokumencie"),
    ("Evidenziazione automatica parola", "Inteligentne podświetlanie słów"),
    ("F5 = esegui  |  Ctrl+Enter = esegui selezione", "F5 = uruchom  |  Ctrl+Enter = uruchom zaznaczenie"),
    ("Fallito", "Niepowodzenie"),
    ("Famiglia:", "Rodzina:"),
    ("Ferma", "Zatrzymaj"),
    ("Ferma registrazione", "Zatrzymaj nagrywanie"),
    ("File / Riga", "Plik / Wiersz"),
    ("File B (Destra / Modificato)", "Plik B (Prawy / Zmodyfikowany)"),
    ("File BibTeX formattato.", "Plik BibTeX sformatowany."),
    ("File BibTeX ordinato.", "Plik BibTeX posortowany."),
    ("File Browser", "Przeglądarka plików"),
    ("File immagine:", "Plik obrazu:"),
    ("File non trovato: {path}", "Plik nie znaleziony: {path}"),
    ("File recenti", "Ostatnie pliki"),
    ("File ricaricato dal disco.", "Plik przeładowany z dysku."),
    ("Filtra chiavi…", "Filtruj klucze…"),
    ("Filtra funzioni…", "Filtruj funkcje…"),
    ("Filtra live i risultati già presenti nell'albero, senza eseguire una nuova ricerca.
È un filtro secondario: mostra solo le righe che corrispondono al testo inserito.
Support modalità grep (AND/NOT), regexp Python e SQL LIKE.", "Filtruj wyniki na żywo już wyświetlone w drzewie, bez ponownego wyszukiwania.
To jest filtr pomocniczy: pokazuje tylko wiersze pasujące do wprowadzonego tekstu.
Obsługuje tryby grep (AND/NOT), regex Pythona i SQL LIKE."),
    ("Filtra usando espressione regolare (regex)", "Filtruj przy użyciu wyrażenia regularnego (regex)"),
    ("Filtra:", "Filtruj:"),
    ("Filtra…", "Filtruj…"),
    ("Filtro file (es: *.py;*.txt). Separa più pattern con punto e virgola.", "Filtr plików (np. *.py;*.txt). Oddziel wiele wzorców średnikiem."),
    ("Filtro file:", "Filtr plików:"),
    ("Filtro rapido sui risultati già trovati (live, mentre digiti).

Modalità grep (default):
  Parole separate da spazio = AND (tutte devono essere presenti)
  -parola o !parola = NOT (esclude le righe con quella parola)
  Es: 'error -warning' → righe con 'error' ma senza 'warning'
  Es: 'foo bar' → righe che contengono sia 'foo' che 'bar'

Modalità .* (regexp Python):
  Usa espressioni regolari Python standard
  Es: '^def ' trova righe che iniziano con 'def '

Modalità %LIKE% (SQL LIKE):
  % = qualsiasi sequenza, _ = un carattere
  Es: '%Error%' trova tutto ciò che contiene 'Error'", "Szybki filtr dla już znalezionych wyników (na żywo w trakcie pisania).

Tryb grep (domyślny):
  Słowa oddzielone spacją = AND (wszystkie muszą występować)
  -słowo lub !słowo = NOT (wyklucza wiersze z tym słowem)
  Np: 'error -warning' → wiersze z 'error', ale bez 'warning'
  Np: 'foo bar' → wiersze zawierające zarówno 'foo', jak i 'bar'

Tryb .* (regex Pythona):
  Użyj standardowych wyrażeń regularnych Pythona
  Np: '^def ' znajduje wiersze zaczynające się od 'def '

Tryb %LIKE% (SQL LIKE):
  % = dowolny ciąg, _ = jeden znak
  Np: '%Error%' znajduje wszystko, co zawiera 'Error'"),
    ("Fine", "Koniec"),
    ("Fine ambiente", "Zakończ środowisko"),
    ("Fine riga", "Końcówki wierszy"),
    ("Fine riga predefinita", "Domyślne końcówki wierszy"),
    ("Fine riga predefinita:", "Domyślne końcówki wierszy:"),
    ("Finestre", "Okna"),
    ("Fissa", "Przypnij"),
    ("Fissa questo file per mantenerlo nella lista dei file recenti", "Przypnij ten plik, aby zachować go na liście ostatnich plików"),
    ("Focus paragrafo", "Fokus akapitu"),
    ("Focus paragrafo corrente (attenua il resto)", "Fokus akapitu (przyćmienie reszty)"),
    ("Foglio di calcolo", "Arkusz kalkulacyjny"),
    ("Font", "Czcionka"),
    ("Formato", "Format"),
    ("Formato:", "Format:"),
    ("Formatta", "Formatuj"),
    ("Formatta Testo", "Formatuj tekst"),
    ("Formatta documento", "Formatuj dokument"),
    ("Formatta documento (LSP)", "Formatuj dokument (LSP)"),
    ("Formatta file .bib", "Sformatuj plik .bib"),
    ("Formatta selezione", "Formatuj zaznaczenie"),
    ("Formula LaTeX:", "Formuła LaTeX:"),
    ("Formula matematica", "Formuła matematyczna"),
    ("Forza questo profilo come attivo per il file corrente,
indipendentemente dall'estensione.", "Wymuś ten profil jako aktywny dla bieżącego pliku,
niezależnie od jego rozszerzenia."),
    ("Frasi per paragrafo:", "Zdania na akapit:"),
    ("Frecce", "Strzałki"),
    ("Frequenza parole...", "Częstotliwość słów..."),
    ("Function List", "Lista funkcji"),
    ("Genera", "Generuj"),
    ("Genera DROP TABLE", "Generuj DROP TABLE"),
    ("Genera INSERT", "Generuj INSERT"),
    ("Genera PDF", "Generuj PDF"),
    ("Genera chiave", "Generuj klucz"),
    ("Genera chiave da autore + anno (es. Einstein1905)", "Generuj klucz z autora + roku (np. Einstein1905)"),
    ("Genera codice formula", "Generuj kod formuły"),
    ("Genera codice tabella", "Generuj kod tabeli"),
    ("Genera testo segnaposto (Lorem Ipsum)…", "Wstaw tekst zastępczy (Lorem Ipsum)…"),
    ("Genera una docstring professionale (parametri, return,
esempi) per la funzione o classe selezionata.", "Generuje profesjonalny docstring (parametry, zwracane wartości,
przykłady) dla zaznaczonej funkcji lub klasy."),
    ("Generatore testo segnaposto", "Generator tekstu zastępczego"),
    ("Generazione…", "Generowanie…"),
    ("Gestione driver", "Menedżer sterowników"),
    ("Gestione driver…", "Zarządzaj sterownikami…"),
    ("Gestione plugin...", "Menedżer wtyczek..."),
    ("Gestione progetti", "Menedżer projektów"),
    ("Gestione sessioni", "Menedżer sesji"),
    ("Gestione sessioni...", "Menedżer sesji..."),
    ("Git Blame inline (autore per riga)", "Git Blame inline (autor na wiersz)"),
    ("Giù", "Dół"),
    ("Giù:", "Dół:"),
    ("Grassetto", "Pogrubienie"),
    ("Greco e Copto", "Grecki i koptyjski"),
    ("Hex MAIUSC:", "Hex WIELKIE:"),
    ("Hex minusc:", "Hex małe:"),
    ("I buffer sono identici.", "Bufory są identyczne."),
    ("I risultati appariranno qui dopo l'esecuzione della query.", "Wyniki pojawią się tutaj po wykonaniu zapytania."),
    ("INS", "WER"),
    ("IPA / Fonetica", "IPA / Fonetyka"),
    ("Ignora", "Ignoruj"),
    ("Ignora maiuscole (i)", "Ignoruj wielkość liter (i)"),
    ("Il PDF sembra vuoto o non creato:
{path}", "Plik PDF wydaje się pusty lub nie został utworzony:
{path}"),
    ("Il cambio lingua sarà applicato al riavvio dell'applicazione.", "Zmiana języka zostanie zastosowana po ponownym uruchomieniu aplikacji."),
    ("Il cestino non è disponibile. L'elemento selezionato sarà eliminato definitivamente.", "Kosz jest niedostępny. Wybrany element zostanie trwale usunięty."),
    ("Il documento non è stato modificato.", "Dokument nie został zmodyfikowany."),
    ("Il file \"{name}\" ha modifiche non salvate.
Salvare prima di chiudere?", "Plik \"{name}\" ma niezapisane zmiany.
Zapisać przed zamknięciem?"),
    ("Il file \"{name}\" è stato eliminato dal disco. Cosa vuoi fare?", "Plik \"{name}\" został usunięty z dysku. Co chcesz zrobić?"),
    ("Il file \"{name}\" è stato modificato da un altro programma. Cosa vuoi fare?", "Plik \"{name}\" został zmodyfikowany przez inny program. Co chcesz zrobić?"),
    ("Il file \"{name}\" è stato modificato esternamente.
Ricaricare?", "Plik \"{name}\" został zmodyfikowany zewnętrznie.
Odświeżyć?"),
    ("Il file '{name}' esiste già.", "Plik '{name}' już istnieje."),
    ("Il file PDF sembra vuoto o non è stato creato:
{path}", "Plik PDF wydaje się być pusty o non è stato creato:
{path}"),
    ("Il file contiene {count} fogli.
Scegli il foglio da aprire:", "Plik zawiera {count} arkuszy.
Wybierz arkusz do otwarcia:"),
    ("Il file corrente non è stato aperto tramite FTP Browser.", "Bieżący plik nie został otwarty przez Przeglądarkę FTP."),
    ("Il file non è ancora salvato localmente.", "Plik nie został jeszcze zapisany lokalnie."),
    ("Il file è in modalità sola lettura.", "Plik jest w trybie tylko do odczytu."),
    ("Il foglio '{name}' ha modifiche non salvate.
Salvare prima di chiudere?", "Karta '{name}' ma niezapisane zmiany.
Zapisać przed zamknięciem?"),
    ("Il formatter ha segnalato un errore:

{err}", "Formater zgłosił błąd:

{err}"),
    ("Il profilo «{name}» è built-in e non può essere eliminato.", "Profil «{name}» jest wbudowany i nie można go usunąć."),
    ("Il progetto ha modifiche non salvate. Salvare?", "Projekt ma niezapisane zmiany. Zapisać?"),
    ("Immagine", "Obraz"),
    ("Immagini (*.png *.jpg *.jpeg *.gif *.svg *.webp);;Tutti i file (*)", "Obrazy (*.png *.jpg *.jpeg *.gif *.svg *.webp);;Wszystkie pliki (*)"),
    ("Immagini (*.png *.jpg *.jpeg *.pdf *.eps *.svg *.gif);;Tutti i file (*)", "Obrazy (*.png *.jpg *.jpeg *.pdf *.eps *.svg *.gif);;Wszystkie pliki (*)"),
    ("Immagini PNG (*.png);;JPEG (*.jpg *.jpeg);;Tutti i file (*)", "Obrazy PNG (*.png);;JPEG (*.jpg *.jpeg);;Wszystkie pliki (*)"),
    ("Importa", "Importuj"),
    ("Importa colori", "Importuj kolory"),
    ("Importa colori da...", "Importuj kolory z..."),
    ("Importa tema JSON...", "Importuj motyw JSON..."),
    ("Importa: {name}", "Importuj: {name}"),
    ("Impossibile aprire il file:
{error}", "Nie można otworzyć pliku:
{error}"),
    ("Impossibile aprire il file:
{err}", "Nie można otworzyć pliku:
{err}"),
    ("Impossibile aprire il progetto:
{error}", "Nie można otworzyć projektu:
{error}"),
    ("Impossibile aprire il terminale: {error}", "Nie można otworzyć terminala: {error}"),
    ("Impossibile avviare i giochi:", "Nie udało się uruchomić gier:"),
    ("Impossibile caricare la sessione '{name}'.", "Nie można wczytać sesji '{name}'."),
    ("Impossibile controllare gli aggiornamenti al momento.
Verifica la tua connessione o riprova più tardi.

Dettaglio: {error}", "Nie można teraz sprawdzić aktualizacji.
Sprawdź połączenie z siecią o o spróbuj ponownie później.

Szczegóły: {error}"),
    ("Impossibile esportare il tema.", "Nie można wyeksportować motywu."),
    ("Impossibile importare il tema.", "Nie można zaimportować motywu."),
    ("Impossibile leggere il file:
{path}

Errore: {error}", "Nie można odczytać pliku:
{path}

Błąd: {error}"),
    ("Impossibile montare la share:

{error}

Suggerimenti:
• Linux: sudo apt install cifs-utils
• Verifica host, share, credenziali e firewall (porta 445)", "Nie można zamontować udziału:

{error}

Wskazówki:
• Linux: sudo apt install cifs-utils
• Sprawdź host, udział, dane uwierzytelniające i zaporę (port 445)"),
    ("Impossibile ricaricare: {error}", "Nie można przeładować: {error}"),
    ("Impossibile rilevare la codifica del file. Verrà usato UTF-8.", "Nie można wykryć kodowania pliku. Zostanie użyte UTF-8."),
    ("Impossibile salvare il file:
{path}

Errore: {error}", "Nie można zapisać pliku:
{path}

Błąd: {error}"),
    ("Impossibile salvare l'immagine in: {path}", "Nie można zapisać obrazu do: {path}"),
    ("Impossibile salvare la sessione.", "Nie można zapisać sesji."),
    ("Impossibile salvare:
{error}", "Nie można zapisać:
{error}"),
    ("Impossibile spostare la sezione.", "Nie można przenieść sekcji."),
    ("Imposta cartella di confronto", "Ustaw folder porównania"),
    ("Imposta codifica", "Ustaw kodowanie"),
    ("Imposta come attivo", "Ustaw jako aktywny"),
    ("Imposta come cartella radice", "Ustaw jako folder główny"),
    ("Imposta fine riga", "Ustaw końcówki wierszy"),
    ("Imposta tipo di file", "Ustaw typ pliku"),
    ("Impostazioni Ricerca Web", "Ustawienia wyszukiwania w sieci"),
    ("Impostazioni Ricerca Web…", "Ustawienia wyszukiwania w sieci…"),
    ("Impostazioni pagina", "Ustawienia strony"),
    ("Includi file e directory nascosti (che iniziano con .).", "Uwzględnij ukryte pliki i katalogi."),
    ("Includi riga di intestazione", "Dołącz wiersz nagłówka"),
    ("Incolla", "Wklej"),
    ("Incolla immagine in LaTeX…", "Wklej obraz jako LaTeX…"),
    ("Incolla qui il testo su cui testare la regex...", "Wklej tutaj tekst do przetestowania wyrażenia regularnego..."),
    ("Indentazione", "Wcięcie"),
    ("Indentazione intelligente", "Inteligentne wcięcie"),
    ("Indietro", "Do tyłu"),
    ("Info", "Informacja"),
    ("Informazioni di sistema", "Informacje o systemie"),
    ("Informazioni su NotePadPQ...", "O NotePadPQ..."),
    ("Informazioni su Qt...", "O Qt..."),
    ("Ingrandisci", "Powiększ"),
    ("Inizio", "Początek"),
    ("Inizio ambiente", "Rozpocznij środowisko"),
    ("Input:", "Wejście:"),
    ("Inserire il nome della share SMB.", "Proszę podać nazwę udziału SMB."),
    ("Inserire l'host.", "Proszę podać hosta."),
    ("Inserire una password.", "Wprowadź hasło."),
    ("Inserisce l'intero file aperto come contesto nel campo di input,
poi sposta il cursore alla fine così puoi scrivere la domanda.

Usa questo pulsante quando vuoi chiedere qualcosa sul file corrente,
ad esempio: «Spiega questa funzione» o «Ci sono bug qui?»", "Wstawia cały otwarty plik jako kontekst w polu wprowadzania,
a następnie przenosi kursor na koniec, abyś mógł napisać swoje pytanie.

Użyj tego przycisku, gdy chcesz zapytać o bieżący plik,
na przykład: «Wyjaśnij tę funkcję» lub «Czy są tu jakieś błędy?»"),
    ("Inserisce solo il testo selezionato nell'editor come contesto.
Se non c'è nulla di selezionato, usa tutto il file.

Seleziona una funzione o un blocco, poi clicca qui
e scrivi la domanda specifica su quel frammento.", "Wstawia jako kontekst tylko zaznaczony tekst z edytora.
Jeśli nic nie jest zaznaczone, używa całego pliku.

Zaznacz funkcję lub blok kodu, następnie kliknij tutaj
i napisz konkretne pytanie dotyczące tego fragmentu."),
    ("Inserisci", "Wstaw"),
    ("Inserisci \\bibliography{…}", "Wstaw \\bibliography{…}"),
    ("Inserisci colonna a destra", "Wstaw kolumnę z prawej"),
    ("Inserisci colonna a sinistra", "Wstaw kolumnę z lewej"),
    ("Inserisci colore:", "Wprowadź kolor:"),
    ("Inserisci data/ora", "Wstaw datę/godzinę"),
    ("Inserisci file…", "Wstaw plik…"),
    ("Inserisci funzione…
Mostra l'elenco delle funzioni disponibili", "Wstaw funkcję…
Pokazuje listę dostępnych funkcji"),
    ("Inserisci il testo da cercare nel documento aperto nell'editor corrente.

In modalità TEXT la ricerca è intelligente (AND/NOT):
  jira prob        → righe con ENTRAMBE le parole (AND)
  jira -prob       → righe con 'jira' ma NON 'prob' (-parola o !parola = NOT)
  java error null  → righe con tutte e 3 le parole

Nota: usa .* per cercare letterali come '-v' o '!important'

Altre modalità (menu a discesa):
• .* — espressione regolare Python (es: \\bfoo\\b, [A-Z]+, foo.*bar)
• %LIKE% — sintassi SQL LIKE (% = qualsiasi sequenza, _ = un carattere; es: %foo%)

Opzioni:
• Aa — distingue maiuscole/minuscole
• \\b — solo parole intere

Premere Invio o il pulsante 'Cerca' per avviare.", "Wprowadź tekst do wyszukania w aktualnie otwartym dokumencie.

W trybie TEKSTOWYM wyszukiwanie jest inteligentne (AND/NOT):
  jira prob        → wiersze zawierające OBA słowa (AND)
  jira -prob       → wiersze z 'jira', ale BEZ 'prob' (-słowo lub !słowo = NOT)
  java error null  → wiersze zawierające wszystkie 3 słowa

Uwaga: przełącz się na tryb .*, aby szukać literałów takich jak '-v' czy '!important'

Inne tryby (lista rozwijana):
• .* — Wyrażenie regularne Pythona (np. \\bfoo\\b, [A-Z]+, foo.*bar)
• %LIKE% — Składnia SQL LIKE (% = dowolny ciąg, _ = jeden znak; np. %foo%)

Opcje:
• Aa — rozróżnianie wielkości liter
• \\b — tylko całe słowa

Naciśnij Enter lub przycisk 'Szukaj', aby rozpocząć."),
    ("Inserisci il testo sostitutivo nel campo qui sopra.", "Wprowadź tekst zastępujący w polu powyżej."),
    ("Inserisci immagine", "Wstaw obraz"),
    ("Inserisci immagine…", "Wstaw obraz…"),
    ("Inserisci in un ambiente figure", "Wstaw w środowisku figure"),
    ("Inserisci link", "Wstaw łącze"),
    ("Inserisci nel documento", "Wstaw do dokumentu"),
    ("Inserisci nell'editor", "Wstaw do edytora"),
    ("Inserisci nome e URL. Usa {query} come segnaposto per la parola cercata.
Esempio: https://example.com/search?q={query}", "Wprowadź nazwę i URL. Użyj {query} jako symbolu zastępczego dla wyszukiwanego słowa.
Przykład: https://example.com/search?q={query}"),
    ("Inserisci numeri incrementali", "Wstaw liczby przyrostowe"),
    ("Inserisci prima un percorso di directory.", "Najpierw wprowadź ścieżkę katalogu."),
    ("Inserisci riferimento all'etichetta precedente", "Wstaw odniesienie do poprzedniej etykiety"),
    ("Inserisci riferimento all'etichetta successiva", "Wstaw odniesienie do następnej etykiety"),
    ("Inserisci riga sopra", "Wstaw wiersz powyżej"),
    ("Inserisci riga sotto", "Wstaw wiersz poniżej"),
    ("Inserisci tabella…", "Wstaw tabelę…"),
    ("Inserisci un DOI (es. 10.1000/xyz) per caricare
automaticamente i dati bibliografici da Crossref.", "Wprowadź DOI (np. 10.1000/xyz) aby pobrać
dane bibliograficzne z Crossref."),
    ("Inserisci un nome per la connessione.", "Wprowadź nazwę połączenia."),
    ("Inserisci un numero di riga", "Wprowadź numer wiersza"),
    ("Inserisci wikilink Markdown", "Wstaw wikilink Markdown"),
    ("Inserisci/aggiorna indice Markdown", "Wstaw/zaktualizuj spis treści Markdown"),
    ("Inserisci/includi File", "Wstaw/dołącz plik"),
    ("Installa", "Zainstaluj"),
    ("Installa driver selezionato", "Zainstaluj wybrany sterownik"),
    ("Installa htmldocx o python-docx per salvare in DOCX:
pip install htmldocx", "Zainstaluj htmldocx lub python-docx, aby zapisać jako DOCX:
pip install htmldocx"),
    ("Intera pagina", "Cała strona"),
    ("Intero documento", "Cały dokument"),
    ("Interrompi", "Zatrzymaj"),
    ("Interrotto", "Przerwano"),
    ("Interrotto dall'utente.", "Zatrzymano przez użytkownika."),
    ("Interruzione riga", "Wstaw podział wiersza"),
    ("Intervallo in minuti tra un backup automatico e il successivo.
Valori bassi aumentano la protezione ma producono più file.", "Odstęp w minutach między automatycznymi kopiami zapasowymi.
Niższe wartości zwiększają ochronę, ale tworzą więcej plików."),
    ("Intervallo:", "Interwał:"),
    ("Intestazione", "Nagłówek"),
    ("Intestazione (header)", "Nagłówek"),
    ("Intestazione 1", "Nagłówek 1"),
    ("Intestazione 2", "Nagłówek 2"),
    ("Intestazione 3", "Nagłówek 3"),
    ("Invia all'AI", "Wyślij do AI"),
    ("Invia il codice selezionato (o il file) con la richiesta
di spiegarlo in modo chiaro e dettagliato.", "Wysyła zaznaczony kod (lub plik) z prośbą
o jasne i szczegółowe wyjaśnienie jego działania."),
    ("Invia il log di compilazione all'AI per analisi", "Wyślij log kompilacji do AI w celu analizy"),
    ("Invia il messaggio all'AI e attendi la risposta.
Scorciatoia: Ctrl+Invio dal campo di input.", "Wyślij wiadomość do AI i poczekaj na odpowiedź.
Skrót: Ctrl+Enter z pola wprowadzania."),
    ("Istruzione:", "Instrukcja:"),
    ("Italiano", "Polski"),
    ("Jodit non disponibile. Usa Plugin → Editor Rich Text → Scarica dipendenze.", "Jodit jest niedostępny. Użyj Wtyczki → Edytor Rich Text → Pobierz zależności."),
    ("Jodit scaricato con successo.", "Jodit pobrany pomyślnie."),
    ("Jodit è già disponibile.", "Jodit jest już dostępny."),
    ("L  —  sinistra adattiva  [tabulary]", "L  —  adaptacyjnie lewo  [tabulary]"),
    ("L'UPDATE avrebbe modificato {n} righe (atteso 1); annullato.", "UPDATE zmieniłby {n} wierszy (oczekiwano 1); przerwano."),
    ("L'apertura di file .doc, .docx e .odt potrebbe non preservare tutta la formattazione originale.
Tabelle complesse, stili, immagini e altre strutture potrebbero essere alterate o perdute.
Lo stesso vale per il salvataggio.", "Otwieranie plików .doc, .docx i .odt może nie zachować całego oryginalnego formatowania.
Złożone tabele, style, obrazy i inne struktury mogą zostać zmienione lub utracone.
To samo dotyczy zapisywania."),
    ("LSP (Language Server Protocol, se installato)", "LSP (Language Server Protocol, jeśli zainstalowany)"),
    ("La cartella '{name}' esiste già.", "Folder '{name}' już istnieje."),
    ("La ricerca distingue maiuscole e minuscole (es: \"Ciao\" ≠ \"ciao\")", "Wyszukiwanie z uwzględnieniem wielkości liter (np. \"Hello\" ≠ \"hello\")"),
    ("La ricerca nei documenti aperti distingue maiuscole e minuscole", "Wyszukiwanie z uwzględnieniem wielkości liter we wszystkich dokumentach"),
    ("La ricerca nei file distingue maiuscole e minuscole", "Rozróżniaj wielkość liter podczas wyszukiwania w plikach"),
    ("La selezione non è stata modificata.", "Zaznaczenie nie zostało zmodyfikowane."),
    ("La share  \\\\{host}\\{share}  non risulta montata.

Vuoi montarla ora con le credenziali del profilo?
  Utente: {domain}\\{user}
  Host:   {host}", "Udział  \\\\{host}\\{share}  nie jest zamontowany.

Czy chcesz go teraz zamontować z użyciem danych profilu?
  Użytkownik: {domain}\\{user}
  Host: {host}"),
    ("La share è già accessibile in:
{path}

Puoi aprire i file direttamente da quel percorso.", "Udział jest już dostępny pod adresem:
{path}

Możesz otwierać pliki bezpośrednio z tej lokalizacji."),
    ("LaTeX tabular", "Tabela LaTeX"),
    ("LaTeX — elementi visibili", "LaTeX — widoczne elementy"),
    ("Label:", "Etykieta:"),
    ("Larghezza indentazione", "Szerokość wcięcia"),
    ("Larghezza pagina", "Szerokość strony"),
    ("Larghezza tab:", "Szerokość tabulacji:"),
    ("Larghezza:", "Szerokość:"),
    ("Latino base", "Łaciński podstawowy"),
    ("Latino esteso-A", "Łaciński rozszerzony-A"),
    ("Latino esteso-B", "Łaciński rozszerzony-B"),
    ("Lente di ingrandimento: clicca per attivare, passa il mouse sul PDF per zoommare sui dettagli. Clicca di nuovo o premi un tasto per disattivare.", "Lupa: kliknij, aby aktywować, najedź na PDF, aby powiększyć."),
    ("Licenza EUPL 1.2", "Licencja EUPL 1.2"),
    ("Limita la ricerca al testo selezionato", "Ogranicz wyszukiwanie do zaznaczonego tekstu"),
    ("Linea orizzontale", "Linia pozioma"),
    ("Linea separatrice sopra il piè di pagina", "Linia oddzielająca nad stopką"),
    ("Linea separatrice sotto l'intestazione", "Linia oddzielająca pod nagłówkiem"),
    ("Lingua", "Język"),
    ("Lingua cambiata. Riavviare per applicare tutte le modifiche.", "Język został zmieniony. Uruchom ponownie, aby zastosować wszystkie zmiany."),
    ("Lingua del dizionario", "Język słownika"),
    ("Lingua dizionario", "Język słownika"),
    ("Lingua impostata a {lang}.", "Język ustawiony na {lang}."),
    ("Lingua interfaccia", "Język interfejsu"),
    ("Lingua:", "Język:"),
    ("Linguaggio non riconosciuto o nessun formatter disponibile per questo file.", "Język nierozpoznany lub brak formatera dla tego pliku."),
    ("Link", "Łącze"),
    ("Lista attività", "Lista zadań"),
    ("Lista degli include", "Include List"),
    ("Lista delle funzioni", "Lista funkcji"),
    ("Lista numerata", "Lista numerowana"),
    ("Lista puntata", "Lista punktowana"),
    ("Log troncato per la visualizzazione — verrà inviato intero all'AI", "Log skrócony dla wyświetlenia — pełny log zostanie wysłany do AI"),
    ("MAIUSCOLO", "WIELKIE LITERY"),
    ("Macro", "Makro"),
    ("Macro salvata in \"{name}\".", "Makro zapisane jako \"{name}\"."),
    ("Maiuscole/minuscole", "Rozróżnij wielkość liter"),
    ("Mantieni aperto", "Zachowaj otwarte"),
    ("Mantieni i file .synctex.gz durante la pulizia", "Zachowaj pliki .synctex.gz podczas czyszczenia"),
    ("Mantieni il file .synctex.gz", "Zachowaj plik .synctex.gz"),
    ("Mantieni proporzioni (altezza automatica)", "Zachowaj proporcje (automatyczna wysokość)"),
    ("Mantieni righe uniche", "Zachowaj unikalne wiersze"),
    ("Manuale", "Instrukcja"),
    ("Manuale non trovato.", "Nie znaleziono instrukcji."),
    ("Mappa del documento", "Mapa dokumentu"),
    ("Margine code folding", "Margines zwijania"),
    ("Margine piega", "Margines zwijania"),
    ("Massimo", "Maksimum"),
    ("Match #", "Dopasowanie #"),
    ("Match e gruppi", "Dopasowania i grupy"),
    ("Matematica inline  $…$", "Matematyka liniowa  $…$"),
    ("Media", "Średnia"),
    ("Media aritmetica dei valori
Es: =AVERAGE(B1:B5)", "Średnia arytmetyczna wartości
Np: =AVERAGE(B1:B5)"),
    ("Media: {val}", "Średnia: {val}"),
    ("Messaggio", "Komunikat"),
    ("Minimap", "Minimapa"),
    ("Minimap — clic per navigare", "Minimapa — kliknij, aby nawigować"),
    ("Minimap: anteprima hover", "Minimapa: podgląd po najechaniu"),
    ("Minimappa", "Minimapa"),
    ("Minimo", "Minimum"),
    ("Moda", "Dominanta"),
    ("Modalità", "Tryb"),
    ("Modalità Draft: compilazione LaTeX più veloce con output PDF. Disabilita protrusione/espansione microtype, spaziatura sloppy, immagini placeholder.", "Tryb roboczy: szybkie sprawdzanie składni bez pliku PDF."),
    ("Modalità dattilografo (riga centrata)", "Tryb maszyny do pisania (wyśrodkowany wiersz)"),
    ("Modalità del filtro sui risultati:
• grep — AND/NOT con parole separate da spazio (-parola = NOT)
• .* — espressione regolare Python
• %LIKE% — sintassi SQL LIKE (% = qualsiasi sequenza, _ = un carattere)", "Tryb filtrowania wyników:
• grep — AND/NOT dla słów oddzielonych spacjami (-słowo = NOT)
• .* — Wyrażenie regularne Pythona
• %LIKE% — Składnia SQL LIKE (% = dowolny ciąg, _ = jeden znak)"),
    ("Modalità di ricerca nel documento:
• text — ricerca intelligente multi-parola:
   spazio = AND (tutte le parole devono essere presenti)
   -parola o !parola = NOT (la parola NON deve essere presente)
   Es: 'jira prob' → righe con jira E prob
   Es: 'jira -prob' → righe con jira ma NON prob
   (usa .* per cercare letterali come '-v' o '!important')
• .* — espressione regolare Python
   Es: \\bdef\\s+\\w+ trova tutte le definizioni di funzione
• %LIKE% — sintassi SQL LIKE
   % = qualsiasi sequenza di caratteri
   _ = esattamente un carattere
   Es: %Error% trova tutto ciò che contiene 'Error'", "Tryb wyszukiwania w dokumencie:
• tekst — inteligentne wyszukiwanie wielu słów:
   spacja = AND (wszystkie słowa muszą występować)
   -słowo lub !słowo = NOT (słowo nie może występować)
   Np: 'jira prob' → wiersze z jira I prob
   Np: 'jira -prob' → wiersze z jira, ale BEZ prob
   (użyj trybu .*, aby szukać literałów takich jak '-v' czy '!important')
• .* — Wyrażenie regularne Pythona
   Np: \\bdef\\s+\\w+ znajduje wszystkie definicje funkcji
• %LIKE% — Składnia SQL LIKE
   % = dowolny ciąg znaków
   _ = dokładnie jeden znak
   Np: %Error% znajduje wszystko, co zawiera 'Error'"),
    ("Modalità inline edit: dopo l'invio, la risposta AI
sostituisce automaticamente la selezione corrente nell'editor
(o l'intero file se non c'è nulla di selezionato).

Se la risposta contiene un unico blocco codice, viene estratto automaticamente.", "Tryb edycji w linii: po wysłaniu odpowiedź AI
automatycznie zastępuje bieżące zaznaczenie w edytorze
(lub cały plik, jeśli nic nie wybrano).

Jeśli odpowiedź zawiera dokładnie jeden blok kodu, jest on wyodrębniany automatycznie."),
    ("Modalità scrittura (senza distrazioni)", "Tryb skupienia (bez rozproszeń)"),
    ("Modalità testo semplice", "Tryb zwykłego tekstu"),
    ("Modello da usare per la risposta.
I modelli più grandi (Opus, GPT-4o) sono più capaci ma più lenti e costosi.
I modelli flash/mini sono più veloci ed economici per compiti semplici.", "Model do użycia do odpowiedzi.
Większe modele (Opus, GPT-4o) są bardziej zaawansowane, ale wolniejsze i droższe.
Modele Flash/mini są szybsze i tańsze do prostych zadań."),
    ("Modello:", "Model:"),
    ("Modifica non applicata:
{error}", "Zmiana nie została zastosowana:
{error}"),
    ("Modifica profilo", "Edytuj profil"),
    ("Modifica tabelle", "Edytuj tabele"),
    ("Modifica tema...", "Edytuj motyw..."),
    ("Modificato:", "Zmodyfikowano:"),
    ("Modifiche Git a margine (gutter)", "Zmiany Git w marginesie"),
    ("Modifiche non salvate", "Niezapisane zmiany"),
    ("Mostra backlink Markdown", "Pokaż odnośniki zwrotne Markdown"),
    ("Mostra diagnostici", "Pokaż diagnostykę"),
    ("Mostra fine riga", "Pokaż końce wierszy"),
    ("Mostra le diagnostiche LSP insieme agli errori di build", "Wyświetlaj diagnostykę LSP razem z błędami builda"),
    ("Mostra modifiche Git a margine", "Pokaż zmiany Git w marginesie"),
    ("Mostra password", "Pokaż hasło"),
    ("Mostra riferimenti", "Znajdź odwołania"),
    ("Mostra spazi e tab", "Pokaż białe znaki"),
    ("Mostra spazi/tab", "Pokaż białe znaki"),
    ("Mostra struttura", "Pokaż strukturę"),
    ("Mostra/Nascondi anteprima", "Pokaż/ukryj podgląd"),
    ("Mostra/nascondi chiave", "Pokaż/ukryj klucz"),
    ("Mostra/nascondi hyperlink nel PDF (🔗 attivo = link evidenziati in blu)", "Pokaż/ukryj hiperłącza w PDF (🔗 aktywny = łącza podświetlone na niebiesko)"),
    ("Mostra/nascondi hyperlink nel documento", "Pokaż/ukryj hiperłącza w dokumencie"),
    ("Mostra/nascondi pannello miniature e segnalibri", "Pokaż/ukryj panel miniatur i zakładek"),
    ("Motori integrati", "Wbudowane wyszukiwarki"),
    ("Motori personalizzati", "Niestandardowe wyszukiwarki"),
    ("Mount {host}/{share}…", "Montowanie {host}/{share}…"),
    ("Multi-cursore", "Wiele kursorów"),
    ("Multiriga (m)", "Wieloliniowy (m)"),
    ("Nascosti", "Ukryte"),
    ("Navigatore FTP/SFTP/SMB", "Przeglądarka FTP/SFTP/SMB"),
    ("Nella selezione", "W zaznaczeniu"),
    ("Nessun dato", "Brak danych"),
    ("Nessun dato numerico nella selezione", "Brak danych numerycznych w zaznaczeniu"),
    ("Nessun delimitatore matematico sotto il cursore.", "Brak ograniczników matematycznych pod kursorem."),
    ("Nessun editor", "Brak edytora"),
    ("Nessun editor aperto", "Brak otwartego edytora"),
    ("Nessun errore di compilazione.", "Brak błędów kompilacji."),
    ("Nessun file ausiliario da eliminare.", "Brak plików pomocniczych do usunięcia."),
    ("Nessun file corrisponde in {path} con glob '{glob}'.", "Brak plików w {path} z globem '{glob}'."),
    ("Nessun foglio trovato", "Nie znaleziono arkusza"),
    ("Nessun include trovato", "Nie znaleziono plików include"),
    ("Nessun numero trovato", "Nie znaleziono liczb"),
    ("Nessun problema rilevato", "Nie wykryto problemów"),
    ("Nessun riferimento trovato.", "Nie znaleziono odwołań."),
    ("Nessun risultato", "Brak wyników"),
    ("Nessun risultato da esportare. Esegui prima una query che restituisca delle righe.", "Brak wyników do wyeksportowania. Najpierw wykonaj zapytanie zwracające wiersze."),
    ("Nessun risultato per \"{query}\" in {path}.", "Brak wyników dla \"{query}\" w {path}."),
    ("Nessun risultato per \"{query}\" nel documento corrente.", "Brak wyników dla \"{query}\" w bieżącym dokumencie."),
    ("Nessun risultato per il file corrente. Esegui prima una ricerca.", "Brak wyników dla bieżącego pliku."),
    ("Nessun risultato per «{query}»", "Brak wyników dla «{query}»"),
    ("Nessun risultato trovato per \"{query}\".", "Nie znaleziono wyników dla \"{query}\"."),
    ("Nessun risultato trovato.", "Nie znaleziono wyników."),
    ("Nessun risultato.", "Brak wyniku."),
    ("Nessun terminale supportato trovato.", "Nie znaleziono obsługiwanego terminala."),
    ("Nessun terminale supportato trovato.
Configurane uno in Preferenze → Build.", "Nie znaleziono obsługiwanego terminala.
Skonfiguruj go w Preferencje → Build."),
    ("Nessuna anteprima disponibile per questo tipo di file.", "Brak podglądu dla tego typu pliku."),
    ("Nessuna cartella", "Nie ustawiono folderu"),
    ("Nessuna cartella FTP aperta nel browser.", "Brak otwartego folderu FTP w przeglądarce."),
    ("Nessuna chiave duplicata.", "Brak zduplikowanych kluczy."),
    ("Nessuna connessione FTP attiva.", "Brak aktywnego połączenia FTP."),
    ("Nessuna corrispondenza — avvia prima la ricerca", "Brak dopasowań — najpierw uruchom wyszukiwanie"),
    ("Nessuna estensione file, impossibile rilevare il linguaggio.", "Brak rozszerzenia pliku, nie można wykryć języka."),
    ("Nessuna funzione trovata", "Nie znaleziono funkcji"),
    ("Nessuna macro registrata.", "Brak nagranego makra."),
    ("Nessuna modifica necessaria.", "Brak zmian do wprowadzenia."),
    ("Nessuna parentesi corrispondente trovata.", "Nie znaleziono pasującego nawiasu."),
    ("Nessuno", "Brak"),
    ("No", "Nie"),
    ("Nome", "Nazwa"),
    ("Nome HTML/CSS:", "Nazwa HTML/CSS:"),
    ("Nome ambiente:", "Nazwa środowiska:"),
    ("Nome connessione:", "Nazwa połączenia:"),
    ("Nome del file:", "Nazwa pliku:"),
    ("Nome del gruppo:", "Nazwa grupy:"),
    ("Nome del progetto:", "Nazwa projektu:"),
    ("Nome della cartella:", "Nazwa folderu:"),
    ("Nome file", "Nazwa pliku"),
    ("Nome file .bib (senza estensione):", "Nazwa pliku .bib (bez rozszerzenia):"),
    ("Nome file | Data | Pagina", "Nazwa pliku | Data | Strona"),
    ("Nome file:", "Nazwa pliku:"),
    ("Nome macro:", "Nazwa makra:"),
    ("Nome profilo", "Nazwa profilu"),
    ("Nome profilo:", "Nazwa profilu:"),
    ("Nome sessione:", "Nazwa sesji:"),
    ("Nome:", "Nazwa:"),
    ("Non connesso", "Nie połączono"),
    ("Non connesso.", "Nie połączono."),
    ("Non inclusi dalla cartella", "Nie dołączone z folderu"),
    ("Non mostrare più questo avviso", "Nie pokazuj więcej tego ostrzeżenia"),
    ("Non salvare", "Odrzuć"),
    ("Nota a piè di pagina  \\footnote{}", "Przypis dolny  \\footnote{}"),
    ("NotePadPQ {version}
Editor di testo avanzato per Linux, FreeBSD e Windows.

Basato su PyQt6 + QScintilla.", "NotePadPQ {version}
Zaawansowany edytor tekstu dla systemów Linux, FreeBSD i Windows.

Oparty na PyQt6 + QScintilla."),
    ("NotePadPQ è aggiornato.", "NotePadPQ jest aktualny."),
    ("Numeri di riga", "Numery wierszy"),
    ("Numero di caratteri della stringa
Es: =LEN(A1)", "Liczba znaków w ciągu
Np: =LEN(A1)"),
    ("Numero di colonne", "Liczba kolumn"),
    ("Numero di righe", "Liczba wierszy"),
    ("Numero di righe entro cui il cursore non provoca uno scorrimento automatico in modalità dattilografo.", "Liczba wierszy wokół środka, w obrębie których kursor nie wyzwala automatycznego przewijania w trybie maszynisty."),
    ("Numero di ripetizioni:", "Liczba powtórzeń:"),
    ("Numero massimo:", "Maksymalna liczba:"),
    ("Numero pagina", "Numer strony"),
    ("Nuova cartella", "Nowy folder"),
    ("Nuova cartella…", "Nowy folder…"),
    ("Nuova connessione", "Nowe połączenie"),
    ("Nuova connessione…", "Nowe połączenie…"),
    ("Nuova finestra", "Nowe okno"),
    ("Nuova scorciatoia:", "Nowy skrót:"),
    ("Nuova voce", "Nowy wpis"),
    ("Nuovo", "Nowy"),
    ("Nuovo da modello", "Nowy z szablonu"),
    ("Nuovo documento", "Nowy dokument"),
    ("Nuovo file", "Nowy plik"),
    ("Nuovo file…", "Nowy plik…"),
    ("Nuovo nome:", "Nowa nazwa:"),
    ("Nuovo profilo", "Nowy profil"),
    ("Nuovo progetto", "Nowy projekt"),
    ("Nuovo tema", "Nowy motyw"),
    ("OVR", "NAD"),
    ("Obiettivo di scrittura...", "Cel pisania..."),
    ("Obiettivo in parole (0 = disabilitato):", "Cel słów (0 = wyłączone):"),
    ("Operatori matematici", "Operatory matematyczne"),
    ("Operazioni sulle righe", "Operacje na wierszach"),
    ("Opzioni", "Opcje"),
    ("Opzioni aggiuntive", "Opcje dodatkowe"),
    ("Opzioni di stampa", "Opcje drukowania"),
    ("Opzioni immagine", "Opcje obrazu"),
    ("Opzioni numeri", "Opcje liczb"),
    ("Opzioni testo", "Opcje tekstu"),
    ("Ora", "Godzina"),
    ("Ordina A-Z / per riga", "Sortuj A-Z / według wiersza"),
    ("Ordina casualmente", "Sortuj losowo"),
    ("Ordina per anno (discendente)", "Sortuj według roku (malejąco)"),
    ("Ordina per chiave", "Sortuj według klucza"),
    ("Ordina per lunghezza (↑)", "Sortuj według długości (↑)"),
    ("Ordina per lunghezza (↓)", "Sortuj według długości (↓)"),
    ("Ordina righe crescente", "Sortuj wiersze rosnąco"),
    ("Ordina righe decrescente", "Sortuj wiersze malejąco"),
    ("Ordina righe...", "Sortuj wiersze..."),
    ("Ottale", "Ósemkowy"),
    ("Ottale:", "Ósemkowy:"),
    ("Ottimizza", "Optymalizuj"),
    ("Output", "Wyjście"),
    ("Output compilazione", "Wyjście kompilacji"),
    ("Output:", "Wyjście:"),
    ("Override:", "Nadpisanie:"),
    ("PDF esportato con successo:
{path}", "PDF wyeksportowano pomyślnie:
{path}"),
    ("PDF esportato:
{path}", "PDF wyeksportowano:
{path}"),
    ("Pacchetti AMS", "Pakiety AMS"),
    ("Pagina corrente", "Bieżąca strona"),
    ("Pagina non trovata su Wikipedia", "Nie znaleziono strony w Wikipedii"),
    ("Pagina precedente", "Poprzednia strona"),
    ("Pagina precedente  [PgUp]", "Poprzednia strona  [PgUp]"),
    ("Pagina successiva", "Następna strona"),
    ("Pagina successiva  [PgDn]", "Następna strona  [PgDn]"),
    ("Pagina {page} di {pages}", "Strona {page} z {pages}"),
    ("Pandoc non trovato. Installa pandoc o mammoth per aprire questo formato.", "Nie znaleziono Pandoc. Zainstaluj pandoc lub mammoth, aby otworzyć ten format."),
    ("Pandoc non trovato. Installalo per abilitare la conversione documenti.", "Nie znaleziono Pandoc. Zainstaluj, aby włączyć konwersję dokumentów."),
    ("Pannello anteprima", "Panel podglądu"),
    ("Pannello caratteri", "Panel znaków"),
    ("Pannello compilazione e terminale", "Panel kompilacji i terminala"),
    ("Pannello di Compilazione", "Zawsze pokazuj panel kompilacji"),
    ("Pannello di navigazione e trasferimento file FTP/SFTP; terminale SSH interattivo; helper mount SMB.", "Panel nawigacji i transferu plików FTP/SFTP; interaktywny terminal SSH; asystent montowania SMB."),
    ("Pannello dock con terminale integrato (xterm.js + shell).", "Panel dokowany ze zintegrowanym terminalem (xterm.js + powłoka)."),
    ("Pannello {n}", "Panel {n}"),
    ("Paragrafi:", "Akapity:"),
    ("Parola intera", "Całe słowo"),
    ("Parola non trovata nel dizionario", "Słowo nie znalezione w słowniku"),
    ("Parole da tutti i tab aperti", "Słowa ze wszystkich otwartych kart"),
    ("Part", "Część"),
    ("Part *", "Część *"),
    ("Passa tra le schede aperte", "Przełączaj między otwartymi kartami"),
    ("Password:", "Hasło:"),
    ("Pattern", "Wzorzec"),
    ("Pattern glob per filtrare i file (es. *.py, **/*.txt).
Vuoto = tutti i file.", "Wzorzec glob do filtrowania plików (np. *.py, **/*.txt)."),
    ("Pattern visibili", "Widoczne wzorce"),
    ("Percorso a sinistra | Ora a destra", "Ścieżka po lewej | Godzina po prawej"),
    ("Percorso completo", "Pełna ścieżka"),
    ("Percorso directory…", "Ścieżka katalogu…"),
    ("Percorso immagine…", "Ścieżka do obrazu…"),
    ("Percorso non trovato:
{path}", "Ścieżka nie znaleziona:
{path}"),
    ("Personalizza barra degli strumenti…", "Dostosuj pasek narzędzi…"),
    ("Personalizzato…", "Niestandardowy…"),
    ("Piega tutto", "Zwiń wszystko"),
    ("Piega/Espandi", "Zwiń/rozwiń"),
    ("Piè di pagina (footer)", "Stopka"),
    ("Plugin \"{name}\" caricato.", "Wtyczka \"{name}\" wczytana."),
    ("Plugin \"{name}\" disabilitato.", "Wtyczka \"{name}\" wyłączona."),
    ("Porta:", "Port:"),
    ("Posiziona il cursore all'interno di una tabella", "Umieść kursor wewnątrz tabeli"),
    ("Posizione", "Pozycja"),
    ("Posizione didascalia:", "Pozycja podpisu:"),
    ("Posizione:", "Pozycja:"),
    ("Potrà essere ripristinato dal cestino.", "Element można przywrócić z kosza."),
    ("Precedente (Shift+F3)", "Poprzedni (Shift+F3)"),
    ("Predefinite", "Domyślne"),
    ("Preferenze", "Preferencje"),
    ("Preferenze plugin...", "Preferencje wtyczek..."),
    ("Preferenze...", "Preferencje..."),
    ("Premi Salva per applicarle.", "Naciśnij Zapisz, aby zastosować."),
    ("Premi la combinazione di tasti...", "Naciśnij kombinację klawiszy..."),
    ("Preset disponibili", "Dostępne presety"),
    ("Preset:", "Ustawienie wstępne:"),
    ("Prima Lettera Maiuscola", "Pierwsza Wielka"),
    ("Prima di ogni salvataggio crea una copia del file con estensione .bak nella stessa cartella.
Permette di recuperare la versione precedente in caso di errore.", "Przed każdym zapisem tworzy kopię .bak w tym samym folderze.
Umożliwia przywrócenie poprzedniej wersji w razie błędu."),
    ("Prima riga come intestazione", "Pierwszy wiersz jako nagłówek"),
    ("Prime N righe:", "Pierwsze N wierszy:"),
    ("Primi n caratteri da sinistra
Es: =LEFT(A1,3)", "Pierwsze n znaków od lewej
Np: =LEFT(A1,3)"),
    ("Primo elemento", "Pierwszy element"),
    ("Primo paragrafo classico", "Klasyczny pierwszy akapit"),
    ("Profili di compilazione...", "Profile kompilacji..."),
    ("Profili disponibili:", "Dostępne profile:"),
    ("Profilo automatico (da estensione file) o selezione manuale", "Automatyczny profil (z rozszerzenia pliku) lub wybór ręczny"),
    ("Profilo built-in (non eliminabile)", "Wbudowany profil (nie można usunąć)"),
    ("Profilo connessione", "Profil połączenia"),
    ("Profilo selezionato automaticamente dal tipo di file.
Puoi sovrascriverlo con il combo a destra.", "Profil wybierany automatycznie na podstawie typu pliku.
Możesz go nadpisać listą rozwijaną po prawej."),
    ("Profilo selezionato automaticamente in base all'estensione del file aperto", "Profil wybrany automatycznie na podstawie rozszerzenia otwartego pliku"),
    ("Profilo utente", "Profil użytkownika"),
    ("Profilo:", "Profil:"),
    ("Progetti", "Projekty"),
    ("Progetti LaTeX multi-file: usa il parser di progetto", "Wieloplikowe projekty LaTeX: używaj parsera projektu"),
    ("Promuovi sezione", "Podnieś poziom sekcji"),
    ("Pronto.", "Gotowe."),
    ("Proprietà", "Właściwości"),
    ("Prossimo bookmark", "Następna zakładka"),
    ("Protocollo:", "Protokół:"),
    ("Provider:", "Dostawca:"),
    ("Pulisci", "Wyczyść"),
    ("Pulisci cronologia", "Wyczyść historię"),
    ("Pulisci e rilancia automaticamente se gli ausiliari LaTeX sono corrotti", "Automatycznie czyść nieaktualne pliki pomocnicze LaTeX i spróbuj ponownie"),
    ("Pulisci file ausiliari LaTeX dopo la compilazione", "Usuwaj pliki pomocnicze LaTeX po kompilacji"),
    ("Pulisci file ausiliari LaTeX prima della compilazione", "Usuwaj pliki pomocnicze LaTeX przed kompilacją"),
    ("Pulisci file ausiliari ora", "Wyczyść pliki pomocnicze teraz"),
    ("Pulisci i file ausiliari dopo una compilazione riuscita", "Wyczyść pliki pomocnicze po udanej kompilacji"),
    ("Pulisci i file ausiliari prima della compilazione", "Wyczyść pliki pomocnicze przed kompilacją"),
    ("Pulisci schermo", "Wyczyść ekran"),
    ("Pulisci tutti i risultati", "Wyczyść wszystkie wyniki"),
    ("Pulisci tutto", "Wyczyść wszystko"),
    ("Punteggiatura gen.", "Interpunkcja ogólna"),
    ("Punto e virgola  ;", "Średnik  ;"),
    ("Punto=tutto (s)", "Kropka dopasowuje wszystko (s)"),
    ("PyQt6-WebEngine non è installato.
pip install PyQt6-WebEngine", "PyQt6-WebEngine nie jest zainstalowany.
pip install PyQt6-WebEngine"),
    ("Quando attivo, l'Outline di un progetto con \\input/\\include usa il parser multi-file invece del preset regex. Disattivalo per tornare al comportamento precedente.", "Gdy włączone, konspekt projektu z \\input/\\include używa parsera wieloplikowego zamiast presetu regex. Wyłącz, aby przywrócić poprzednie zachowanie."),
    ("Query eseguite di recente", "Ostatnie zapytania"),
    ("Questa azione richiede risultati da più file.
Usa 'Cerca nei file' prima.", "Ta akcja wymaga wyników z wielu plików."),
    ("R  —  destra adattiva  [tabulary]", "R  —  adaptacyjnie prawo  [tabulary]"),
    ("RGB decimale:", "RGB dziesiętnie:"),
    ("Range", "Rozstęp"),
    ("Refactoring", "Refaktoryzacja"),
    ("Regex errori:", "Regex błędów:"),
    ("Regex non valida: {error}", "Niepoprawne regex: {error}"),
    ("Regex valida", "Poprawne regex"),
    ("Registra macro", "Nagraj makro"),
    ("Registrazione macro avviata.", "Nagrywanie makra rozpoczęte."),
    ("Registrazione macro fermata.", "Nagrywanie makra zatrzymane."),
    ("Registrazione macro in corso...", "Nagrywanie makra..."),
    ("Regola il livello di opacità della finestra Cerca", "Dostosuj poziom nieprzezroczystości okna Znajdź"),
    ("Rendering diagrammi Mermaid (```mermaid)", "Renderowanie diagramów Mermaid (```mermaid)"),
    ("Rendi la finestra Cerca semi-trasparente per vedere il testo sotto (torna opaca quando ci passi sopra col mouse)", "Uczyń okno Znajdź półprzezroczystym, aby widzieć tekst pod spodem (staje się nieprzezroczyste po najechaniu myszką)"),
    ("Replace:", "Zastąp:"),
    ("Reset azione", "Resetuj akcję"),
    ("Reset tutti", "Resetuj wszystko"),
    ("Review", "Przegląd kodu"),
    ("Revisione Ortografica", "Korekta Pisowni"),
    ("Revisione ortografica...", "Korekta pisowni..."),
    ("Riavvia", "Uruchom ponownie"),
    ("Riavvia la sessione terminale", "Uruchom ponownie sesję terminala"),
    ("Ricarica automaticamente i file modificati esternamente (senza chiedere)", "Automatycznie przeładuj pliki zmodyfikowane zewnętrznie (bez pytania)"),
    ("Ricarica con codifica...", "Wczytaj ponownie z kodowaniem..."),
    ("Ricarica configurazione", "Przeładuj konfigurację"),
    ("Ricarica dal disco", "Wczytaj ponownie z dysku"),
    ("Ricarica task dal progetto", "Przeładuj zadania z projektu"),
    ("Ricerca Web", "Wyszukiwanie w sieci"),
    ("Ricerca auto", "Auto-szukanie"),
    ("Ricerca con distinzione maiuscole/minuscole (case sensitive).
Quando attivo: 'Foo' e 'foo' sono trattati come parole diverse.", "Rozróżniaj wielkość liter.
Gdy aktywne: 'Foo' i 'foo' są traktowane jako różne słowa."),
    ("Ricerca in corso...", "Szukanie..."),
    ("Ricerca in {count} file…", "Szukanie w {count} plikach…"),
    ("Ricerca incrementale", "Wyszukiwanie przyrostowe"),
    ("Ricerca intelligente", "Inteligentne wyszukiwanie"),
    ("Ricerca rapida...", "Szybkie wyszukiwanie..."),
    ("Ricerche recenti", "Ostatnie wyszukiwania"),
    ("Richiede che tutti i termini compaiano sulla stessa riga, anche se separati da altro testo.", "Wszystkie terminy muszą wystąpić w tym samym wierszu, nawet jeśli dzieli je inny tekst."),
    ("Ricompila quando un file incluso (.tex, .bib, immagini) cambia fuori dall'editor. Dopo la prima compilazione i file realmente letti da TeX vengono scoperti dal .fls. Il salvataggio del file attivo è escluso.", "Rekompiluj, gdy dołączony plik (.tex, .bib, obrazy) zmieni się poza edytorem. Po pierwszej kompilacji pliki faktycznie czytane przez TeX są wykrywane z .fls. Zapis aktywnego pliku jest wykluczony."),
    ("Riconnessione a {host}…", "Ponowne łączenie z {host}…"),
    ("Ricorsivo", "Rekurencyjnie"),
    ("Riduci zoom (−25%)", "Zmniejsz zoom (−25%)"),
    ("Riferimenti", "Odwołania"),
    ("Riferimenti LaTeX", "Odwołania LaTeX"),
    ("Riferimenti LaTeX globali", "Globalne odwołania LaTeX"),
    ("Riferimenti incrociati", "Odwołania wzajemne"),
    ("Riferimento sintassi", "Składnia"),
    ("Riflusso righe/blocco", "Zawijaj wiersze/blok"),
    ("Riga 1, Col 1", "Wiersz 1, Kol. 1"),
    ("Riga aggiornata", "Wiersz zaktualizowany"),
    ("Riga guida verticale", "Pionowa linia pomocnicza"),
    ("Riga vuota (\\n\\n)", "Pusty wiersz (\\n\\n)"),
    ("Riga {line} fuori intervallo (1 – {max}).", "Wiersz {line} poza zakresem (1 – {max})."),
    ("Riga {n}", "Wiersz {n}"),
    ("Riga:", "Wiersz:"),
    ("Righe", "Wiersze"),
    ("Righe da esportare", "Wiersze do wyeksportowania"),
    ("Righe:", "Wiersze:"),
    ("Rimossi {n} file ausiliari.", "Usunięto {n} plików pomocniczych."),
    ("Rimpicciolisci", "Pomniejsz"),
    ("Rimuove automaticamente gli ausiliari .aux/.toc/.lot/.lof/.out corrotti e rilancia la compilazione una sola volta.", "Automatycznie usuwa uszkodzone pliki .aux/.toc/.lot/.lof/.out i ponawia kompilację raz."),
    ("Rimuove automaticamente spazi e tabulazioni superflue alla fine di ogni riga prima del salvataggio.
Raccomandato per mantenere il codice pulito e i diff leggibili.", "Automatycznie usuwa spacje i tabulacje na końcu każdej linii przed zapisem.
Zalecane dla czystego kodu i czytelnych diff-ów."),
    ("Rimuovi", "Usuń"),
    ("Rimuovi cartella", "Usuń folder"),
    ("Rimuovi cursori extra", "Usuń dodatkowe kursory"),
    ("Rimuovi dalla toolbar", "Usuń z paska narzędzi"),
    ("Rimuovi indicatori di errore", "Usuń wskaźniki błędów"),
    ("Rimuovi marcatori", "Usuń znaczniki"),
    ("Rimuovi ogni N-esima riga (N):", "Usuń co N-ty wiersz (N):"),
    ("Rimuovi ogni N-esima riga...", "Usuń co n-ty wiersz..."),
    ("Rimuovi righe duplicate (in ordine)", "Usuń duplikaty (zachowaj kolejność)"),
    ("Rimuovi righe duplicate (ordinate)", "Usuń duplikaty (posortowane)"),
    ("Rimuovi righe solo spazi", "Usuń wiersze z białymi znakami"),
    ("Rimuovi righe uniche", "Usuń unikalne wiersze"),
    ("Rimuovi righe vuote", "Usuń puste wiersze"),
    ("Rimuovi selezionato", "Usuń zaznaczone"),
    ("Rimuovi spazi finali", "Usuń końcowe białe znaki"),
    ("Rimuovi spazi finali al salvataggio", "Usuń końcowe białe znaki przy zapisie"),
    ("Rimuovi spazi in coda al salvataggio", "Usuń końcowe białe znaki przy zapisie"),
    ("Rimuovi tutti i bookmark", "Wyczyść wszystkie zakładki"),
    ("Rimuovi tutti i mark", "Wyczyść wszystkie zaznaczenia"),
    ("Rinomina", "Zmień nazwę"),
    ("Rinomina colonna", "Zmień nazwę kolumny"),
    ("Rinomina colonna…", "Zmień nazwę kolumny…"),
    ("Rinomina fallita:
{error}", "Zmiana nazwy nie powiodła się:
{error}"),
    ("Rinomina simbolo", "Zmień nazwę symbolu"),
    ("Rinomina…", "Zmień nazwę…"),
    ("Riparte dall'inizio quando si raggiunge la fine del documento", "Zawijaj do początku, gdy osiągnięto koniec dokumentu"),
    ("Ripeti", "Ponów"),
    ("Ripristina come", "Przywróć jako"),
    ("Ripristina default", "Przywróć domyślne"),
    ("Ripristina documenti non salvati all'avvio", "Przywróć niezapisane dokumenty przy uruchomieniu"),
    ("Ripristina sessione all'avvio", "Przywróć sesję przy uruchomieniu"),
    ("Ripristinare tutte le scorciatoie ai valori predefiniti?", "Zresetować wszystkie skróty do wartości domyślnych?"),
    ("Risultati ricerca nei file", "Wyniki wyszukiwania w plikach"),
    ("Risultato precedente", "Poprzedni wynik"),
    ("Risultato precedente  (Shift+F4)", "Poprzedni wynik  (Shift+F4)"),
    ("Risultato sostituzione:", "Wynik zastępowania:"),
    ("Risultato successivo", "Następny wynik"),
    ("Risultato successivo  (F4)", "Następny wynik  (F4)"),
    ("Risultato…", "Wynik…"),
    ("Ritardo aggiornamento (ms)", "Opóźnienie aktualizacji (ms)"),
    ("Ritardo aggiornamento:", "Opóźnienie aktualizacji:"),
    ("Rosso", "Czerwony"),
    ("Ruota split view", "Obróć podział"),
    ("SELECT * (tutto)", "SELECT * (wszystko)"),
    ("SMB — Errore mount", "SMB — Błąd montowania"),
    ("SMB — Mount share", "SMB — Montowanie udziału"),
    ("SOLA LETTURA", "TYLKO ODCZYT"),
    ("Salta", "Pomiń"),
    ("Salva", "Zapisz"),
    ("Salva automaticamente ogni file modificato (già presente su disco) nel momento in cui l'applicazione perde il fuoco.
Non è necessario premere Ctrl+S per non perdere le modifiche.", "Automatycznie zapisuje każdy zmodyfikowany plik (już na dysku) gdy aplikacja traci fokus.
Zmiany nigdy nie są tracone bez konieczności naciskania Ctrl+S."),
    ("Salva automaticamente prima di compilare", "Autozapis przed kompilacją"),
    ("Salva automaticamente quando la finestra perde il fuoco", "Autozapis po utracie ostrości okna"),
    ("Salva come...", "Zapisz jako..."),
    ("Salva come…", "Zapisz jako…"),
    ("Salva foglio come…", "Zapisz arkusz jako…"),
    ("Salva grafico", "Zapisz wykres"),
    ("Salva il foglio in un nuovo file scegliendo il formato", "Zapisz arkusz w nowym pliku wybierając format"),
    ("Salva il foglio sul disco (Ctrl+S)", "Zapisz arkusz na dysku (Ctrl+S)"),
    ("Salva immagine clipboard", "Zapisz obraz ze schowka"),
    ("Salva macro...", "Zapisz makro..."),
    ("Salva prima il file per confrontarlo con la versione su disco.", "Zapisz najpierw plik, aby porównać z wersją dyskową."),
    ("Salva progetto", "Zapisz projekt"),
    ("Salva sessione", "Zapisz sesję"),
    ("Salva subito una copia del file nella cartella backup quando viene aperto o salvato.
La copia viene aggiornata anche dal timer autobackup periodico.", "Natychmiast zapisuje kopię pliku w folderze kopii zapasowych po otwarciu lub zapisaniu.
Kopia jest również aktualizowana przez okresowy zegar automatycznej kopii zapasowej."),
    ("Salva tutto", "Zapisz wszystko"),
    ("Salvataggio", "Zapisywanie"),
    ("Salvataggio automatico nella cartella backup", "Autozapis do folderu kopii zapasowych"),
    ("Salvataggio fallito:
{err}", "Zapisywanie nie powiodło się:
{err}"),
    ("Sblocca", "Odepnij"),
    ("Scarica dipendenze Jodit…", "Pobierz zależności Jodit…"),
    ("Scatole", "Ramki"),
    ("Scegli cartella di confronto", "Wybierz folder porównania"),
    ("Scegli cartella...", "Wybierz folder..."),
    ("Scegli colore", "Wybierz kolor"),
    ("Scegli colore…", "Wybierz kolor…"),
    ("Scegli il servizio AI da usare.
Ogni provider richiede una propria chiave API (tranne Ollama, che è locale).", "Wybierz usługę AI do użycia.
Każdy dostawca wymaga własnego klucza API (oprócz Ollama, który działa lokalnie)."),
    ("Schede aperte", "Otwarte karty"),
    ("Schermo intero", "Pełny ekran"),
    ("Scorciatoia", "Skrót"),
    ("Scorciatoie", "Skróty"),
    ("Scrittura", "Pisanie"),
    ("Scrivi BOM Unicode", "Zapisz BOM Unicode"),
    ("Scroll continuo / Pagina singola — in modalità pagina singola la rotella del mouse cambia pagina", "Ciągłe przewijanie / Pojedyncza strona — w trybie pojedynczej strony kółko myszy zmienia strony"),
    ("Scroll continuo / Pagina singola — in modalità scroll continuo tutte le pagine sono visibili e SyncTeX funziona in entrambe le modalità", "Ciągłe przewijanie / Pojedyncza strona — w trybie ciągłego przewijania wszystkie strony są widoczne i SyncTeX działa w obu trybach"),
    ("Se attivo, i risultati della nuova ricerca vengono ACCODATI a quelli già presenti,
senza cancellare le ricerche precedenti.
Puoi così vedere la cronologia di tutte le ricerche fatte.
Clicca sul titolo di una ricerca precedente (riga in blu) per ripristinarne i parametri nei campi.", "Jeśli aktywne, nowe wyniki wyszukiwania są DOŁĄCZANE do istniejących,
bez usuwania poprzednich wyszukiwań.
Możesz zobaczyć historię wszystkich przeprowadzonych wyszukiwań.
Kliknij na tytuł poprzedniego wyszukiwania (niebieski wiersz), aby przywrócić jego parametry w polach."),
    ("Se cond è vera restituisce vero, altrimenti falso", "Jeśli warunek jest prawdziwy, zwraca true_val, w przeciwnym razie false_val"),
    ("Se il file non termina con una riga vuota, la aggiunge automaticamente al salvataggio.
Richiesto da molti tool Unix e standard come POSIX.", "Dodaje pustą linię na końcu pliku, jeśli jej nie ma.
Wymagane przez wiele narzędzi Unix i standard POSIX."),
    ("Se un file aperto viene modificato da un altro programma, lo ricarica automaticamente senza chiedere conferma.
Attenzione: eventuali modifiche non salvate in NotePadPQ vengono perse.", "Jeśli otwarty plik zostanie zmodyfikowany przez inny program, ładuje go ponownie automatycznie.
Uwaga: niezapisane zmiany w NotePadPQ zostaną utracone."),
    ("Secondo elemento", "Drugi element"),
    ("Segna o deseleziona l'attività sulla riga corrente.
Funziona su righe con - [ ] o - [x].", "Zaznacz lub odznacz zadanie w bieżącym wierszu.
Działa na wierszach z - [ ] lub - [x]."),
    ("Segna tutto", "Zaznacz wszystkie"),
    ("Segna/desegna attività", "Przełącz zadanie"),
    ("Segnate {count} occorrenze.", "Zaznaczono {count} wystąpień."),
    ("Segui il file (tail -f)", "Śledź plik (tail -f)"),
    ("Selettore colori...", "Próbnik kolorów..."),
    ("Selettore schede", "Przełącznik kart"),
    ("Seleziona colore", "Wybierz kolor"),
    ("Seleziona directory", "Wybierz katalog"),
    ("Seleziona directory di ricerca", "Wybierz katalog wyszukiwania"),
    ("Seleziona foglio", "Wybierz arkusz"),
    ("Seleziona i preset da usare nella lista delle funzioni. I preset abilitati sostituiscono i parser integrati per quel linguaggio.", "Wybierz presety do użycia na liście funkcji. Włączone presety zastępują wbudowane parsery dla danego języka."),
    ("Seleziona immagine", "Wybierz obraz"),
    ("Seleziona prima il testo da formattare.", "Najpierw zaznacz tekst do sformatowania."),
    ("Seleziona prima un risultato nell'elenco.", "Najpierw wybierz wynik z listy."),
    ("Seleziona prossima occorrenza", "Zaznacz następne wystąpienie"),
    ("Seleziona tutte le occorrenze", "Zaznacz wszystkie wystąpienia"),
    ("Seleziona tutto", "Zaznacz wszystko"),
    ("Seleziona un ambiente da inserire:", "Wybierz środowisko do wstawienia:"),
    ("Seleziona un profilo.", "Proszę wybrać profil."),
    ("Seleziona uno o più file dal disco (non serve che siano aperti come tab)
e ne aggiunge il contenuto come contesto nel campo di input.", "Wybiera jeden lub więcej plików z dysku (nie muszą być otwarte jako karty)
i dodaje ich zawartość jako kontekst w polu wprowadzania."),
    ("Selezione: {n} caratteri", "Zaznaczenie: {n} znaków"),
    ("Selezione: {rows}r × {cols}c ({cells} celle)", "Zaznaczenie: {rows}w × {cols}k ({cells} komórek)"),
    ("Separatore", "Separator"),
    ("Separatore di colonna", "Separator kolumn"),
    ("Separatore:", "Separator:"),
    ("Server LSP non disponibile.", "Serwer LSP niedostępny."),
    ("Sessioni salvate:", "Zapisane sesje:"),
    ("Sezionamento", "Sekcjonowanie"),
    ("Sezione", "Sekcja"),
    ("Sezione *", "Sekcja *"),
    ("Sfoglia directory", "Przeglądaj katalog"),
    ("Sfoglia e seleziona la cartella di ricerca", "Przeglądaj i wybierz folder wyszukiwania"),
    ("Sfoglia...", "Przeglądaj..."),
    ("Sfoglia…", "Przeglądaj…"),
    ("Share SMB:", "Udział SMB:"),
    ("Shell", "Powłoka"),
    ("Simboli folding", "Symbole zwijania"),
    ("Simboli letterali", "Symbole literopodobne"),
    ("Simboli miscellanei", "Różne symbole"),
    ("Simboli rapidi:", "Szybkie symbole:"),
    ("Simboli valuta", "Symbole walut"),
    ("Sincronizza cursore", "Synchronizuj kursor"),
    ("Sincronizza cursore tra pannelli", "Synchronizuj kursory między panelami"),
    ("Sincronizza zoom tra pannelli", "Synchronizuj powiększenie między panelami"),
    ("Sincronizzazione FTP fallita — controlla il pannello FTP", "Synchronizacja FTP nieudana — sprawdź panel FTP"),
    ("Sincronizzazione cursore ↔ anteprima", "Synchronizacja kursora ↔ podglądu"),
    ("Singola riga (\\n)", "Pojedynczy wiersz (\\n)"),
    ("Sinistra:", "Lewa:"),
    ("Sistema", "System"),
    ("Snippet per linguaggio", "Fragmenty kodu (Snippets)"),
    ("Sola lettura", "Tylko do odczytu"),
    ("Solo pagina", "Tylko strona"),
    ("Somma", "Suma"),
    ("Somma tutti i valori nel range
Es: =SUM(A1:A10)", "Suma wszystkich wartości w zakresie
Np: =SUM(A1:A10)"),
    ("Somma: {val}", "Suma: {val}"),
    ("Sopra", "Powyżej"),
    ("Sostituire tutte le occorrenze di \"{query}\" in {count} file?

Verranno SCRITTI {count} file su disco.", "Zastąpić wszystkie wystąpienia \"{query}\" w {count} plikach?

Zostanie ZAPISANYCH {count} plików na dysku."),
    ("Sostituire {count} occorrenze di \"{query}\" in '{file}'?", "Zastąpić {count} wystąpień \"{query}\" w '{file}'?"),
    ("Sostituisce \\hline con i comandi booktabs:
  riga 0 → \\toprule
  righe intermedie → \\midrule
  riga finale → \\bottomrule
Richiede \\usepackage{booktabs}", "Zastępuje \\hline poleceniami booktabs:
  wiersz 0 → \\toprule
  środkowe wiersze → \\midrule
  ostatni wiersz → \\bottomrule
Wymaga \\usepackage{booktabs}"),
    ("Sostituisce il contenuto dell'editor attivo con l'ultima risposta AI.
Se la risposta contiene un unico blocco codice, viene estratto automaticamente;
altrimenti viene usato il testo completo.

L'operazione è annullabile con Ctrl+Z.", "Zastępuje aktywną zawartość edytora ostatnią odpowiedzią AI.
Jeśli odpowiedź zawiera dokładnie jeden blok kodu, jest on wyodrębniany automatycznie;
w przeciwnym razie używany jest cały tekst.

Operację można cofnąć za pomocą Ctrl+Z."),
    ("Sostituisce il testo in tutti i documenti aperti", "Zastąp tekst we wszystkich otwartych dokumentach"),
    ("Sostituisce la prossima occorrenza trovata", "Zastąp następne znalezione wystąpienie"),
    ("Sostituisce la query trovata nel risultato selezionato con il testo del campo qui sopra", "Zastępuje wyszukany ciąg w zaznaczonym wyniku tekstem z pola powyżej"),
    ("Sostituisce le corrispondenze una alla volta, con conferma per ciascuna", "Zastępuj dopasowania jedno po jednym, z potwierdzeniem"),
    ("Sostituisce tutte le corrispondenze nei file su disco", "Zastąp wszystkie dopasowania w plikach na dysku"),
    ("Sostituisce tutte le occorrenze della query nell'editor corrente con il testo del campo qui sopra", "Zastępuje wszystkie wystąpienia wyszukanego ciągu w bieżącym edytorze tekstem z pola powyżej"),
    ("Sostituisce tutte le occorrenze nel documento", "Zastąp wszystkie wystąpienia w dokumencie"),
    ("Sostituisci con", "Zamień na"),
    ("Sostituisci con:", "Zastąp:"),
    ("Sostituisci in tutti i documenti aperti", "Zastąp we wszystkich otwartych dokumentach"),
    ("Sostituisci in tutti i file", "Zastąp we wszystkich plikach"),
    ("Sostituisci nei file", "Zastąp w plikach"),
    ("Sostituisci questa corrispondenza", "Zastąp to dopasowanie"),
    ("Sostituisci selezionato", "Zastąp zaznaczone"),
    ("Sostituisci tutte le corrispondenze in questo file", "Zastąp wszystkie dopasowania w tym pliku"),
    ("Sostituisci tutte le occorrenze in TUTTI i file dei risultati.
ATTENZIONE: scrive i file su disco.", "Zastąp we WSZYSTKICH plikach wyników.
UWAGA: zapisuje pliki na dysku."),
    ("Sostituisci tutti", "Zastąp wszystko"),
    ("Sostituisci uno per uno", "Zastępuj jeden po jednym"),
    ("Sostituisci...", "Zastąp..."),
    ("Sostituite {count} occorrenze in {n_files} file.", "Zastąpiono {count} wystąpień w {n_files} plikach."),
    ("Sostituite {count} occorrenze.", "Zastąpiono {count} wystąpień."),
    ("Sostituzione (backreference)", "Zastępowanie (odwołanie wsteczne)"),
    ("Sostituzione in corso...", "Zamienianie..."),
    ("Sotto", "Poniżej"),
    ("Sotto-sottosezione", "Pod-podsekcja"),
    ("Sotto-sottosezione *", "Pod-podsekcja *"),
    ("Sottodirectory", "Podkatalogi"),
    ("Sottolineato", "Podkreślenie"),
    ("Sottosezione", "Podsekcja"),
    ("Sottosezione *", "Podsekcja *"),
    ("Sottostringa: n caratteri da posizione start
Es: =MID(A1,2,5)", "Podciąg: n znaków od pozycji start
Np: =MID(A1,2,5)"),
    ("Sovrascrivi", "Nadpisz"),
    ("Spaziatura verticale", "Odstęp pionowy"),
    ("Spazio Orizzontale", "Odstęp poziomy"),
    ("Spiega", "Wyjaśnij"),
    ("Sposta giù", "Przesuń w dół"),
    ("Sposta il mouse sulla griglia", "Przesuń mysz nad siatką"),
    ("Sposta minimap a sinistra/destra", "Przesuń minimapę lewo/prawo"),
    ("Sposta su", "Przesuń w górę"),
    ("Sposta tab nell'altro pannello", "Przenieś kartę do drugiego panelu"),
    ("Spostare il file '{name}' nel cestino?", "Przenieść plik '{name}' do kosza?"),
    ("Spostare la cartella '{name}' e tutto il suo contenuto nel cestino?", "Przenieść folder '{name}' wraz z całą zawartością do kosza?"),
    ("Stai usando l'ultima versione disponibile ({current}).
Nessun aggiornamento necessario.", "Używasz najnowszej dostępnej wersji ({current}).
Aktualizacja nie jest wymagana."),
    ("Stampa", "Drukuj"),
    ("Stampa il documento PDF", "Drukuj dokument PDF"),
    ("Stampa...", "Drukuj..."),
    ("Statistica", "Statystyka"),
    ("Statistiche colonna…", "Statystyki kolumny…"),
    ("Stile bibliografia", "Styl bibliografii"),
    ("Stile:", "Styl:"),
    ("Stili di carattere", "Style znaków"),
    ("Strumenti", "Narzędzia"),
    ("Struttura", "Struktura"),
    ("Struttura JSON/XML", "Struktura JSON/XML"),
    ("Struttura LaTeX", "Struktura LaTeX"),
    ("Struttura documento", "Struktura dokumentu"),
    ("Struttura sezione", "Poziom sekcji"),
    ("Su", "Góra"),
    ("Su:", "Góra:"),
    ("Successivo (F3)", "Następny (F3)"),
    ("Suggerimenti", "Sugestie"),
    ("Supporta il progetto (PayPal)...", "Wspomóż projekt (PayPal)..."),
    ("SyncTeX attivo: clicca sul PDF per andare alla riga nel sorgente", "SyncTeX aktywny: kliknij PDF, aby przejść do wiersza źródłowego"),
    ("Sì", "Tak"),
    ("Sì → git stash push  (salva le modifiche non committate)
No → git stash pop   (ripristina le modifiche salvate)", "Tak → git stash push (zapisz niezatwierdzone zmiany)
Nie → git stash pop (przywróć zapisane zmiany)"),
    ("Tabella", "Tabela"),
    ("Tabella Markdown", "Tabela Markdown"),
    ("Tabella caricata: usa il pulsante 'Esporta' per salvarla su file.", "Tabela załadowana: użyj przycisku „Eksportuj”, aby zapisać ją do pliku."),
    ("Tabella rapida", "Szybka tabela"),
    ("Tabulazione  \\t", "Tabulator  \\t"),
    ("Taglia", "Wytnij"),
    ("Taglia margini bianchi", "Przytnij białe marginesy"),
    ("Taglio a Destra (Right)", "Przycięcie z prawej"),
    ("Taglio a Sinistra (Left)", "Przycięcie z lewej"),
    ("Taglio in Alto (Top)", "Przycięcie z góry"),
    ("Taglio in Basso (Bottom)", "Przycięcie z dołu"),
    ("Task", "Zadanie"),
    ("Task completato", "Zadanie zakończone"),
    ("Task fallito", "Zadanie nieudane"),
    ("Tema", "Motyw"),
    ("Tema attivo:", "Aktywny motyw:"),
    ("Tema esportato in {path}", "Motyw wyeksportowany do {path}"),
    ("Tema importato: {name}", "Motyw zaimportowany: {name}"),
    ("Termina processo", "Zakończ proces"),
    ("Terminale", "Terminal"),
    ("Terminale esterno", "Terminal zewnętrzny"),
    ("Terminale non disponibile: inizializzazione OpenGL fallita (GLX/EGL).
Imposta LIBGL_ALWAYS_SOFTWARE=1 prima del lancio se mancano i driver GPU.", "Terminal niedostępny: inicjalizacja OpenGL nie powiodła się (GLX/EGL).
Ustaw LIBGL_ALWAYS_SOFTWARE=1 przed uruchomieniem, jeśli brakuje sterowników GPU."),
    ("Terminale:", "Terminal:"),
    ("Terminato con errore (codice {code}).", "Zakończono z błędem (kod {code})."),
    ("Terminatore di riga impostato a {ending}.", "Koniec linii ustawiony na {ending}."),
    ("Terzo elemento", "Trzeci element"),
    ("Test unitari", "Testy jednostkowe"),
    ("Testa", "Test"),
    ("Testa connessione", "Test połączenia"),
    ("Tester Espressioni Regolari", "Tester wyrażeń regularnych"),
    ("Tester espressioni regolari...", "Tester wyrażeń regularnych..."),
    ("Testo (smart)", "Tekst (smart)"),
    ("Testo alt:", "Tekst alternatywny:"),
    ("Testo completo", "Pełny tekst"),
    ("Testo da cercare in tutti i documenti aperti", "Tekst do wyszukania we wszystkich otwartych dokumentach"),
    ("Testo da cercare nei file. Supporta espressioni regolari se l'opzione è attiva.", "Tekst do wyszukania w plikach. Obsługuje wyrażenia regularne, gdy włączone."),
    ("Testo da inserire su ogni riga…", "Tekst do wstawienia w każdym wierszu…"),
    ("Testo del link:", "Tekst łącza:"),
    ("Testo dell'abstract.", "Tekst streszczenia."),
    ("Testo di input…", "Tekst wejściowy…"),
    ("Testo di test", "Tekst testowy"),
    ("Testo esteso della didascalia (opzionale)", "Rozszerzony tekst podpisu (opcjonalnie)"),
    ("Testo esteso:", "Rozszerzony tekst:"),
    ("Testo normale", "Zwykły tekst"),
    ("Testo sostitutivo da applicare a tutti i documenti aperti", "Tekst zastępczy do zastosowania we wszystkich otwartych dokumentach"),
    ("Testo sostitutivo. Lascia vuoto per eliminare le corrispondenze.", "Tekst zastępujący. Zostaw puste, aby usunąć dopasowania."),
    ("Testo sostitutivo. Puoi usare \\1, \\2… per i gruppi regex.", "Tekst zastępczy. Użyj \\1, \\2… dla odwołań do grup regex."),
    ("Testo sostituzione…", "Tekst zastępujący…"),
    ("Testo su due colonne.", "Tekst na dwóch kolumnach."),
    ("Testo:", "Tekst:"),
    ("Tipo", "Typ"),
    ("Tipo di indentazione", "Typ wcięcia"),
    ("Tipo:", "Typ:"),
    ("Tipografia intelligente", "Inteligentna typografia"),
    ("Tipografia intelligente (virgolette, em dash, ellissi)", "Inteligentna typografia (cudzysłowy, myślnik, wielokropek)"),
    ("Token disponibili: {tokens}", "Dostępne znaczniki: {tokens}"),
    ("Toolbar linguaggio (LaTeX/Markdown)", "Pasek języka (LaTeX/Markdown)"),
    ("Totale pagine", "Łączna liczba stron"),
    ("Traduci commenti", "Tłumacz komentarze"),
    ("Traduttore colori", "Translator kolorów"),
    ("Trascina un file dal pannello file: al centro lo apri qui, su un bordo crei un nuovo pannello", "Przeciągnij plik z przeglądarki plików: na środku otworzy się tutaj, na krawędzi utworzy nowy panel"),
    ("Trascinare qui i file da aprire.", "Upuść pliki tutaj, aby je otworzyć."),
    ("Trasparente", "Przezroczyste"),
    ("Trova l'occorrenza precedente (Shift+F3)", "Znajdź poprzednie wystąpienie (Shift+F3)"),
    ("Trova la prossima occorrenza (F3)", "Znajdź następne wystąpienie (F3)"),
    ("Trova precedente", "Znajdź poprzedni"),
    ("Trova successivo", "Znajdź następny"),
    ("Trova tutte le occorrenze e mostrale per la sostituzione selettiva", "Znajdź wszystkie wystąpienia i wyświetl je do selektywnej zamiany"),
    ("Trova tutto", "Znajdź wszystko"),
    ("Trovate {count} corrispondenze in {files} file.
Sostituire tutte? I file su disco verranno modificati.", "Znaleziono {count} dopasowanie(ń) w {files} pliku(ach).
Zastąpić wszystkie? Pliki na dysku zostaną zmodyfikowane."),
    ("Trovato! Compila i campi dalla scheda \"Nuova voce\".", "Znaleziono! Wypełnij pola w zakładce \"Nowy wpis\"."),
    ("Tu", "Ty"),
    ("Tutte le righe (ri-esegue la query senza limite)", "Wszystkie wiersze (ponownie uruchamia zapytanie bez limitu)"),
    ("Tutte le righe come dati", "Wszystkie wiersze jako dane"),
    ("Tutti i file (*)", "Wszystkie pliki (*)"),
    ("URL del motore di ricerca. Usa {query} come segnaposto per la parola cercata.
Esempio: https://example.com/search?q={query}", "Adres URL wyszukiwarki. Użyj {query} jako symbolu zastępczego dla wyszukiwanego słowa.
Przykład: https://example.com/search?q={query}"),
    ("Ultimi n caratteri da destra
Es: =RIGHT(A1,4)", "Ostatnie n znaków od prawej
Np: =RIGHT(A1,4)"),
    ("Unisce due o più stringhe
Es: =CONCAT(A1,\" \",B1)", "Połącz dwa lub więcej ciągów
Np: =CONCAT(A1,\" \",B1)"),
    ("Unisci colonne:", "Scal kolumny:"),
    ("Unisci righe", "Połącz wiersze"),
    ("Upload fallito — vedi barra di stato.", "Wysyłanie nie powiodło się — sprawdź pasek stanu."),
    ("Upload fallito: {error}", "Wysyłanie nie powiodło się: {error}"),
    ("Usa booktabs  (\\toprule / \\midrule / \\bottomrule)", "Użyj booktabs  (\\toprule / \\midrule / \\bottomrule)"),
    ("Usa booktabs (\\toprule, \\midrule, \\bottomrule)", "Użyj booktabs (\\toprule, \\midrule, \\bottomrule)"),
    ("Usa espressioni regolari nella ricerca nei file", "Użyj wyrażeń regularnych podczas wyszukiwania w plikach"),
    ("Usa espressioni regolari nella ricerca su tutti i documenti aperti", "Użyj wyrażeń regularnych podczas wyszukiwania we wszystkich dokumentach"),
    ("Usa spazi al posto di tab", "Używaj spacji zamiast tabulacji"),
    ("Usa tabulazioni (invece di spazi)", "Używaj tabulacji (zamiast spacji)"),
    ("Utente:", "Użytkownik:"),
    ("Utilità", "Narzędzia"),
    ("Vai a pagina {n}", "Przejdź do strony {n}"),
    ("Vai a... (file, riga, simbolo)", "Przejdź do... (plik, wiersz, symbol)"),
    ("Vai all'errore precedente", "Przejdź do poprzedniego błędu kompilacji"),
    ("Vai all'errore successivo", "Przejdź do następnego błędu kompilacji"),
    ("Vai alla corrispondenza (parentesi/ambiente)", "Przejdź do pasującego nawiasu"),
    ("Vai alla definizione", "Przejdź do definicji"),
    ("Vai alla home", "Przejdź do katalogu domowego"),
    ("Vai alla riga", "Przejdź do wiersza"),
    ("Vai alla riga (1 – {max}):", "Przejdź do wiersza (1 – {max}):"),
    ("Vai alla riga...", "Przejdź do wiersza..."),
    ("Valore", "Wartość"),
    ("Valore assoluto
Es: =ABS(A1)", "Wartość bezwzględna
Np: =ABS(A1)"),
    ("Valore attributo", "Wartość atrybutu"),
    ("Valore iniziale:", "Wartość początkowa:"),
    ("Valore massimo nel range
Es: =MAX(C1:C100)", "Wartość maksymalna w zakresie
Np: =MAX(C1:C100)"),
    ("Valore minimo nel range
Es: =MIN(C1:C100)", "Wartość minimalna w zakresie
Np: =MIN(C1:C100)"),
    ("Valori tutti zero", "Wszystkie wartości są równe zero"),
    ("Variabili disponibili", "Dostępne zmienne"),
    ("Varianza", "Wariancja"),
    ("Varie tecniche", "Różne techniczne"),
    ("Verbose (x)", "Tryb opisowy (x)"),
    ("Verde", "Zielony"),
    ("Versione", "Wersja"),
    ("Versione su disco aperta per confronto.", "Wersja dyskowa otwarta do porównania."),
    ("Versione {version} disponibile.", "Dostępna jest wersja {version}."),
    ("Viola", "Fioletowy"),
    ("Virgola  ,", "Przecinek  ,"),
    ("Vista divisa", "Widok podzielony"),
    ("Visualizza", "Widok"),
    ("Visualizzatore Hex", "Przeglądarka szesnastkowa"),
    ("Visualizzatore PDF", "Przeglądarka PDF"),
    ("Visualizzazione", "Wyświetlanie"),
    ("Vuoto", "Puste"),
    ("WORKGROUP  oppure  DOMINIO.LOCAL", "WORKGROUP  lub  DOMENA.LOCAL"),
    ("Web Search", "Wyszukiwanie w sieci"),
    ("X  —  auto-width  [tabularx]", "X  —  auto-szerokość  [tabularx]"),
    ("Zona di split:", "Strefa podziału:"),
    ("Zona morta modalità dattilografo:", "Martwa strefa trybu maszynisty:"),
    ("Zoom 100%", "Powiększenie 100%"),
    ("Zoom avanti  [Ctrl++]", "Powiększ  [Ctrl++]"),
    ("Zoom indietro  [Ctrl+-]", "Pomniejsz  [Ctrl+-]"),
    ("Zoom predefinito", "Resetuj powiększenie"),
    ("[Errore] {error}", "[Błąd] {error}"),
    ("[Nessun comando '{action}' nel profilo {profile}]", "[Brak polecenia '{action}' w profilu {profile}]"),
    ("[Nessun profilo per {suffix}]", "[Brak profilu dla {suffix}]"),
    ("\\[…\\]  (blocco)", "\\[…\\]  (blok)"),
    ("\\begin{align}  (allineata)", "\\begin{align}  (wyrównane)"),
    ("\\begin{equation}  (equazione numerata)", "\\begin{equation}  (numerowane)"),
    ("\\begin{gather}  (raccolta)", "\\begin{gather}  (zgrupowane)"),
    ("\\label{}  (etichetta)", "\\label{}  (etykieta)"),
    ("\\ref{}  (riferimento)", "\\ref{}  (odniesienie)"),
    ("align (multi-riga numerata)", "align (wielowierszowa numerowana)"),
    ("align* (multi-riga non numerata)", "align* (wielowierszowa nienumerowana)"),
    ("c  —  centro", "c  —  środek"),
    ("capitolo", "rozdział"),
    ("centrato", "wyśrodkowany"),
    ("col", "kol"),
    ("colonna corrente del cursore", "bieżąca kolumna kursora"),
    ("destra", "prawy"),
    ("directory del file", "katalog pliku"),
    ("eq:etichetta (opzionale)", "eq:etykieta (opcjonalnie)"),
    ("equation (numerata)", "equation (numerowana)"),
    ("equation* (non numerata)", "equation* (nienumerowana)"),
    ("es.  red   #FF5500   255,85,0   rgb(0,128,255)   hsl(200,80%,50%)", "np.  red   #FF5500   255,85,0   rgb(0,128,255)   hsl(200,80%,50%)"),
    ("es. (\\w+)\\s+(\\d+)", "np. (\\w+)\\s+(\\d+)"),
    ("es. 11111111", "np. 11111111"),
    ("es. 255", "np. 255"),
    ("es. 377", "np. 377"),
    ("es. 400 oppure 50%", "np. 400 lub 50%"),
    ("es. E = mc^2  oppure  \\frac{a}{b} = \\sqrt{c^2 - d^2}", "np. E = mc^2  lub  \\frac{a}{b} = \\sqrt{c^2 - d^2}"),
    ("es. FF", "np. FF"),
    ("es. \\1 - \\2  oppure  \\g<nome>", "np. \\1 - \\2 lub \\g<name>"),
    ("es. documents  oppure  homes", "np. documents  lub  homes"),
    ("es. llr  o  l|c|r", "np. llr  lub  l|c|r"),
    ("es. myterm --workdir {DIR}", "np. myterm --workdir {DIR}"),
    ("estensione con punto", "rozszerzenie z kropką"),
    ("file corrente", "bieżący plik"),
    ("file,riga,colonna,testo", "plik,wiersz,kolumna,tekst"),
    ("git add . + git commit — Apre un dialog per scegliere
i file da includere e scrivere il messaggio di commit.", "git add . + git commit — Otwiera okno dialogowe wyboru
plików do dołączenia i napisania wiadomości o zatwierdzeniu."),
    ("git pull — Scarica e integra le modifiche dal remote.
Mantiene il repo locale sincronizzato con il server.", "git pull — Pobierz i zintegruj zmiany ze zdalnego repozytorium.
Utrzymuje lokalne repozytorium w synchronizacji z serwerem."),
    ("git push — Carica i commit locali sul remote.
Richiede almeno un remote configurato (es. origin).", "git push — Wyślij lokalne zatwierdzenia do zdalnego repozytorium.
Wymaga co najmniej jednego skonfigurowanego zdalnego (np. origin)."),
    ("gruppo {n}", "grupa {n}"),
    ("iNVERTI mAIUSCOLO/mINUSCOLO", "oDWRÓĆ pRZYPADEK"),
    ("immagine", "obraz"),
    ("it", "pl"),
    ("l  —  sinistra", "l  —  lewo"),
    ("link", "łącze"),
    ("minuscolo", "małe litery"),
    ("minuti", "minut"),
    ("modificato", "zmieniony"),
    ("mount.cifs non trovato.
Installa: sudo apt install cifs-utils", "mount.cifs nie znaleziono.
Zainstaluj: sudo apt install cifs-utils"),
    ("nessuno", "brak"),
    ("nome file con estensione", "nazwa pliku z rozszerzeniem"),
    ("nome file senza estensione", "nazwa pliku bez rozszerzenia"),
    ("o", "lub"),
    ("paragrafo", "paragraf"),
    ("paramiko non installato.
Esegui: pip install paramiko", "paramiko nie jest zainstalowane.
Uruchom: pip install paramiko"),
    ("parole", "słów"),
    ("parte", "część"),
    ("percorso completo del file", "pełna ścieżka do pliku"),
    ("percorso completo senza estensione", "pełna ścieżka bez rozszerzenia"),
    ("piccola", "mała"),
    ("p{3cm}  —  paragrafo", "p{3cm}  —  paragraf"),
    ("r  —  destra", "r  —  prawo"),
    ("riga corrente del cursore", "bieżący wiersz kursora"),
    ("riga {line:>5}  col {col}", "wiersz {line:>5}  kol {col}"),
    ("selezione", "zaznaczenie"),
    ("senza_nome", "bez tytułu"),
    ("sezione", "sekcja"),
    ("sinistra", "lewy"),
    ("sintassi", "składnia"),
    ("sottoparagrafo", "podparagraf"),
    ("sottosezione", "podsekcja"),
    ("sottosottosezione", "podpodsekcja"),
    ("tab:etichetta", "tab:etykieta"),
    ("tabularx  —  larghezza fissa (col X)", "tabularx  —  stała szerokość (kol. X)"),
    ("tabulary  —  colonne adattive (L/C/R)", "tabulary  —  adaptacyjne kolumny (L/C/R)"),
    ("testo letterale qui", "dosłowny tekst tutaj"),
    ("vuoto = non applicabile", "puste = nie dotyczy"),
    ("xltabular  —  multipage + larghezza fissa", "xltabular  —  wielostronny + stała szerokość"),
    ("{DIR} = cartella del file corrente", "{DIR} = folder bieżącego pliku"),
    ("{count} elementi in {path}", "{count} elementów w {path}"),
    ("{count} file hanno modifiche non salvate.
Salvare tutto prima di chiudere?", "{count} pliki mają niezapisane zmiany.
Zapisać wszystko przed zamknięciem?"),
    ("{count} parole", "{count} słów"),
    ("{count} simboli trovati  {lang}", "Znaleziono {count} symboli  {lang}"),
    ("{current} di {total}", "{current} z {total}"),
    ("{matches} corrispondenze", "{matches} dopasowań"),
    ("{n} file ausiliari rimossi: {files}", "Usunięto {n} plików pomocniczych: {files}"),
    ("{n} match trovati", "Znaleziono {n} dopasowań"),
    ("{n} numeri trovati", "Znaleziono {n} liczb"),
    ("{n} pagine", "{n} stron"),
    ("|  —  singolo", "|  —  pojedynczy"),
    ("||  —  doppio", "||  —  podwójny"),
    ("È disponibile una nuova versione!
Versione corrente: {current}
Nuova versione: {latest}

Vuoi aprire la pagina per scaricare l'aggiornamento?", "Dostępna jest nowa wersja!
Obecna wersja: {current}
Nowa wersja: {latest}

Czy chcesz otworzyć stronę pobierania aktualizacji?"),
    ("— Nessun profilo —", "— Brak profili —"),
    ("— automatico —", "— automatyczny —"),
    ("… {n} problemi in altri file del workspace (non mostrati)", "… {n} problemów w innych plikach obszaru roboczego (ukrytych)"),
    ("↗ Vai alla riga", "↗ Przejdź do wiersza"),
    ("↵ Enter o doppio click per aprire la sezione nel manuale", "↵ Enter lub kliknij dwukrotnie, aby otworzyć sekcję w instrukcji"),
    ("⇅ Scambia", "⇅ Zamień"),
    ("− Righe sel.", "− Usuń wiersze"),
    ("⌫ Pulisci", "⌫ Wyczyść"),
    ("① Pannello 1", "① Panel 1"),
    ("② Pannello 2", "② Panel 2"),
    ("─────── Separatore ───────", "─────── Separator ───────"),
    ("■ Stop", "■ Zatrzymaj"),
    ("▶  Profilo attivo:  <b>{name}</b>", "▶  Aktywny profil:  <b>{name}</b>"),
    ("▶ Esegui", "▶ Uruchom"),
    ("▶ {action} in corso — profilo: {profile} …", "▶ {action} uruchomione — profil: {profile} …"),
    ("⚠  Modifiche non salvate", "⚠  Niezapisane zmiany"),
    ("⚠ 'cryptography' non installata.
Solo XOR e Caesar disponibili.
Installa con: pip install cryptography", "⚠ Biblioteka 'cryptography' nie jest zainstalowana.
Dostępne tylko XOR i szyfr Cezara.
Zainstaluj: pip install cryptography"),
    ("⚠ Con dimensioni specificate viene inserito HTML (<img>): non tutti i renderer Markdown supportano questo formato.", "⚠ Gdy podano wymiary, wstawiany jest HTML (<img>): nie wszystkie narzędzia Markdown obsługują ten format."),
    ("⚠ Conflitto con: {action}", "⚠ Konflikt z: {action}"),
    ("⚠ Directory non valida", "⚠ Nieprawidłowy katalog"),
    ("⚠ Inserisci il testo da cercare", "⚠ Wprowadź tekst do wyszukania"),
    ("⚠ Regex non valida: {error}", "⚠ Nieprawidłowy regex: {error}"),
    ("⚠ ollama non raggiungibile", "⚠ ollama niedostępna"),
    ("⚠️ [Magic Comment ignorato: il file root '{file}' non esiste in {dir}]", "⚠️ [Magic Comment zignorowany: plik główny '{file}' nie znaleziony w {dir}]"),
    ("⚠️ [Magic Comment richiede '{program}', ma nessun profilo di build corrisponde: uso il profilo configurato]", "⚠️ [Magic Comment żąda '{program}', ale nie znaleziono pasującego profilu kompilacji: używam skonfigurowanego profilu]"),
    ("⚡ Modalità Draft (nessun pdf prodotto)", "⚡ Tryb roboczy (bez PDF)"),
    ("✅ Applica modifiche e Chiudi", "✅ Zastosuj zmiany i zamknij"),
    ("✏ Chiedi sulla selezione", "✏ Zapytaj o zaznaczenie"),
    ("✏ Sostituisci questa occorrenza", "✏ Zastąp to wystąpienie"),
    ("✏ Sostituisci tutte le occorrenze", "✏ Zastąp wszystkie wystąpienia"),
    ("✓  Override salvato (sovrascrive il built-in)", "✓  Nadpisanie zapisane (zastępuje wbudowane)"),
    ("✓  Profilo salvato", "✓  Profil zapisany"),
    ("✓ Aperto: {path}", "✓ Otwarto: {path}"),
    ("✓ Caricato: {path}", "✓ Wysłano: {path}"),
    ("✓ Connesso a {user}@{host}:{port}", "✓ Połączono z {user}@{host}:{port}"),
    ("✓ Creato: {path}", "✓ Utworzono: {path}"),
    ("✓ Montata: {path}", "✓ Zamontowano: {path}"),
    ("✓ Share montata con successo:
{path}", "✓ Udział zamontowany pomyślnie:
{path}"),
    ("✓ Share montata in:
{path}

Puoi aprire i file direttamente da quella cartella.", "✓ Udział zamontowany w:
{path}

Możesz otwierać pliki bezpośrednio z tego folderu."),
    ("✓ Sostituite {count} occorrenze in {files} file", "✓ Zastąpiono {count} wystąpień w {files} pliku(ach)"),
    ("✓ {count} occorrenze", "✓ {count} wystąpień"),
    ("✓ {matches} corrispondenze", "✓ {matches} dopasowań"),
    ("✓ {matches} corrispondenze in {files} file", "✓ {matches} dopasowań w {files} pliku(ach)"),
    ("✔ Profilo attivo (impostato manualmente)", "✔ Aktywny profil (ustawiony ręcznie)"),
    ("✔ Profilo attivo per il file corrente", "✔ Aktywny profil dla bieżącego pliku"),
    ("✕ Annulla", "✕ Anuluj"),
    ("✗  Inserisci un nome per il profilo", "✗  Wprowadź nazwę profilu"),
    ("✗  PDF non trovato  — profilo: {profile}", "✗  PDF nie znaleziono  — profil: {profile}"),
    ("✗ Pulisci", "✗ Wyczyść"),
    ("✦ Installa ora", "✦ Zainstaluj teraz"),
    ("✨ Genera SQL", "✨ Generuj SQL"),
    ("⬅ Copia a Sinistra", "⬅ Kopiuj w lewo"),
    ("⬇ Esporta…", "⬇ Eksportuj…"),
    ("🎨 Colore {color_num}: {count} occorrenze evidenziate", "🎨 Kolor {color_num}: podświetlono {count} wystąpień"),
    ("🎨 Tutti i mark rimossi", "🎨 Wyczyszczono wszystkie zaznaczenia"),
    ("💾  Salva corrente...", "💾  Zapisz bieżącą..."),
    ("💾 Salva", "💾 Zapisz"),
    ("💾 Salva immagine…", "💾 Zapisz obraz…"),
    ("📁 Nuova cartella", "📁 Nowy folder"),
    ("📂  Carica", "📂  Wczytaj"),
    ("📂 Cerca nei file", "📂 Szukaj w plikach"),
    ("📄 Chiedi sul file", "📄 Zapytaj o plik"),
    ("📄 Nuovo file", "📄 Nowy plik"),
    ("📊 Column Statistics", "📊 Statystyki kolumny"),
    ("📊 Column Statistics  (copiato)", "📊 Statystyki kolumny  (skopiowano)"),
    ("📋 Copia come CSV", "📋 Kopiuj jako CSV"),
    ("📋 Copia output", "📋 Kopiuj wyjście"),
    ("📋 Copia posizione (file:riga)", "📋 Kopiuj pozycję (plik:wiersz)"),
    ("📋 Copia testo riga", "📋 Kopiuj tekst wiersza"),
    ("📋 Copia tutti i risultati", "📋 Kopiuj wszystkie wyniki"),
    ("📋 Copia tutto", "📋 Kopiuj wszystko"),
    ("📤 Esporta/Salva come…", "📤 Eksportuj/Zapisz jako…"),
    ("🔍  Filtra oggetti…", "🔍 Filtruj obiekty…"),
    ("🔍 \"{query}\"  ({total} occorrenze in {n_files} file)", "🔍 \"{query}\"  ({total} wystąpień w {n_files} plikach)"),
    ("🔍 \"{query}\" — 1 occorrenza in 1 file", "🔍 \"{query}\" — {total} wystąpienie w {n_files} pliku"),
    ("🔍 \"{query}\" — {total} occorrenz{s} in {n_files} file{fs}", "🔍 \"{query}\" — {total} wystąpień w {n_files} plikach"),
    ("🔍 Cerca nei risultati…", "🔍 Szukaj w wynikach…"),
    ("🔍 Cerca nel documento", "🔍 Szukaj w dokumencie"),
    ("🔍 Cerca nel documento aperto…", "🔍 Szukaj w otwartym dokumencie…"),
    ("🔍 Filtra nei risultati", "🔍 Filtruj wyniki"),
    ("🔍 Filtra risultati…", "🔍 Filtruj wyniki…"),
    ("🔍 Filtra:", "🔍 Filtruj:"),
    ("🔍 Ricerca in corso…", "🔍 Wyszukiwanie…"),
    ("🗑  Elimina", "🗑  Usuń"),
    ("🗑 Pulisci", "🗑 Wyczyść"),
    ("🗑 Pulisci tutti i risultati", "🗑 Wyczyść wszystkie wyniki"),
    ("🪄 [Magic Comment rilevato: compilo file root -> {root}]", "🪄 [Magic Comment wykryty: kompiluję plik główny -> {root}]"),
    ("🪄 [Magic Comment: compilo con {program} (profilo: {profile})]", "🪄 [Magic Comment: kompiluję z {program} (profil: {profile})]"),
];

/// Tabella per codice lingua (`it` non ha tabella: identità).
pub fn table(lang: &str) -> Option<&'static [(&'static str, &'static str)]> {
    match lang {
        "en" => Some(EN),
        "de" => Some(DE),
        "es" => Some(ES),
        "fr" => Some(FR),
        "pl" => Some(PL),
        _ => None,
    }
}
