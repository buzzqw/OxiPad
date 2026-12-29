//! AI Assistant (P-01), come `plugins/ai_plugin.py`: dock «AI Assistant»
//! (Ctrl+Alt+A) con provider Anthropic, OpenAI, Gemini, DeepSeek, Ollama e
//! llama.cpp. La chat è in stile Claude/ChatGPT: header compatto con
//! provider, modello, ricarica, impostazioni e pulizia; area conversazione
//! a tutta altezza con stato vuoto e suggerimenti; azioni della risposta
//! (copia, rigenera, al file, diff, nuovo tab) sotto l'ultima risposta;
//! composer fisso in basso con contesto, allegati, azioni rapide, stima
//! token/costo e invio/stop. «Opzioni» raccoglie Extended Thinking,
//! «Modifica inline» e «Prompt di sistema». Restano pensieri richiudibili,
//! comandi slash (/explain /fix /refactor /doc /test /review /optimize
//! /file), allegati di testo/immagini (immagini per Anthropic e Gemini),
//! «↻» per ricaricare i modelli dal provider e «⚙» per le chiavi (nel file
//! segreti, 0600), gli URL locali e il massimo di token.
//!
//! Meglio di upstream: la risposta Markdown è disegnata con i blocchi di
//! codice veri (non HTML in un QTextBrowser), la richiesta gira in un
//! thread senza bloccare nulla e «Ferma» la chiude subito; i modelli
//! Anthropic sono quelli attuali, con il pensiero adattivo e il ripiego
//! lato server in caso di rifiuto. Manca JetBrains AI: l'OAuth di upstream
//! usa un client_id che JetBrains non ha mai registrato.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use base64::Engine as _;
use iced::widget::{column, markdown, row, text_editor};
#[cfg(test)]
use serde_json::{Value, json};

use super::*;

pub const DOCK: usize = 10;
pub const DOCK_WIDTH: u16 = 460;
pub const INPUT_ID: &str = "oxipad-ai-input";
const DEFAULT_MAX_TOKENS: u32 = 64_000;
const ATTACH_MAX_CHARS: usize = 200_000;
const IMAGE_MAX_BYTES: u64 = 5_000_000;

pub struct Provider {
    pub id: &'static str,
    pub name: &'static str,
    pub models: &'static [&'static str],
    pub default: &'static str,
    pub key_hint: &'static str,
    pub note: &'static str,
    pub local: bool,
    pub vision: bool,
}

pub const PROVIDERS: [Provider; 6] = [
    Provider {
        id: "anthropic",
        name: "Anthropic (Claude)",
        models: &[
            "claude-opus-5-5",
            "claude-sonnet-5-5",
            "claude-haiku-5-5",
            "claude-fable-5-2",
        ],
        default: "claude-opus-5-5",
        key_hint: "Chiave Anthropic: console.anthropic.com/settings/keys  (formato: sk-ant-...)",
        note: "API key da console.anthropic.com (separata dall'abbonamento Claude Pro)",
        local: false,
        vision: true,
    },
    Provider {
        id: "openai",
        name: "OpenAI (ChatGPT)",
        models: &["gpt-5", "gpt-5-mini", "gpt-4.1", "gpt-4o", "o3", "o3-mini"],
        default: "gpt-5",
        key_hint: "Chiave OpenAI: platform.openai.com/api-keys  (formato: sk-...)",
        note: "",
        local: false,
        vision: false,
    },
    Provider {
        id: "gemini",
        name: "Google Gemini",
        models: &[
            "gemini-2.5-pro",
            "gemini-2.5-flash",
            "gemini-2.5-flash-lite",
            "gemini-2.0-flash",
        ],
        default: "gemini-2.5-flash",
        key_hint: "Chiave Gemini: aistudio.google.com/app/apikey  (formato: AIza...)",
        note: "",
        local: false,
        vision: true,
    },
    Provider {
        id: "deepseek",
        name: "DeepSeek",
        models: &["deepseek-v4-pro", "deepseek-v4-flash"],
        default: "deepseek-v4-pro",
        key_hint: "Chiave DeepSeek: platform.deepseek.com/api_keys  (formato: sk-...)",
        note: "deepseek-v4-pro espone la catena di ragionamento (thinking).",
        local: false,
        vision: false,
    },
    Provider {
        id: "ollama",
        name: "Ollama (locale)",
        models: &[
            "llama3.2",
            "llama3.1",
            "mistral",
            "codestral",
            "qwen2.5-coder",
            "deepseek-coder-v2",
        ],
        default: "llama3.2",
        key_hint: "",
        note: "Nessuna chiave necessaria. Imposta l'URL del server Ollama.",
        local: true,
        vision: false,
    },
    Provider {
        id: "llamacpp",
        name: "LlamaCPP (locale)",
        models: &["llama-3.2", "llama-3.1", "mistral-7b", "codestral"],
        default: "llama-3.2",
        key_hint: "",
        note: "Nessuna chiave necessaria. Imposta l'URL del server llama-server (default: http://localhost:8080).",
        local: true,
        vision: false,
    },
];

/// Prezzi per milione di token (ingresso, uscita).
const MODEL_COST: [(&str, f64, f64); 10] = [
    ("claude-opus-5-5", 4.0, 20.0),
    ("claude-sonnet-5-5", 2.0, 10.0),
    ("claude-haiku-5-5", 0.1, 0.5),
    ("claude-fable-5-2", 8.0, 40.0),
    ("claude-opus-5", 5.0, 25.0),
    ("claude-sonnet-5", 2.0, 10.0),
    ("gpt-4o", 5.0, 15.0),
    ("gpt-4o-mini", 0.15, 0.6),
    ("deepseek-chat", 0.27, 1.10),
    ("deepseek-reasoner", 0.55, 2.19),
];

/// Le otto azioni di upstream: etichetta e richiesta (le prime quattro
/// hanno un pulsante, le altre sono in «Altro ▾»).
pub const ACTIONS: [(&str, &str); 8] = [
    (
        "Spiega",
        "Spiega questo codice in modo chiaro e conciso, riga per riga se necessario.",
    ),
    (
        "Refactoring",
        "Refactorizza questo codice migliorando leggibilità, struttura e manutenibilità senza cambiare il comportamento esterno.",
    ),
    (
        "Docstring",
        "Scrivi una docstring completa e professionale per questa funzione/classe, con parametri, return e esempi.",
    ),
    (
        "Correggi bug",
        "Analizza questo codice, identifica i bug e proponi la versione corretta con spiegazione.",
    ),
    (
        "Ottimizza",
        "Ottimizza questo codice per performance e memoria, spiegando le modifiche.",
    ),
    (
        "Test unitari",
        "Scrivi test unitari esaustivi per questo codice con il framework di test abituale del linguaggio.",
    ),
    (
        "Review",
        "Fai una code review professionale: sicurezza, performance, leggibilità, edge case.",
    ),
    (
        "Traduci commenti",
        "Traduci tutti i commenti e le stringhe UI di questo codice in italiano.",
    ),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    User,
    Assistant,
    System,
}

#[derive(Debug, Clone)]
pub struct Image {
    pub name: String,
    pub media_type: String,
    pub data: String,
}

#[derive(Debug)]
pub struct Message {
    pub role: Role,
    pub content: String,
    pub images: Vec<Image>,
    /// Markdown già analizzato (solo risposte dell'assistente). In
    /// streaming cresce con [`Self::push_text`]: iced rianalizza solo
    /// l'ultimo blocco, mentre prima ogni pezzo ricevuto rianalizzava
    /// l'intera risposta (O(n²) sulle risposte lunghe).
    items: markdown::Content,
}

impl Clone for Message {
    fn clone(&self) -> Self {
        // `markdown::Content` non è `Clone`: si rianalizza il testo.
        Self::new(self.role, self.content.clone()).with_images(self.images.clone())
    }
}

impl Message {
    fn with_images(mut self, images: Vec<Image>) -> Self {
        self.images = images;
        self
    }

    fn new(role: Role, content: String) -> Self {
        let items = if role == Role::Assistant {
            markdown::Content::parse(&content)
        } else {
            markdown::Content::new()
        };
        Self {
            role,
            content,
            images: Vec::new(),
            items,
        }
    }

    /// Accoda un pezzo della risposta in streaming.
    fn push_text(&mut self, piece: &str) {
        self.content.push_str(piece);
        self.items.push_str(piece);
    }
}

/// Dove va la risposta con «✏ Inline edit»: scheda e selezione (o tutto).
#[derive(Debug, Clone, Copy)]
struct InlineTarget {
    tab: TabId,
    range: Option<(u64, u64)>,
}

struct Running {
    cancel: Arc<AtomicBool>,
    started: Instant,
    chars: usize,
    inline: Option<InlineTarget>,
    usage: Option<String>,
    output_tokens: u64,
    speed: Option<f64>,
}

impl std::fmt::Debug for Running {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Running")
    }
}

#[derive(Debug, Default)]
pub struct Ai {
    pub provider: usize,
    pub model: String,
    /// Modelli ricaricati dal provider (sostituiscono l'elenco fisso).
    fetched: HashMap<&'static str, Vec<String>>,
    pub thinking: bool,
    pub inline: bool,
    pub options_open: bool,
    pub system_open: bool,
    pub system: String,
    pub input: text_editor::Content,
    pub history: Vec<Message>,
    /// Vista formattata Markdown (opzionale); di default le risposte sono
    /// testo selezionabile e copiabile.
    pub formatted: bool,
    /// Contenuti selezionabili delle risposte (indice nel messaggio).
    response_editors: HashMap<usize, text_editor::Content>,
    /// Testo sorgente per cui è stato creato ogni editor selezionabile.
    response_sources: HashMap<usize, String>,
    pub pending_images: Vec<Image>,
    pub thoughts: String,
    pub thoughts_open: bool,
    running: Option<Running>,
    generation: u64,
    pub status: String,
    loaded: bool,
    /// Impronta dell'ultimo contesto di file allegato alla chat.
    file_ctx: Option<u64>,
    /// Chat nata dal pannello Git: l'AI può proporre comandi git.
    pub git_agent: bool,
    /// Comandi che modificano il repository, in attesa di conferma.
    pub git_pending: Vec<gitview::AiCommand>,
    /// Giri automatici di comandi di sola lettura dall'ultimo messaggio dell'utente.
    git_rounds: u8,
    /// Messaggi in attesa mentre una generazione è in corso.
    pub queue: Vec<(String, Vec<Image>)>,
    /// Sottocomandi git di scrittura approvati «sempre» (persistiti).
    git_allowed: Vec<String>,
    /// Modifica testuale proposta da `/replace`, in attesa di conferma.
    pub edit_pending: Option<PendingEdit>,
}

#[derive(Debug, Clone)]
pub struct SettingsUi {
    pub keys: Vec<String>,
    pub show: Vec<bool>,
    pub max_tokens: String,
    pub acp_command: String,
    pub insecure_tls: bool,
}

#[derive(Debug, Clone)]
pub struct PendingEdit {
    pub old: String,
    pub new: String,
    pub preview: String,
}

#[derive(Debug, Clone)]
pub enum Stream {
    Text(String),
    Think(String),
    Usage(u64, u64),
    Speed(f64),
    Note(String),
    Done,
    Error(String),
}

#[derive(Debug, Clone)]
pub enum Edit {
    Provider(ProviderChoice),
    Model(String),
    RefreshModels,
    ModelsLoaded(&'static str, Result<Vec<String>, String>),
    Thinking(bool),
    Inline(bool),
    OptionsToggle,
    SystemToggle,
    System(String),
    AskFile,
    AskSelection,
    Action(usize),
    More(MoreChoice),
    AddContext,
    Attach,
    Attached(Vec<PathBuf>),
    ClearImages,
    Input(text_editor::Action),
    Send,
    Stop,
    Event(u64, Stream),
    Tick,
    ToFile,
    Diff,
    NewTab,
    Copy,
    Regenerate,
    Clear,
    ThoughtsToggle,
    /// Esito dei comandi git di sola lettura eseguiti per l'AI.
    GitReadDone(String),
    /// Esegue il comando in attesa con questo indice (dopo conferma).
    GitRun(usize),
    /// Approva per tutta la sessione questo sottocomando non distruttivo ed esegue.
    GitAlways(usize),
    GitRunDone(String, Result<String, String>),
    GitDismiss(usize),
    /// Svuota la coda dei messaggi in attesa.
    ClearQueue,
    AcpDone(Result<String, String>),
    ApplyPending,
    DismissPending,
    SettingsAcp(String),
    SettingsTls(bool),
    Link(String),
    ResponseAction(usize, text_editor::Action),
    ResponseMenu(usize),
    SelectResponse(usize),
    Formatted(bool),
    SettingsOpen,
    SettingsKey(usize, String),
    SettingsShow(usize),
    SettingsMax(String),
    SettingsOk,
    SettingsCancel,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderChoice(pub usize);

impl std::fmt::Display for ProviderChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(PROVIDERS[self.0].name)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MoreChoice(pub usize);

impl std::fmt::Display for MoreChoice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&crate::i18n::tr(ACTIONS[self.0].0))
    }
}

pub fn key_setting(pid: &str) -> String {
    format!("ai/{pid}_key")
}

fn local_url(settings: &AppSettings, pid: &str) -> String {
    let saved = settings.secret(&key_setting(pid));
    if !saved.trim().is_empty() {
        return saved.trim().trim_end_matches('/').to_string();
    }
    if pid == "ollama" {
        "http://localhost:11434".into()
    } else {
        "http://localhost:8080".into()
    }
}

/// Configurazione per il builtin `oxipad.ai`: gli stessi provider,
/// modello, system prompt, max token e segreti di questo pannello,
/// così plugin e build panel non hanno un secondo store AI. Oggetto
/// vuoto se nessun provider è mai stato scelto (resta il percorso
/// legacy endpoint/modello/chiave singola).
pub(crate) fn plugin_ai_args(settings: &AppSettings) -> serde_json::Value {
    let provider_id = settings.get_string("ai/provider");
    let Some(provider) = PROVIDERS.iter().find(|entry| entry.id == provider_id) else {
        return serde_json::json!({});
    };
    let mut model = settings.get_string("ai/assistant_model");
    if model.trim().is_empty() {
        model = provider.default.to_string();
    }
    let max_tokens: u32 = settings
        .get_string("ai/max_tokens")
        .trim()
        .parse()
        .unwrap_or(DEFAULT_MAX_TOKENS)
        .clamp(256, 1_000_000);
    let (api_key, base_url) = if provider.local {
        (String::new(), local_url(settings, provider.id))
    } else {
        (settings.secret(&key_setting(provider.id)), String::new())
    };
    serde_json::json!({
        "ai_provider": provider.id,
        "ai_model": model,
        "ai_system": settings.get_string("ai/system_prompt"),
        "ai_max_tokens": max_tokens,
        "ai_api_key": api_key,
        "ai_base_url": base_url,
        "ai_insecure_tls": settings.ai_insecure_tls(),
    })
}

/// Template AI per `ai_chat` (ABI 3 dei plugin WASM): stessa
/// configurazione di `plugin_ai_args`, ma come `ChatRequest` pronta
/// per l'host dei plugin. Il guest non vede mai chiave né URL: qui
/// stanno solo in memoria host. `None` se nessun provider è scelto.
pub(crate) fn plugin_ai_template(
    settings: &AppSettings,
) -> Option<std::sync::Arc<oxi_ai::ChatRequest>> {
    let provider_id = settings.get_string("ai/provider");
    let provider = PROVIDERS.iter().find(|entry| entry.id == provider_id)?;
    let mut model = settings.get_string("ai/assistant_model");
    if model.trim().is_empty() {
        model = provider.default.to_string();
    }
    let max_tokens: u32 = settings
        .get_string("ai/max_tokens")
        .trim()
        .parse()
        .unwrap_or(DEFAULT_MAX_TOKENS)
        .clamp(256, 1_000_000);
    let (api_key, base_url) = if provider.local {
        (String::new(), local_url(settings, provider.id))
    } else {
        (settings.secret(&key_setting(provider.id)), String::new())
    };
    Some(std::sync::Arc::new(oxi_ai::ChatRequest {
        provider: provider.id.to_string(),
        base_url,
        model,
        api_key,
        system: settings.get_string("ai/system_prompt"),
        max_tokens,
        thinking: false,
        insecure_tls: settings.ai_insecure_tls(),
        messages: Vec::new(),
    }))
}

pub fn validate_key(pid: &str, key: &str) -> Option<&'static str> {
    let key = key.trim();
    match pid {
        "anthropic" if !key.starts_with("sk-ant-") => {
            Some("La chiave Anthropic sembra incorretta: deve iniziare con 'sk-ant-'.")
        }
        "openai" if !key.starts_with("sk-") => {
            Some("La chiave OpenAI sembra incorretta: deve iniziare con 'sk-'.")
        }
        "gemini" if !key.starts_with("AIza") => {
            Some("La chiave Gemini sembra incorretta: deve iniziare con 'AIza'.")
        }
        "deepseek" if !key.starts_with("sk-") => {
            Some("La chiave DeepSeek sembra incorretta: deve iniziare con 'sk-'.")
        }
        _ => None,
    }
}

/// Se la risposta ha un solo blocco ```…```, il suo contenuto; altrimenti
/// tutto il testo (come `_extract_code_block`).
pub fn extract_code_block(text: &str) -> String {
    let mut blocks = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find("```") {
        let after = &rest[start + 3..];
        let Some(newline) = after.find('\n') else {
            break;
        };
        let info = &after[..newline];
        if info.contains(char::is_whitespace) && !info.trim().is_empty() {
            rest = &after[newline..];
            continue;
        }
        let body = &after[newline + 1..];
        let Some(end) = body.find("```") else {
            break;
        };
        blocks.push(&body[..end]);
        rest = &body[end + 3..];
    }
    match blocks.as_slice() {
        [one] => one.trim_end_matches('\n').to_string(),
        _ => text.to_string(),
    }
}

fn active_sheet(state: &State) -> Option<&sheet_tab::SheetTab> {
    let tab = state.active()?;
    state.sheet_tabs.get(&tab)
}

fn code_of(state: &State, limit: usize, selection_first: bool) -> Option<(String, String)> {
    if let Some(sheet) = active_sheet(state) {
        let (code, _) = sheet.ai_csv(selection_first, limit);
        if code.trim().is_empty() {
            return None;
        }
        return Some(("csv".to_string(), code));
    }
    let editor = state.active_editor()?;
    let selected = editor.selected_text();
    let code = if selection_first && !selected.trim().is_empty() {
        selected.to_string()
    } else {
        editor.text().to_string()
    };
    if code.trim().is_empty() {
        return None;
    }
    let language = crate::active_path(state)
        .and_then(|path| path.extension().map(|e| e.to_string_lossy().into_owned()))
        .unwrap_or_default();
    Some((language, code.chars().take(limit).collect()))
}

/// Contenuto della tabella restituita dall'AI (primo blocco recintato,
/// preferendo CSV/TSV; altrimenti tutto il testo).
fn answer_table(answer: &str) -> String {
    let mut blocks = Vec::new();
    let mut rest = answer;
    while let Some(start) = rest.find("```") {
        let after = &rest[start + 3..];
        let Some(newline) = after.find('\n') else {
            break;
        };
        let info = after[..newline].trim().to_ascii_lowercase();
        let body = &after[newline + 1..];
        let Some(end) = body.find("```") else {
            break;
        };
        blocks.push((info, body[..end].trim_end_matches('\n').to_string()));
        rest = &body[end + 3..];
    }
    if blocks.is_empty() {
        return answer.trim().to_string();
    }
    if let Some((_, body)) = blocks
        .iter()
        .find(|(info, _)| info == "csv" || info == "tsv")
    {
        return body.clone();
    }
    blocks
        .into_iter()
        .next()
        .map(|(_, body)| body)
        .unwrap_or_default()
}

/// Comandi slash di upstream: il prompt trasformato, o `None` se non è uno.
pub fn slash_command(state: &State, text: &str) -> Option<String> {
    let command = text.trim();
    let (language, code) = code_of(state, 8000, true).unwrap_or_default();
    let ask = |prompt: &str| format!("{prompt}:\n\n```{language}\n{code}\n```");
    let table: [(&str, &str); 7] = [
        (
            "/explain",
            "Spiega questo codice in modo chiaro e conciso, riga per riga se necessario",
        ),
        (
            "/fix",
            "Trova e correggi tutti i bug in questo codice. Mostra il codice corretto",
        ),
        (
            "/refactor",
            "Refactorizza questo codice migliorando leggibilità e manutenibilità senza cambiare il comportamento",
        ),
        (
            "/doc",
            "Scrivi una docstring completa per questo codice con parametri, return type ed esempi",
        ),
        (
            "/test",
            "Scrivi test unitari completi per questo codice con il framework di test abituale del linguaggio",
        ),
        (
            "/review",
            "Fai una code review professionale: sicurezza, performance, leggibilità, edge case",
        ),
        (
            "/optimize",
            "Ottimizza questo codice per performance e memoria, spiegando le modifiche",
        ),
    ];
    table
        .iter()
        .find(|(prefix, _)| command.starts_with(prefix))
        .map(|(_, prompt)| ask(prompt))
}

fn provider(ai: &Ai) -> &'static Provider {
    &PROVIDERS[ai.provider.min(PROVIDERS.len() - 1)]
}

fn models(ai: &Ai) -> Vec<String> {
    let p = provider(ai);
    match ai.fetched.get(p.id) {
        Some(list) if !list.is_empty() => list.clone(),
        _ => p.models.iter().map(|m| m.to_string()).collect(),
    }
}

fn thinking_supported(ai: &Ai) -> bool {
    match provider(ai).id {
        "anthropic" => true,
        "deepseek" => ai.model.contains("pro") || ai.model.contains("reasoner"),
        _ => false,
    }
}

/// Carica provider, modello e system prompt salvati (la prima volta).
pub(crate) fn ensure_loaded(state: &mut State) {
    if state.ai.loaded {
        return;
    }
    let settings = &state.settings;
    let provider = settings.get_string("ai/provider");
    let model = settings.get_string("ai/assistant_model");
    let system = settings.get_string("ai/system_prompt");
    let allowed = settings.string_list("ai/git_allowed");
    let ai = &mut state.ai;
    ai.loaded = true;
    ai.git_allowed = allowed;
    ai.provider = PROVIDERS.iter().position(|p| p.id == provider).unwrap_or(0);
    ai.model = if model.is_empty() {
        PROVIDERS[ai.provider].default.to_string()
    } else {
        model
    };
    ai.system_open = !system.is_empty();
    ai.system = system;
}

fn save_choice(state: &mut State) {
    let id = provider(&state.ai).id.to_string();
    let model = state.ai.model.clone();
    state.settings.set_string("ai/provider", &id);
    state.settings.set_string("ai/assistant_model", &model);
}

/// Apre (o chiude) il dock e porta il cursore nella casella.
pub fn toggle(state: &mut State) -> Task<Msg> {
    if state.panels.dock_open(DOCK) {
        state.panels.set_dock(DOCK, false);
        return Task::none();
    }
    open(state)
}

pub fn open(state: &mut State) -> Task<Msg> {
    ensure_loaded(state);
    let dock = open_dock(state, DOCK);
    state.set_editor_keyboard(false);
    Task::batch([dock, operation::focus(INPUT_ID)])
}

fn set_input(ai: &mut Ai, value: &str) {
    ai.input = text_editor::Content::with_text(value);
    ai.input
        .perform(text_editor::Action::Move(text_editor::Motion::DocumentEnd));
}

/// Apre il pannello AI con `text` già nella casella (da inviare a mano).
pub fn prefill(state: &mut State, text: &str) -> Task<Msg> {
    let open = open(state);
    set_input(&mut state.ai, text);
    open
}

/// Contesto del documento attivo per i messaggi normali: se c'è una
/// selezione di testo non vuota allega solo quella, altrimenti il file.
fn message_context(state: &State) -> Option<String> {
    file_context_with(state, true)
}

/// Contesto «Chiedi sul file»: nome, linguaggio e contenuto del file attivo.
fn file_context(state: &State) -> Option<String> {
    file_context_with(state, false)
}

fn file_context_with(state: &State, selection_first: bool) -> Option<String> {
    let name = crate::active_path(state)
        .and_then(|path| path.file_name().map(|n| n.to_string_lossy().into_owned()))
        .unwrap_or_else(|| "file".to_string());
    if let Some(sheet) = active_sheet(state) {
        let (code, truncated) = sheet.ai_csv(false, 10_000);
        if code.trim().is_empty() {
            return None;
        }
        let sheet_name = sheet.sheets.get(sheet.sheet).cloned().unwrap_or_default();
        let truncated_note = if truncated {
            " The table above is truncated: do not rewrite the whole sheet.\n"
        } else {
            ""
        };
        return Some(format!(
            "File: {name} (spreadsheet)\nSheet: {sheet_name}\nActive cell: {}\n\n```csv\n{code}\n```\n\nTo modify this sheet, reply with a single ```csv block containing the full updated table (first row: headers).{truncated_note}\n\n",
            sheet.ai_address(),
        ));
    }
    let editor = state.active_editor()?;
    let selected = editor.selected_text();
    let use_selection = selection_first && !selected.trim().is_empty();
    let code = if use_selection {
        selected.to_string()
    } else {
        editor.text().to_string()
    };
    if code.trim().is_empty() {
        return None;
    }
    let code: String = code.chars().take(10_000).collect();
    let language = crate::active_path(state)
        .and_then(|path| path.extension().map(|e| e.to_string_lossy().into_owned()))
        .unwrap_or_default();
    let suffix = if use_selection {
        " (selected text)"
    } else {
        ""
    };
    Some(format!(
        "File: {name}{suffix}\n\n```{language}\n{code}\n```\n\n"
    ))
}

pub fn ask_about_file(state: &mut State) -> Task<Msg> {
    let open = open(state);
    if let Some(context) = file_context(state) {
        set_input(&mut state.ai, &context);
    }
    open
}

pub fn ask_about_selection(state: &mut State) -> Task<Msg> {
    let has_selection = active_sheet(state).is_some_and(sheet_tab::SheetTab::has_multi_selection)
        || state
            .active_editor()
            .is_some_and(|editor| !editor.selected_text().trim().is_empty());
    if !has_selection {
        return ask_about_file(state);
    }
    let open = open(state);
    if let Some((language, code)) = code_of(state, 8000, true) {
        set_input(&mut state.ai, &format!("```{language}\n{code}\n```\n\n"));
    }
    open
}

pub fn quick_action(state: &mut State, index: usize) -> Task<Msg> {
    let open = open(state);
    let Some((language, code)) = code_of(state, 8000, true) else {
        state.status = "Niente da chiedere: il documento è vuoto".to_string();
        return open;
    };
    let Some((_, prompt)) = ACTIONS.get(index) else {
        return open;
    };
    set_input(
        &mut state.ai,
        &format!("{prompt}\n\n```{language}\n{code}\n```"),
    );
    Task::batch([open, send(state)])
}

fn push_system(ai: &mut Ai, text: impl Into<String>) {
    ai.history.push(Message::new(Role::System, text.into()));
}

/// Una richiesta pronta per il thread.
#[derive(Debug, Clone)]
pub struct Request {
    pub pid: &'static str,
    pub base: String,
    pub model: String,
    pub key: String,
    pub messages: Vec<Message>,
    pub system: String,
    pub max_tokens: u32,
    pub thinking: bool,
    pub insecure_tls: bool,
}

/// Registra un'azione dell'assistente nel log di audit persistente.
pub(crate) fn audit(state: &mut State, entry: impl Into<String>) {
    let mut log = state.settings.string_list("ai/audit_log");
    let stamp = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
    log.push(format!("{stamp}  {}", entry.into()));
    if log.len() > 100 {
        let excess = log.len() - 100;
        log.drain(..excess);
    }
    state.settings.set_string_list("ai/audit_log", &log);
}

fn active_cwd(state: &State) -> std::path::PathBuf {
    crate::active_path(state)
        .and_then(|path| path.parent().map(Path::to_path_buf))
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("."))
}

fn push_local(state: &mut State, user: String, reply: String) {
    state.ai.history.push(Message::new(Role::User, user));
    state.ai.history.push(Message::new(Role::Assistant, reply));
    state.ai.input = text_editor::Content::new();
}

fn send(state: &mut State) -> Task<Msg> {
    ensure_loaded(state);
    let mut text = state.ai.input.text().trim().to_string();
    if text.is_empty() {
        return Task::none();
    }
    if matches!(text.trim(), "/clear" | "/reset" | "/new") {
        let _ = update(state, Edit::Clear);
        state.ai.status = "✓ Nuova chat: contesto azzerato".into();
        return Task::none();
    }
    if let Some(query) = text
        .strip_prefix("/help")
        .or_else(|| text.strip_prefix("/oxipad"))
    {
        let reply = crate::manual_assistant_reply(query.trim());
        state.ai.history.push(Message::new(Role::User, text));
        state.ai.history.push(Message::new(Role::Assistant, reply));
        state.ai.input = text_editor::Content::new();
        state.ai.status = "✓ Manuale OxiPad (locale, senza provider)".into();
        return Task::none();
    }
    if let Some(rest) = text.strip_prefix("/goto ") {
        let line: u64 = rest.trim().parse().unwrap_or(1).max(1);
        let tab = state.active();
        if let Some(editor) = state.active_editor_mut() {
            let offset = editor.offset_for(line - 1, 0);
            editor.set_selection(Selection::caret(offset));
            editor.ensure_cursor_visible();
        }
        let _ = tab;
        push_local(state, text, format!("Vai alla riga {line}."));
        audit(state, format!("tool goto {line}"));
        state.ai.status = "✓ Tool goto".into();
        return Task::none();
    }
    if let Some(rest) = text.strip_prefix("/find ") {
        let query = rest.trim().to_string();
        if query.is_empty() {
            push_local(state, text, "Uso: `/find <testo>`".into());
            return Task::none();
        }
        state.find_query = query.clone();
        push_local(state, text, format!("Cerco «{query}» nel documento."));
        audit(state, format!("tool find {query}"));
        return crate::update(state, crate::Msg::FindStep(true));
    }
    if text.trim() == "/build" {
        push_local(
            state,
            text,
            "Avvio la compilazione del documento attivo.".into(),
        );
        audit(state, "tool build");
        return crate::run_action(state, crate::menu::Action::Build);
    }
    if let Some(rest) = text.strip_prefix("/replace ") {
        let Some((old, new)) = rest.split_once("=>") else {
            push_local(state, text, "Uso: `/replace <vecchio> => <nuovo>`".into());
            return Task::none();
        };
        let old = old.trim().to_string();
        let new = new.trim().to_string();
        if old.is_empty() {
            push_local(state, text, "Il testo da sostituire è vuoto.".into());
            return Task::none();
        }
        let preview = state
            .active_editor()
            .and_then(|editor| {
                let text = editor.text();
                let at = text.find(&old)?;
                let line_start = text[..at].rfind('\n').map_or(0, |i| i + 1);
                let line_end = text[at..].find('\n').map_or(text.len(), |i| at + i);
                let line = &text[line_start..line_end];
                let replaced = line.replacen(&old, &new, 1);
                Some(format!("- {line}\n+ {replaced}"))
            })
            .unwrap_or_else(|| "(nessuna occorrenza nel documento attivo)".into());
        state.ai.edit_pending = Some(PendingEdit { old, new, preview });
        push_local(
            state,
            text,
            "Modifica pronta: controlla il diff e premi «Applica».".into(),
        );
        state.ai.status = "⏳ Modifica in attesa di conferma".into();
        return Task::none();
    }
    if let Some(rest) = text.strip_prefix("/acp ") {
        let prompt = rest.trim().to_string();
        let command = state.settings.get_string("ai/acp_command");
        if command.trim().is_empty() {
            push_system(
                &mut state.ai,
                "⚠ Comando ACP non configurato: impostalo in ⚙ (ai/acp_command), es. `opencode acp`.",
            );
            return Task::none();
        }
        if prompt.is_empty() {
            push_local(state, text, "Uso: `/acp <prompt>`".into());
            return Task::none();
        }
        state.ai.history.push(Message::new(Role::User, text));
        state.ai.input = text_editor::Content::new();
        state.ai.status = "⟳ Agente ACP in esecuzione…".into();
        audit(state, format!("acp {command}"));
        let cwd = active_cwd(state);
        let (sender, receiver) = futures::channel::oneshot::channel();
        std::thread::spawn(move || {
            let _ = sender.send(crate::acp::run_once(&command, &cwd, &prompt));
        });
        state.ai.generation += 1;
        return Task::perform(receiver, |result| {
            Msg::Ai(Edit::AcpDone(
                result.unwrap_or_else(|_| Err("ACP interrotto".into())),
            ))
        });
    }
    if state.ai.running.is_some() {
        let images = std::mem::take(&mut state.ai.pending_images);
        state.ai.queue.push((text, images));
        state.ai.input = text_editor::Content::new();
        state.ai.status = format!("⏳ In coda: {} messaggi", state.ai.queue.len());
        return Task::none();
    }
    if text.starts_with('/') {
        if text.trim() == "/file" {
            state.ai.input = text_editor::Content::new();
            return update(state, Edit::Attach);
        }
        if let Some(prompt) = slash_command(state, &text) {
            text = prompt;
        }
    } else if !text.contains("```") {
        // Finché l'utente non dice altrimenti si lavora sul file attivo
        // («Chiedi sul file»): lo si allega al primo messaggio e di nuovo
        // solo se il file è cambiato o è stato modificato. Con una
        // selezione attiva si manda solo il testo selezionato.
        if let Some(context) = message_context(state) {
            use std::hash::{Hash, Hasher};
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            context.hash(&mut hasher);
            let fingerprint = hasher.finish();
            if state.ai.file_ctx != Some(fingerprint) {
                state.ai.file_ctx = Some(fingerprint);
                text = format!("{context}{text}");
            }
        }
    }
    let p = provider(&state.ai);
    let key = if p.local {
        String::new()
    } else {
        state.settings.secret(&key_setting(p.id))
    };
    if !p.local && key.trim().is_empty() {
        push_system(
            &mut state.ai,
            format!(
                "⚠ Chiave API mancante — apri ⚙ per configurarla.\n{}",
                p.key_hint
            ),
        );
        return Task::none();
    }
    if let Some(warning) = validate_key(p.id, &key) {
        push_system(&mut state.ai, format!("⚠ {warning}"));
    }
    if !state.ai.pending_images.is_empty() && !p.vision {
        push_system(
            &mut state.ai,
            format!(
                "⚠ Le immagini in coda non sono supportate dal provider '{}' (solo Anthropic e Google Gemini). Cambia provider o rimuovi le immagini.",
                p.name
            ),
        );
        return Task::none();
    }
    let inline = if state.ai.inline {
        state.active().and_then(|tab| {
            let editor = state.documents.get(&tab)?;
            let selection = editor.selection();
            let (a, b) = (selection.anchor.0, selection.head.0);
            Some(InlineTarget {
                tab,
                range: (a != b).then(|| (a.min(b), a.max(b))),
            })
        })
    } else {
        None
    };
    let base = if p.local {
        local_url(&state.settings, p.id)
    } else {
        String::new()
    };
    let max_tokens = state
        .settings
        .get_string("ai/max_tokens")
        .parse()
        .unwrap_or(DEFAULT_MAX_TOKENS);
    let ai = &mut state.ai;
    let mut entry = Message::new(Role::User, text);
    entry.images = std::mem::take(&mut ai.pending_images);
    ai.history.push(entry);
    ai.input = text_editor::Content::new();
    request(state, base, key, max_tokens, inline)
}

fn request(
    state: &mut State,
    base: String,
    key: String,
    max_tokens: u32,
    inline: Option<InlineTarget>,
) -> Task<Msg> {
    let thinking = state.ai.thinking && thinking_supported(&state.ai);
    let ai = &mut state.ai;
    let p = provider(ai);
    let request = Request {
        pid: p.id,
        base,
        model: ai.model.clone(),
        key,
        messages: ai
            .history
            .iter()
            .filter(|m| m.role != Role::System)
            .cloned()
            .collect(),
        system: ai.system.trim().to_string(),
        max_tokens,
        thinking,
        insecure_tls: state.settings.ai_insecure_tls(),
    };
    ai.generation += 1;
    let generation = ai.generation;
    let cancel = Arc::new(AtomicBool::new(false));
    ai.running = Some(Running {
        cancel: cancel.clone(),
        started: Instant::now(),
        chars: 0,
        inline,
        usage: None,
        output_tokens: 0,
        speed: None,
    });
    ai.thoughts.clear();
    ai.thoughts_open = false;
    ai.status = format!("⟳ {} sta elaborando… (0s)", ai.model);
    let (sender, receiver) = futures::channel::mpsc::unbounded();
    std::thread::spawn(move || {
        let sender_events = sender.clone();
        let result = stream(&request, &cancel, move |event| {
            let _ = sender_events.unbounded_send(event);
        });
        let _ = sender.unbounded_send(match result {
            Ok(()) => Stream::Done,
            Err(error) => Stream::Error(error),
        });
    });
    Task::run(receiver, move |event| {
        Msg::Ai(Edit::Event(generation, event))
    })
}

/// Avvia il prossimo messaggio in coda, se nessuna generazione è attiva.
fn send_next_queued(state: &mut State) -> Task<Msg> {
    if state.ai.running.is_some() || state.ai.queue.is_empty() {
        return Task::none();
    }
    let (text, images) = state.ai.queue.remove(0);
    set_input(&mut state.ai, &text);
    state.ai.pending_images = images;
    send(state)
}

/// Richiesta singola con il provider e il modello scelti nell'AI
/// Assistant (per «Genera SQL» del database e simili).
pub fn one_shot(state: &mut State, system: &str, prompt: &str) -> Result<Request, String> {
    ensure_loaded(state);
    let p = provider(&state.ai);
    let key = if p.local {
        String::new()
    } else {
        state.settings.secret(&key_setting(p.id))
    };
    if !p.local && key.trim().is_empty() {
        return Err(format!(
            "Nessun provider AI configurato: apri «AI Assistant» › ⚙ e inserisci la chiave di {}.",
            p.name
        ));
    }
    Ok(Request {
        pid: p.id,
        base: if p.local {
            local_url(&state.settings, p.id)
        } else {
            String::new()
        },
        model: state.ai.model.clone(),
        key,
        messages: vec![Message::new(Role::User, prompt.to_string())],
        system: system.to_string(),
        max_tokens: 4096,
        thinking: false,
        insecure_tls: state.settings.ai_insecure_tls(),
    })
}

/// «Provider · modello» dell'AI Assistant.
pub fn current_model(state: &State) -> String {
    let p = provider(&state.ai);
    if state.ai.model.is_empty() {
        format!("{} · {}", p.name, p.default)
    } else {
        format!("{} · {}", p.name, state.ai.model)
    }
}

/// Conversione nel tipo condiviso di `oxi-ai` (niente markdown
/// items né nomi file: qui conta solo il filo verso il provider).
fn to_chat_request(request: &Request) -> oxi_ai::ChatRequest {
    oxi_ai::ChatRequest {
        provider: request.pid.to_string(),
        base_url: request.base.clone(),
        model: request.model.clone(),
        api_key: request.key.clone(),
        system: request.system.clone(),
        max_tokens: request.max_tokens,
        thinking: request.thinking,
        insecure_tls: request.insecure_tls,
        messages: request
            .messages
            .iter()
            .map(|m| oxi_ai::ChatMessage {
                role: match m.role {
                    Role::User => oxi_ai::Role::User,
                    Role::Assistant => oxi_ai::Role::Assistant,
                    Role::System => oxi_ai::Role::System,
                },
                content: m.content.clone(),
                images: m
                    .images
                    .iter()
                    .map(|i| oxi_ai::ImagePart {
                        media_type: i.media_type.clone(),
                        data: i.data.clone(),
                    })
                    .collect(),
            })
            .collect(),
    }
}

/// Esegue la richiesta in streaming via `oxi-ai` (builder e parser
/// condivisi col builtin); `emit` riceve pezzi di testo/pensieri.
pub fn stream(request: &Request, cancel: &AtomicBool, emit: impl Fn(Stream)) -> Result<(), String> {
    let converted = to_chat_request(request);
    oxi_ai::stream(&converted, cancel, |event| {
        emit(match event {
            oxi_ai::StreamEvent::Text(text) => Stream::Text(text),
            oxi_ai::StreamEvent::Think(text) => Stream::Think(text),
            oxi_ai::StreamEvent::Usage(input, output) => Stream::Usage(input, output),
            oxi_ai::StreamEvent::Speed(speed) => Stream::Speed(speed),
            oxi_ai::StreamEvent::Note(note) => Stream::Note(note),
        })
    })
}

/// Elenco dei modelli dal provider (pulsante «↻»), via `oxi-ai`.
pub fn fetch_models_with_tls(
    pid: &str,
    key: &str,
    base: &str,
    insecure_tls: bool,
) -> Result<Vec<String>, String> {
    oxi_ai::fetch_models_tls(pid, key, base, insecure_tls)
}

fn last_response(ai: &Ai) -> Option<&str> {
    ai.history
        .iter()
        .rev()
        .find(|m| m.role == Role::Assistant)
        .map(|m| m.content.as_str())
}

/// Testo semplice leggibile di una risposta Markdown, usato nella vista
/// selezionabile (senza i marcatori `**`, `#`, backtick, ecc.).
fn markdown_plain_text(markdown: &str) -> String {
    use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};
    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES);
    options.insert(Options::ENABLE_STRIKETHROUGH);
    options.insert(Options::ENABLE_TASKLISTS);
    let mut out = String::with_capacity(markdown.len());
    let mut lists: Vec<Option<u64>> = Vec::new();
    let mut item_depth = 0usize;
    let mut table_cell = 0usize;
    let mut in_code = false;
    let newline = |out: &mut String| {
        if !out.is_empty() && !out.ends_with('\n') {
            out.push('\n');
        }
    };
    let blank_line = |out: &mut String| {
        if !out.is_empty() && !out.ends_with("\n\n") {
            if out.ends_with('\n') {
                out.push('\n');
            } else {
                out.push_str("\n\n");
            }
        }
    };
    for event in Parser::new_ext(markdown, options) {
        match event {
            Event::Start(Tag::List(start)) => lists.push(start),
            Event::End(TagEnd::List(_)) => {
                lists.pop();
                if item_depth == 0 {
                    blank_line(&mut out);
                }
            }
            Event::Start(Tag::Item) => {
                item_depth += 1;
                let marker = match lists.last_mut() {
                    Some(Some(number)) => {
                        let marker = format!("{number}. ");
                        *number += 1;
                        marker
                    }
                    _ => "• ".to_string(),
                };
                let indent = "  ".repeat(lists.len().saturating_sub(1));
                if !out.is_empty() && !out.ends_with('\n') {
                    out.push('\n');
                }
                out.push_str(&indent);
                out.push_str(&marker);
            }
            Event::End(TagEnd::Item) => {
                item_depth = item_depth.saturating_sub(1);
                newline(&mut out);
            }
            Event::Start(Tag::CodeBlock(_)) => {
                blank_line(&mut out);
                in_code = true;
            }
            Event::End(TagEnd::CodeBlock) => {
                in_code = false;
                blank_line(&mut out);
            }
            Event::Start(Tag::Heading { .. }) => newline(&mut out),
            Event::End(TagEnd::Heading(_)) => blank_line(&mut out),
            Event::Start(Tag::Paragraph) => {}
            Event::End(TagEnd::Paragraph) => {
                if item_depth > 0 {
                    newline(&mut out);
                } else {
                    blank_line(&mut out);
                }
            }
            Event::Start(Tag::BlockQuote(_)) => {
                newline(&mut out);
                out.push_str("> ");
            }
            Event::End(TagEnd::BlockQuote(_)) => blank_line(&mut out),
            Event::Start(Tag::Table(_)) => {
                blank_line(&mut out);
                table_cell = 0;
            }
            Event::Start(Tag::TableHead | Tag::TableRow) => table_cell = 0,
            Event::End(TagEnd::TableRow | TagEnd::TableHead) => out.push('\n'),
            Event::Start(Tag::TableCell) => {
                if table_cell > 0 {
                    out.push_str(" | ");
                }
                table_cell += 1;
            }
            Event::End(TagEnd::Table) => blank_line(&mut out),
            Event::Start(Tag::Image { .. }) => {}
            Event::Text(text) | Event::Code(text) => out.push_str(&text),
            Event::SoftBreak => {
                if in_code {
                    out.push('\n');
                } else {
                    out.push(' ');
                }
            }
            Event::HardBreak => out.push('\n'),
            Event::Rule => {
                newline(&mut out);
                out.push_str("────────");
                blank_line(&mut out);
            }
            Event::TaskListMarker(done) => {
                out.push_str(if done { "[x] " } else { "[ ] " });
            }
            Event::Html(_) | Event::InlineHtml(_) => {}
            Event::FootnoteReference(name) => {
                out.push_str(&format!("[{name}]"));
            }
            Event::InlineMath(text) | Event::DisplayMath(text) => out.push_str(&text),
            _ => {}
        }
    }
    let mut cleaned = String::with_capacity(out.len());
    for ch in out.chars() {
        if ch == '\n' && cleaned.ends_with("\n\n") {
            continue;
        }
        cleaned.push(ch);
    }
    cleaned.trim().to_string()
}

/// Allinea gli editor selezionabili delle risposte alla cronologia.
fn sync_response_editors(ai: &mut Ai) {
    let mut present = std::collections::HashSet::new();
    for (index, message) in ai.history.iter().enumerate() {
        if message.role != Role::Assistant {
            continue;
        }
        present.insert(index);
        let stale = ai
            .response_sources
            .get(&index)
            .is_none_or(|source| source != &message.content);
        if stale {
            let plain = markdown_plain_text(&message.content);
            ai.response_editors
                .insert(index, text_editor::Content::with_text(&plain));
            ai.response_sources.insert(index, message.content.clone());
        }
    }
    ai.response_editors
        .retain(|index, _| present.contains(index));
    ai.response_sources
        .retain(|index, _| present.contains(index));
}

/// Il codice della risposta, con l'a capo finale se il documento lo ha
/// (altrimenti l'ultima riga risulterebbe cambiata).
fn answer_like(answer: &str, document: &str) -> String {
    let mut code = extract_code_block(answer);
    if document.ends_with('\n') && !code.ends_with('\n') {
        code.push('\n');
    }
    code
}

fn replace_in_editor(editor: &mut oxi_editor::Editor, range: Option<(u64, u64)>, text: &str) {
    let (start, end) = range.unwrap_or((0, editor.buffer().len_bytes()));
    let length = editor.buffer().len_bytes();
    editor.set_selection(Selection {
        anchor: oxi_editor::ByteOffset(start.min(length)),
        head: oxi_editor::ByteOffset(end.min(length)),
    });
    editor.insert(text);
}

fn finish(state: &mut State) {
    let Some(running) = state.ai.running.take() else {
        return;
    };
    let elapsed = running.started.elapsed().as_secs_f64();
    // Velocità esatta dai server locali, altrimenti stimata sul tempo.
    let speed = running.speed.or_else(|| {
        (running.output_tokens > 0 && elapsed > 0.0)
            .then_some(running.output_tokens as f64 / elapsed)
    });
    let mut status = format!("✓ {} — {elapsed:.1}s", state.ai.model);
    if let Some(usage) = &running.usage {
        status.push_str(&format!("  {usage}"));
    }
    if let Some(speed) = speed {
        status.push_str(&format!("  {speed:.1} tok/s"));
    }
    state.ai.status = status;
    if let Some(target) = running.inline
        && let Some(answer) = last_response(&state.ai).map(extract_code_block)
        && let Some(editor) = state.documents.get_mut(&target.tab)
    {
        replace_in_editor(editor, target.range, &answer);
        state.status = "AI: risposta applicata nell'editor (Ctrl+Z annulla)".into();
    }
}

/// Dopo la risposta di una chat Git: i comandi di sola lettura partono subito
/// e il loro esito torna all'AI; quelli che scrivono aspettano la conferma.
fn git_followup(state: &mut State) -> Task<Msg> {
    if !state.ai.git_agent {
        return Task::none();
    }
    let Some(reply) = last_response(&state.ai).map(str::to_string) else {
        return Task::none();
    };
    let root = crate::git_panel::root(state);
    let mut reads = Vec::new();
    for line in gitview::parse_git_blocks(&reply) {
        match gitview::classify_ai_command(&line) {
            Ok(mut command) if command.write => {
                let sub = command.args.first().cloned().unwrap_or_default();
                let allowed =
                    !command.danger && state.ai.git_allowed.iter().any(|entry| entry == &sub);
                if allowed {
                    reads.push(command);
                } else {
                    if !state.ai.git_pending.contains(&command) {
                        if let Some(root) = &root {
                            command.preview = gitview::command_preview(root, &command);
                        }
                        state.ai.git_pending.push(command);
                    }
                }
            }
            Ok(command) => reads.push(command),
            Err(error) => push_system(
                &mut state.ai,
                format!("⚠ Comando git rifiutato «git {line}»: {error}"),
            ),
        }
    }
    if reads.is_empty() {
        return Task::none();
    }
    let Some(root) = root else {
        return Task::none();
    };
    if state.ai.git_rounds >= 5 {
        push_system(
            &mut state.ai,
            "⚠ Troppi giri automatici di comandi git: scrivi un messaggio per continuare.",
        );
        return Task::none();
    }
    state.ai.git_rounds += 1;
    state.ai.status = "⟳ Eseguo comandi git di sola lettura…".into();
    Task::perform(
        async move {
            let mut out =
                String::from("Esito dei comandi git di sola lettura che hai chiesto:\n```\n");
            for command in &reads {
                let (Ok(text) | Err(text)) = gitview::run_ai_command(&root, command);
                out.push_str(&format!(
                    "$ {}\n{}\n",
                    command.line(),
                    text.trim_end().replace("```", "’’’")
                ));
            }
            out.push_str("```\n");
            out
        },
        |out| Msg::Ai(Edit::GitReadDone(out)),
    )
}

fn on_event(state: &mut State, event: Stream) -> Task<Msg> {
    let ai = &mut state.ai;
    match event {
        Stream::Text(piece) => {
            if let Some(running) = &mut ai.running {
                running.chars += piece.chars().count();
            }
            match ai.history.last_mut() {
                Some(last) if last.role == Role::Assistant => {
                    last.push_text(&piece);
                }
                _ => ai.history.push(Message::new(Role::Assistant, piece)),
            }
        }
        Stream::Think(piece) => ai.thoughts.push_str(&piece),
        Stream::Usage(input, output) => {
            let (cost_in, cost_out) = MODEL_COST
                .iter()
                .find(|(m, _, _)| *m == ai.model)
                .map_or((0.0, 0.0), |(_, i, o)| (*i, *o));
            if output > 0 {
                let cost = (input as f64 * cost_in + output as f64 * cost_out) / 1e6;
                if let Some(running) = &mut ai.running {
                    running.usage = Some(if cost > 0.0 {
                        format!("↑{input} ↓{output} tok  ~${cost:.4}")
                    } else {
                        format!("↑{input} ↓{output} tok")
                    });
                    running.output_tokens = output;
                }
            }
        }
        Stream::Speed(speed) => {
            if let Some(running) = &mut ai.running {
                running.speed = Some(speed);
            }
        }
        Stream::Note(note) => push_system(ai, note),
        Stream::Done => {
            finish(state);
            let follow = git_followup(state);
            let next = send_next_queued(state);
            return Task::batch([follow, next]);
        }
        Stream::Error(error) => {
            push_system(ai, format!("❌ {error}"));
            ai.running = None;
            ai.status = "Errore".into();
            return send_next_queued(state);
        }
    }
    Task::none()
}

pub fn update(state: &mut State, edit: Edit) -> Task<Msg> {
    let task = update_inner(state, edit);
    sync_response_editors(&mut state.ai);
    task
}

fn update_inner(state: &mut State, edit: Edit) -> Task<Msg> {
    ensure_loaded(state);
    match edit {
        Edit::Provider(ProviderChoice(index)) => {
            state.ai.provider = index.min(PROVIDERS.len() - 1);
            state.ai.model = PROVIDERS[state.ai.provider].default.to_string();
            save_choice(state);
        }
        Edit::Model(model) => {
            state.ai.model = model;
            save_choice(state);
        }
        Edit::RefreshModels => {
            let p = provider(&state.ai);
            let pid = p.id;
            let key = state.settings.secret(&key_setting(pid));
            let base = if p.local {
                local_url(&state.settings, pid)
            } else {
                String::new()
            };
            if !p.local && key.trim().is_empty() {
                state.ai.status = "Chiave API mancante: apri ⚙".into();
                return Task::none();
            }
            let insecure_tls = state.settings.ai_insecure_tls();
            state.ai.status = "⟳ Aggiornamento modelli…".into();
            let (sender, receiver) = futures::channel::oneshot::channel();
            std::thread::spawn(move || {
                let _ = sender.send(fetch_models_with_tls(pid, &key, &base, insecure_tls));
            });
            return Task::perform(receiver, move |result| {
                Msg::Ai(Edit::ModelsLoaded(
                    pid,
                    result.unwrap_or_else(|_| Err("interrotto".into())),
                ))
            });
        }
        Edit::ModelsLoaded(pid, result) => match result {
            Ok(list) => {
                state.ai.status = format!("{} modelli disponibili", list.len());
                state.ai.fetched.insert(pid, list);
            }
            Err(error) => state.ai.status = format!("Modelli: {error}"),
        },
        Edit::Thinking(on) => state.ai.thinking = on,
        Edit::Inline(on) => {
            state.ai.inline = on;
            state.ai.status = if on {
                "⚡ Inline edit attivo — la risposta sovrascriverà l'editor".into()
            } else {
                String::new()
            };
        }
        Edit::OptionsToggle => state.ai.options_open = !state.ai.options_open,
        Edit::SystemToggle => state.ai.system_open = !state.ai.system_open,
        Edit::System(value) => {
            state.ai.system = value.clone();
            state.settings.set_string("ai/system_prompt", &value);
        }
        Edit::AskFile => return ask_about_file(state),
        Edit::AskSelection => return ask_about_selection(state),
        Edit::Action(index) | Edit::More(MoreChoice(index)) => return quick_action(state, index),
        Edit::AddContext => {
            if let Some((language, code)) = code_of(state, 6000, true) {
                let mut current = state.ai.input.text();
                current.push_str(&format!("\n\n```{language}\n{code}\n```"));
                set_input(&mut state.ai, &current);
            }
            return operation::focus(INPUT_ID);
        }
        Edit::Attach => {
            return Task::perform(open_dialog(), |paths| Msg::Ai(Edit::Attached(paths)));
        }
        Edit::Attached(paths) => {
            for path in paths {
                attach(state, &path);
            }
        }
        Edit::ClearImages => state.ai.pending_images.clear(),
        Edit::Input(action) => {
            // La casella ha il fuoco: i tasti non vanno anche all'editor.
            state.ai.input.perform(action);
            state.set_editor_keyboard(false);
        }
        Edit::Send => {
            state.ai.git_rounds = 0;
            return send(state);
        }
        Edit::GitReadDone(output) => {
            set_input(&mut state.ai, &output);
            return send(state);
        }
        Edit::GitRun(index) => {
            if index < state.ai.git_pending.len()
                && let Some(root) = crate::git_panel::root(state)
            {
                let command = state.ai.git_pending.remove(index);
                let line = command.line();
                audit(state, format!("run {line}"));
                crate::git_panel::log_line(state, None, line.clone());
                return Task::perform(
                    async move { gitview::run_ai_command(&root, &command) },
                    move |result| Msg::Ai(Edit::GitRunDone(line.clone(), result)),
                );
            }
        }
        Edit::GitRunDone(line, result) => {
            let (Ok(shown) | Err(shown)) = &result;
            let verdict = if result.is_ok() {
                "riuscito"
            } else {
                "fallito"
            };
            audit(state, format!("{line}: {verdict}"));
            set_input(
                &mut state.ai,
                &format!(
                    "Ho eseguito `{line}` ({verdict}). Output:\n```\n{}\n```\n",
                    shown.trim()
                ),
            );
            return crate::git_panel::update(state, crate::git_panel::Edit::Done(line, result));
        }
        Edit::GitAlways(index) => {
            if index < state.ai.git_pending.len() && !state.ai.git_pending[index].danger {
                if let Some(sub) = state.ai.git_pending[index].args.first().cloned() {
                    if !state.ai.git_allowed.contains(&sub) {
                        state.ai.git_allowed.push(sub.clone());
                    }
                    let allowed = state.ai.git_allowed.clone();
                    state.settings.set_string_list("ai/git_allowed", &allowed);
                    state.ai.status = format!("✓ «git {sub}» approvato per la sessione");
                    audit(state, format!("approve-always git {sub}"));
                }
                return update(state, Edit::GitRun(index));
            }
        }
        Edit::GitDismiss(index) => {
            if index < state.ai.git_pending.len() {
                state.ai.git_pending.remove(index);
            }
        }
        Edit::ClearQueue => {
            state.ai.queue.clear();
            state.ai.status.clear();
        }
        Edit::Stop => {
            if let Some(running) = state.ai.running.take() {
                running.cancel.store(true, Ordering::Relaxed);
                push_system(&mut state.ai, "⏹ Generazione interrotta");
                state.ai.status.clear();
            }
            return send_next_queued(state);
        }
        Edit::Event(generation, event) => {
            if generation == state.ai.generation && state.ai.running.is_some() {
                return on_event(state, event);
            }
        }
        Edit::Tick => {
            let ai = &mut state.ai;
            if let Some(running) = &ai.running {
                let seconds = running.started.elapsed().as_secs();
                let verb = if running.chars > 0 {
                    "sta generando"
                } else {
                    "sta elaborando"
                };
                ai.status = format!("⟳ {} {verb}… ({seconds}s)", ai.model);
            }
        }
        Edit::ToFile => {
            let answer = last_response(&state.ai).map(str::to_string);
            if let Some(tab) = state.active()
                && state.sheet_tabs.contains_key(&tab)
            {
                let Some(answer) = answer else {
                    return Task::none();
                };
                let table = answer_table(&answer);
                let result = state
                    .sheet_tabs
                    .get_mut(&tab)
                    .map(|sheet| sheet.apply_ai_csv(&table));
                match result {
                    Some(Ok(cells)) => {
                        let message =
                            format!("AI: foglio aggiornato ({} celle, Ctrl+Z annulla)", cells);
                        state.model.apply(Command::SetModified {
                            tab,
                            modified: true,
                        });
                        if let Some(sheet) = state.sheet_tabs.get_mut(&tab) {
                            sheet.status.clone_from(&message);
                        }
                        state.status.clone_from(&message);
                        audit(state, format!("sheet apply {cells} cells"));
                    }
                    Some(Err(error)) => {
                        let message = format!("AI: {}", crate::i18n::tr(error.as_str()));
                        if let Some(sheet) = state.sheet_tabs.get_mut(&tab) {
                            sheet.status.clone_from(&message);
                        }
                        state.status = message;
                    }
                    None => {}
                }
                return Task::none();
            }
            if let Some(answer) = answer
                && let Some(editor) = state.active_editor_mut()
            {
                let answer = answer_like(&answer, editor.text());
                replace_in_editor(editor, None, &answer);
                state.status = "AI: risposta scritta nel file (Ctrl+Z annulla)".into();
            }
        }
        Edit::Diff => {
            let Some(answer) = last_response(&state.ai).map(|answer| {
                let document = state
                    .active_editor()
                    .map(|e| e.text().to_string())
                    .unwrap_or_default();
                answer_like(answer, &document)
            }) else {
                return Task::none();
            };
            if state.active_editor().is_some_and(|e| e.text() == answer) {
                state.status = "Nessuna modifica rilevata.".into();
                return Task::none();
            }
            let name = crate::active_name(state);
            return compare_view::open(
                state,
                Some(compare_view::Source {
                    name: format!("{name} (AI)"),
                    text: answer,
                    origin: compare_view::Origin::Text,
                }),
            );
        }
        Edit::NewTab => {
            if let Some(answer) = last_response(&state.ai).map(str::to_string) {
                state.model.apply(Command::NewUntitled);
                state.insert_empty_tab();
                if let Some(editor) = state.active_editor_mut() {
                    editor.insert(&answer);
                }
            }
        }
        Edit::Copy => {
            if state.ai.running.is_none()
                && let Some(answer) = last_response(&state.ai).map(str::to_string)
            {
                state.ai.status = "✓ Risposta copiata negli appunti".into();
                return iced::clipboard::write(answer);
            }
        }
        Edit::Regenerate => {
            if state.ai.running.is_some() {
                return Task::none();
            }
            let ai = &mut state.ai;
            ai.history.retain(|m| m.role != Role::System);
            if ai.history.last().is_some_and(|m| m.role == Role::Assistant) {
                ai.history.pop();
            }
            if let Some(last) = ai.history.pop_if(|m| m.role == Role::User) {
                ai.pending_images = last.images;
                set_input(ai, &last.content);
                return send(state);
            }
        }
        Edit::Clear => {
            if let Some(running) = state.ai.running.take() {
                running.cancel.store(true, Ordering::Relaxed);
            }
            let ai = &mut state.ai;
            ai.history.clear();
            ai.file_ctx = None;
            ai.git_agent = false;
            ai.git_pending.clear();
            ai.git_allowed.clear();
            state.settings.set_string_list("ai/git_allowed", &[]);
            ai.edit_pending = None;
            ai.queue.clear();
            ai.thoughts.clear();
            ai.pending_images.clear();
            ai.input = text_editor::Content::new();
            ai.status.clear();
        }
        Edit::AcpDone(result) => {
            match result {
                Ok(reply) => {
                    state.ai.history.push(Message::new(Role::Assistant, reply));
                    state.ai.status = "✓ Agente ACP".into();
                }
                Err(error) => {
                    push_system(&mut state.ai, format!("❌ ACP: {error}"));
                    state.ai.status = "Errore ACP".into();
                }
            }
            return send_next_queued(state);
        }
        Edit::ApplyPending => {
            let Some(pending) = state.ai.edit_pending.take() else {
                return Task::none();
            };
            let mut replaced = 0usize;
            state.edit_with(|text, _| {
                replaced = text.matches(&pending.old).count();
                if replaced == 0 {
                    return None;
                }
                Some(textops::Edit {
                    start: 0,
                    end: text.len(),
                    text: text.replace(&pending.old, &pending.new),
                    selection: (0, 0),
                })
            });
            if replaced > 0 {
                state.ai.status = format!("✓ Sostituite {replaced} occorrenze");
                state.status = format!("AI: sostituite {replaced} occorrenze (Ctrl+Z annulla)");
                audit(
                    state,
                    format!(
                        "tool replace {} -> {} ({replaced})",
                        pending.old, pending.new
                    ),
                );
            } else {
                state.ai.status = "Nessuna occorrenza trovata".into();
            }
        }
        Edit::DismissPending => {
            state.ai.edit_pending = None;
            state.ai.status.clear();
        }
        Edit::ThoughtsToggle => state.ai.thoughts_open = !state.ai.thoughts_open,
        Edit::Link(url) => state.status = open_url(&url),
        Edit::Formatted(on) => state.ai.formatted = on,
        Edit::ResponseAction(index, action) => {
            let is_edit = action.is_edit();
            let is_pointer = matches!(
                &action,
                text_editor::Action::Click(_) | text_editor::Action::Drag(_)
            );
            if !is_edit {
                if is_pointer {
                    state.set_editor_keyboard(false);
                }
                if let Some(content) = state.ai.response_editors.get_mut(&index) {
                    content.perform(action);
                }
            }
        }
        Edit::SelectResponse(index) => {
            if let Some(content) = state.ai.response_editors.get_mut(&index) {
                content.perform(text_editor::Action::SelectAll);
            }
            state.set_editor_keyboard(false);
        }
        Edit::ResponseMenu(index) => {
            let Some(message) = state.ai.history.get(index) else {
                return Task::none();
            };
            let selected = state
                .ai
                .response_editors
                .get(&index)
                .and_then(|content| content.selection())
                .filter(|text| !text.trim().is_empty());
            let mut items = Vec::new();
            if let Some(selected) = selected {
                items.push(PopupItem::Item(
                    "Copia selezione".into(),
                    Msg::CopyText(selected),
                ));
            }
            items.push(PopupItem::Item(
                "Copia risposta".into(),
                Msg::CopyText(message.content.clone()),
            ));
            if !state.ai.formatted {
                items.push(PopupItem::Item(
                    "Seleziona tutto".into(),
                    Msg::Ai(Edit::SelectResponse(index)),
                ));
            }
            return crate::update(state, Msg::PopupOpen(items));
        }
        Edit::SettingsOpen => {
            state.ai_settings = Some(SettingsUi {
                keys: PROVIDERS
                    .iter()
                    .map(|p| state.settings.secret(&key_setting(p.id)))
                    .collect(),
                show: vec![false; PROVIDERS.len()],
                max_tokens: state
                    .settings
                    .get_string("ai/max_tokens")
                    .parse::<u32>()
                    .unwrap_or(DEFAULT_MAX_TOKENS)
                    .to_string(),
                acp_command: state.settings.get_string("ai/acp_command"),
                insecure_tls: state.settings.ai_insecure_tls(),
            });
            state.set_editor_keyboard(false);
        }
        Edit::SettingsKey(index, value) => {
            if let Some(ui) = &mut state.ai_settings
                && let Some(key) = ui.keys.get_mut(index)
            {
                *key = value;
            }
        }
        Edit::SettingsAcp(value) => {
            if let Some(ui) = &mut state.ai_settings {
                ui.acp_command = value;
            }
        }
        Edit::SettingsTls(value) => {
            if let Some(ui) = &mut state.ai_settings {
                ui.insecure_tls = value;
            }
        }
        Edit::SettingsShow(index) => {
            if let Some(ui) = &mut state.ai_settings
                && let Some(show) = ui.show.get_mut(index)
            {
                *show = !*show;
            }
        }
        Edit::SettingsMax(value) => {
            if let Some(ui) = &mut state.ai_settings {
                ui.max_tokens = value.chars().filter(char::is_ascii_digit).collect();
            }
        }
        Edit::SettingsOk => {
            if let Some(ui) = state.ai_settings.take() {
                for (p, key) in PROVIDERS.iter().zip(&ui.keys) {
                    state.settings.set_secret(&key_setting(p.id), key);
                }
                let max = ui
                    .max_tokens
                    .parse::<u32>()
                    .unwrap_or(DEFAULT_MAX_TOKENS)
                    .clamp(256, 1_000_000);
                state.settings.set_string("ai/max_tokens", &max.to_string());
                state
                    .settings
                    .set_string("ai/acp_command", ui.acp_command.trim());
                state.settings.set_ai_insecure_tls(ui.insecure_tls);
                state.status = "Impostazioni AI salvate".into();
            }
            state.set_editor_keyboard(true);
        }
        Edit::SettingsCancel => {
            state.ai_settings = None;
            state.set_editor_keyboard(true);
        }
    }
    Task::none()
}

fn attach(state: &mut State, path: &Path) {
    let name = path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    );
    let extension = path
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    let media_type = match extension.as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "gif" => Some("image/gif"),
        "webp" => Some("image/webp"),
        _ => None,
    };
    if let Some(media_type) = media_type {
        if fs::metadata(path).map_or(true, |m| m.len() > IMAGE_MAX_BYTES) {
            push_system(
                &mut state.ai,
                format!("⚠ {name}: immagine oltre 5 MB o illeggibile"),
            );
            return;
        }
        if let Ok(bytes) = fs::read(path) {
            state.ai.pending_images.push(Image {
                name,
                media_type: media_type.to_string(),
                data: base64::engine::general_purpose::STANDARD.encode(bytes),
            });
        }
        return;
    }
    // Legge al massimo ~4 byte per carattere (UTF-8): prima un file
    // enorme veniva letto per intero sul thread UI prima di troncarlo.
    let max_bytes = (ATTACH_MAX_CHARS as u64).saturating_mul(4);
    let read = fs::File::open(path).and_then(|file| {
        use std::io::Read as _;
        let mut bytes = Vec::new();
        file.take(max_bytes).read_to_end(&mut bytes).map(|_| bytes)
    });
    match read {
        Ok(bytes) => {
            let content: String = String::from_utf8_lossy(&bytes)
                .chars()
                .take(ATTACH_MAX_CHARS)
                .collect();
            let mut current = state.ai.input.text();
            current.push_str(&format!(
                "\n\nFile: {name}\n```{extension}\n{content}\n```\n"
            ));
            set_input(&mut state.ai, current.trim_start());
        }
        Err(error) => push_system(&mut state.ai, format!("⚠ {name}: {error}")),
    }
}

/// Orologio dello stato «sta generando… (Ns)» mentre la richiesta gira.
pub fn subscription(state: &State) -> iced::Subscription<Msg> {
    if state.ai.running.is_some() {
        iced::time::every(Duration::from_secs(1)).map(|_| Msg::Ai(Edit::Tick))
    } else {
        iced::Subscription::none()
    }
}

fn token_estimate(ai: &Ai) -> String {
    let chars = ai.input.text().trim().chars().count();
    if chars == 0 {
        return String::new();
    }
    let tokens = (chars as f64 * 0.4).max(1.0) as u64;
    match MODEL_COST.iter().find(|(m, _, _)| *m == ai.model) {
        Some((_, input, _)) => format!("~{tokens} tok  ~${:.4}", tokens as f64 * input / 1e6),
        None => format!("~{tokens} tok"),
    }
}

fn ghost_button_style(
    c: Chrome,
) -> impl Fn(&iced::Theme, iced::widget::button::Status) -> iced::widget::button::Style {
    move |_, status| {
        let dark = color_lum(c.panel) < 0.5;
        let hover = if dark {
            Color::from_rgba8(0xff, 0xff, 0xff, 0.08)
        } else {
            Color::from_rgba8(0x00, 0x00, 0x00, 0.05)
        };
        let pressed = if dark {
            Color::from_rgba8(0xff, 0xff, 0xff, 0.14)
        } else {
            Color::from_rgba8(0x00, 0x00, 0x00, 0.10)
        };
        let background = match status {
            iced::widget::button::Status::Hovered => Some(Background::Color(hover)),
            iced::widget::button::Status::Pressed => Some(Background::Color(pressed)),
            _ => None,
        };
        iced::widget::button::Style {
            background,
            text_color: match status {
                iced::widget::button::Status::Disabled => c.text_dim,
                _ => c.text,
            },
            border: Border {
                radius: 6.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    }
}

fn suggestion_style(
    c: Chrome,
) -> impl Fn(&iced::Theme, iced::widget::button::Status) -> iced::widget::button::Style {
    move |_, status| {
        let dark = color_lum(c.panel) < 0.5;
        let base = if dark {
            color_mix(c.panel_alt, c.panel, 0.25)
        } else {
            Color::WHITE
        };
        let hover = if dark {
            color_mix(base, Color::WHITE, 0.08)
        } else {
            color_mix(base, Color::from_rgb8(0x30, 0x8c, 0xc6), 0.10)
        };
        let background = match status {
            iced::widget::button::Status::Hovered => hover,
            iced::widget::button::Status::Pressed => color_mix(hover, c.text, 0.08),
            _ => base,
        };
        iced::widget::button::Style {
            background: Some(Background::Color(background)),
            text_color: c.text,
            border: Border {
                color: match status {
                    iced::widget::button::Status::Hovered => Color::from_rgb8(0x30, 0x8c, 0xc6),
                    _ => c.border,
                },
                width: 1.0,
                radius: 8.0.into(),
            },
            ..Default::default()
        }
    }
}

fn primary_button_style(
    danger: bool,
) -> impl Fn(&iced::Theme, iced::widget::button::Status) -> iced::widget::button::Style {
    move |_, status| {
        let base = if danger {
            Color::from_rgb8(0xc0, 0x45, 0x45)
        } else {
            Color::from_rgb8(0x30, 0x8c, 0xc6)
        };
        let background = match status {
            iced::widget::button::Status::Hovered => color_mix(base, Color::WHITE, 0.15),
            iced::widget::button::Status::Pressed => color_mix(base, Color::BLACK, 0.15),
            iced::widget::button::Status::Disabled => {
                color_mix(base, Color::from_rgb(0.55, 0.55, 0.55), 0.55)
            }
            iced::widget::button::Status::Active => base,
        };
        iced::widget::button::Style {
            background: Some(Background::Color(background)),
            text_color: Color::WHITE,
            border: Border {
                radius: 8.0.into(),
                ..Default::default()
            },
            ..Default::default()
        }
    }
}

fn pick_style(
    c: Chrome,
) -> impl Fn(&iced::Theme, iced::widget::pick_list::Status) -> iced::widget::pick_list::Style {
    move |_, status| {
        let dark = color_lum(c.panel) < 0.5;
        let base = if dark {
            color_mix(c.panel, Color::BLACK, 0.25)
        } else {
            Color::WHITE
        };
        let hover = if dark {
            color_mix(base, Color::WHITE, 0.08)
        } else {
            color_mix(base, c.text, 0.04)
        };
        let background = match status {
            iced::widget::pick_list::Status::Hovered
            | iced::widget::pick_list::Status::Opened { .. } => hover,
            iced::widget::pick_list::Status::Active => base,
        };
        iced::widget::pick_list::Style {
            text_color: c.text,
            placeholder_color: c.text_dim,
            handle_color: c.text_dim,
            background: Background::Color(background),
            border: Border {
                color: c.border,
                width: 1.0,
                radius: 6.0.into(),
            },
        }
    }
}

fn composer_editor_style(
    c: Chrome,
) -> impl Fn(&iced::Theme, text_editor::Status) -> text_editor::Style {
    move |_, _| text_editor::Style {
        background: Background::Color(Color::TRANSPARENT),
        border: Border {
            radius: 6.0.into(),
            ..Default::default()
        },
        placeholder: c.text_dim,
        value: c.text,
        selection: Color::from_rgba8(0x30, 0x8c, 0xc6, 0.35),
    }
}

fn response_editor_style(
    c: Chrome,
) -> impl Fn(&iced::Theme, text_editor::Status) -> text_editor::Style {
    move |_, _| text_editor::Style {
        background: Background::Color(Color::TRANSPARENT),
        border: Border::default(),
        placeholder: c.text_dim,
        value: c.text,
        selection: Color::from_rgba8(0x30, 0x8c, 0xc6, 0.35),
    }
}

fn with_tip<'a>(c: Chrome, elem: Element<'a, Msg>, tip: &str) -> Element<'a, Msg> {
    if tip.is_empty() {
        return elem;
    }
    iced::widget::tooltip(
        elem,
        crate::menu_view::tooltip_box(tip, c.panel_alt, c.border, c.text),
        iced::widget::tooltip::Position::Bottom,
    )
    .delay(Duration::from_millis(400))
    .gap(4)
    .into()
}

fn ghost_button<'a>(c: Chrome, label: impl Into<String>, message: Option<Msg>) -> Element<'a, Msg> {
    let label: String = label.into();
    let mut button = iced::widget::button(text(label).size(11).color(c.text))
        .padding(Padding::from([4.0, 8.0]))
        .style(ghost_button_style(c));
    if let Some(message) = message {
        button = button.on_press(message);
    }
    button.into()
}

fn icon_button<'a>(
    c: Chrome,
    glyph: &'static str,
    tip: &'static str,
    message: Option<Msg>,
) -> Element<'a, Msg> {
    let mut button = iced::widget::button(text(glyph).size(14).color(c.text))
        .padding(Padding::from([4.0, 7.0]))
        .style(ghost_button_style(c));
    if let Some(message) = message {
        button = button.on_press(message);
    }
    with_tip(c, button.into(), tip)
}

fn suggestion_button<'a>(c: Chrome, label: impl Into<String>, message: Msg) -> Element<'a, Msg> {
    let label: String = label.into();
    iced::widget::button(
        container(text(label).size(12).color(c.text))
            .width(Length::Fill)
            .align_x(iced::Alignment::Center),
    )
    .on_press(message)
    .padding(Padding::from([8.0, 6.0]))
    .width(Length::Fill)
    .style(suggestion_style(c))
    .into()
}

fn thoughts_block<'a>(ai: &Ai, c: Chrome) -> Element<'a, Msg> {
    let mut block = column![ghost_button(
        c,
        if ai.thoughts_open {
            "▼ Pensieri"
        } else {
            "▶ Pensieri"
        },
        Some(Msg::Ai(Edit::ThoughtsToggle)),
    )]
    .spacing(4);
    if ai.thoughts_open {
        block = block.push(
            container(
                scrollable(
                    text(ai.thoughts.clone())
                        .size(11)
                        .color(c.text_dim)
                        .font(Font {
                            style: iced::font::Style::Italic,
                            ..Font::DEFAULT
                        }),
                )
                .anchor_bottom(),
            )
            .height(Length::Fixed(130.0))
            .width(Length::Fill)
            .padding(8)
            .style(move |_| container::Style {
                background: Some(Background::Color(c.panel_alt)),
                border: Border {
                    color: c.border,
                    width: 1.0,
                    radius: 6.0.into(),
                },
                ..Default::default()
            }),
        );
    }
    block.into()
}

pub fn view(state: &State) -> Element<'_, Msg> {
    let ai = &state.ai;
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let theme = if dark { Theme::Dark } else { Theme::Light };
    let running = ai.running.is_some();

    let providers: Vec<ProviderChoice> = (0..PROVIDERS.len()).map(ProviderChoice).collect();
    let mut model_list = models(ai);
    if !model_list.contains(&ai.model) {
        model_list.insert(0, ai.model.clone());
    }
    let header = row![
        iced::widget::pick_list(providers, Some(ProviderChoice(ai.provider)), |p| Msg::Ai(
            Edit::Provider(p)
        ),)
        .text_size(11)
        .padding(Padding::from([4.0, 8.0]))
        .width(Length::FillPortion(2))
        .style(pick_style(c)),
        iced::widget::pick_list(model_list, Some(ai.model.clone()), |m| Msg::Ai(
            Edit::Model(m)
        ))
        .text_size(11)
        .padding(Padding::from([4.0, 8.0]))
        .width(Length::FillPortion(3))
        .style(pick_style(c)),
        icon_button(
            c,
            "↻",
            "Ricarica modelli",
            Some(Msg::Ai(Edit::RefreshModels))
        ),
        icon_button(c, "⚙", "Impostazioni AI", Some(Msg::Ai(Edit::SettingsOpen))),
        icon_button(c, "🗑", "Pulisci chat", Some(Msg::Ai(Edit::Clear))),
    ]
    .spacing(4)
    .align_y(iced::Alignment::Center)
    .width(Length::Fill);
    let mut body = column![header].spacing(8).width(Length::Fill);

    // Conversazione.
    let mut chat = column![].spacing(12).padding(Padding::from([6.0, 8.0]));
    if ai.history.is_empty() && ai.thoughts.is_empty() {
        let welcome = column![
            text("Come posso aiutarti?")
                .size(18)
                .color(c.text)
                .width(Length::Fill)
                .align_x(iced::Alignment::Center),
            text(
                "Chiedi di spiegare, correggere o riscrivere il codice; allega un file o usa i comandi slash."
            )
            .size(11)
            .color(c.text_dim)
            .width(Length::Fill)
            .align_x(iced::Alignment::Center),
        ]
        .spacing(4)
        .width(Length::Fill)
        .align_x(iced::Alignment::Center);
        let suggestions = column![
            row![
                suggestion_button(c, "📄 Chiedi sul file", Msg::Ai(Edit::AskFile)),
                suggestion_button(c, "✏ Chiedi sulla selezione", Msg::Ai(Edit::AskSelection)),
            ]
            .spacing(6),
            row![
                suggestion_button(c, ACTIONS[0].0, Msg::Ai(Edit::Action(0))),
                suggestion_button(c, ACTIONS[1].0, Msg::Ai(Edit::Action(1))),
            ]
            .spacing(6),
            row![
                suggestion_button(c, ACTIONS[2].0, Msg::Ai(Edit::Action(2))),
                suggestion_button(c, ACTIONS[3].0, Msg::Ai(Edit::Action(3))),
            ]
            .spacing(6),
        ]
        .spacing(6)
        .width(Length::Fill);
        chat = chat.push(
            container(
                column![welcome, suggestions]
                    .spacing(16)
                    .width(Length::Fill)
                    .align_x(iced::Alignment::Center),
            )
            .width(Length::Fill)
            .padding(Padding::from([20.0, 4.0])),
        );
    }
    let last_assistant = ai
        .history
        .iter()
        .rposition(|message| message.role == Role::Assistant);
    let mut thoughts_rendered = false;
    for (index, message) in ai.history.iter().enumerate() {
        let bubble: Element<'_, Msg> = match message.role {
            Role::User => {
                let mut shown = message.content.clone();
                if shown.chars().count() > 1500 {
                    shown = shown.chars().take(1500).collect::<String>() + " …";
                }
                if !message.images.is_empty() {
                    let names: Vec<&str> = message.images.iter().map(|i| i.name.as_str()).collect();
                    shown.push_str(&format!("\n\nAllegate: {}", names.join(", ")));
                }
                let bubble = container(text(shown).size(12).color(c.text))
                    .max_width(320.0)
                    .padding(Padding::from([8.0, 10.0]))
                    .style(move |_| container::Style {
                        background: Some(Background::Color(if dark {
                            Color::from_rgba8(0x30, 0x8c, 0xc6, 0.32)
                        } else {
                            Color::from_rgba8(0x30, 0x8c, 0xc6, 0.15)
                        })),
                        border: Border {
                            radius: 10.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    });
                row![Space::new().width(Length::Fill), bubble]
                    .width(Length::Fill)
                    .into()
            }
            Role::Assistant => {
                let is_last = Some(index) == last_assistant;
                let mut block = column![].spacing(4).width(Length::Fill);
                let markdown_view = || -> Element<'_, Msg> {
                    container(
                        markdown::view(message.items.items(), {
                            let mut settings =
                                markdown::Settings::with_text_size(12, theme.clone());
                            settings.code_size = 12.0.into();
                            settings.h1_size = 17.0.into();
                            settings.h2_size = 15.0.into();
                            settings.h3_size = 13.0.into();
                            settings
                        })
                        .map(|url| Msg::Ai(Edit::Link(url))),
                    )
                    .padding(Padding::from([2.0, 4.0]))
                    .width(Length::Fill)
                    .into()
                };
                let content: Element<'_, Msg> = if !ai.formatted
                    && let Some(editor) = ai.response_editors.get(&index)
                {
                    let editor = text_editor(editor)
                        .height(Length::Shrink)
                        .size(12)
                        .padding(Padding::from([2.0, 4.0]))
                        .style(response_editor_style(c))
                        .on_action(move |action| Msg::Ai(Edit::ResponseAction(index, action)));
                    mouse_area(editor)
                        .on_right_press(Msg::Ai(Edit::ResponseMenu(index)))
                        .into()
                } else {
                    mouse_area(markdown_view())
                        .on_right_press(Msg::Ai(Edit::ResponseMenu(index)))
                        .into()
                };
                block = block.push(content);
                if is_last && !ai.thoughts.is_empty() {
                    block = block.push(thoughts_block(ai, c));
                    thoughts_rendered = true;
                }
                if is_last && !running {
                    block = block.push(
                        row![
                            ghost_button(c, "📋 Copia", Some(Msg::Ai(Edit::Copy))),
                            ghost_button(c, "↻ Rigenera", Some(Msg::Ai(Edit::Regenerate))),
                            ghost_button(c, "⬇ Al file", Some(Msg::Ai(Edit::ToFile))),
                            ghost_button(c, "↔ Diff", Some(Msg::Ai(Edit::Diff))),
                            ghost_button(c, "📄 Nuovo tab", Some(Msg::Ai(Edit::NewTab))),
                        ]
                        .spacing(2)
                        .wrap()
                        .vertical_spacing(2.0),
                    );
                }
                block.into()
            }
            Role::System => container(
                text(message.content.clone())
                    .size(11)
                    .color(Color::from_rgb8(0xe0, 0xa8, 0x00)),
            )
            .padding(Padding::from([6.0, 8.0]))
            .width(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(Color::from_rgba8(0xe0, 0xa8, 0x00, 0.10))),
                border: Border {
                    color: Color::from_rgba8(0xe0, 0xa8, 0x00, 0.35),
                    width: 1.0,
                    radius: 6.0.into(),
                },
                ..Default::default()
            })
            .into(),
        };
        chat = chat.push(bubble);
    }
    if !thoughts_rendered && !ai.thoughts.is_empty() {
        chat = chat.push(thoughts_block(ai, c));
    }
    body = body.push(
        container(scrollable(chat).anchor_bottom().height(Length::Fill))
            .height(Length::Fill)
            .width(Length::Fill),
    );

    if !ai.status.is_empty() {
        body = body.push(
            container(text(ai.status.clone()).size(11).color(c.text_dim))
                .padding(Padding::from([0.0, 4.0])),
        );
    }

    // Opzioni avanzate richiudibili.
    if ai.options_open {
        let mut options = column![].spacing(8);
        let mut toggles = row![].spacing(12).align_y(iced::Alignment::Center);
        if thinking_supported(ai) {
            toggles = toggles.push(
                iced::widget::checkbox(ai.thinking)
                    .label(crate::i18n::tr("Extended Thinking"))
                    .on_toggle(|on| Msg::Ai(Edit::Thinking(on)))
                    .size(13)
                    .text_size(11),
            );
        }
        toggles = toggles.push(
            iced::widget::checkbox(ai.inline)
                .label(crate::i18n::tr("Modifica inline"))
                .on_toggle(|on| Msg::Ai(Edit::Inline(on)))
                .size(13)
                .text_size(11),
        );
        toggles = toggles.push(
            iced::widget::checkbox(ai.formatted)
                .label(crate::i18n::tr("Risposte Markdown formattate"))
                .on_toggle(|on| Msg::Ai(Edit::Formatted(on)))
                .size(13)
                .text_size(11),
        );
        options = options.push(toggles);
        options = options.push(ghost_button(
            c,
            if ai.system_open {
                "▼ Prompt di sistema"
            } else {
                "▶ Prompt di sistema"
            },
            Some(Msg::Ai(Edit::SystemToggle)),
        ));
        if ai.system_open {
            options = options.push(
                text_input(
                    "Prompt di sistema (opzionale) — es. 'Rispondi sempre in italiano'",
                    &ai.system,
                )
                .on_input(|v| Msg::Ai(Edit::System(v)))
                .size(11)
                .style(qt_line_edit_style(c)),
            );
        }
        if ai.inline {
            options = options.push(
                text(
                    "La risposta sostituirà la selezione nell'editor (o tutto il documento se non c'è selezione).",
                )
                .size(10)
                .color(c.text_dim),
            );
        }
        body = body.push(
            container(options)
                .padding(8)
                .width(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(c.panel_alt)),
                    border: Border {
                        color: c.border,
                        width: 1.0,
                        radius: 8.0.into(),
                    },
                    ..Default::default()
                }),
        );
    }

    // Composer fisso in basso.
    let input = text_editor(&ai.input)
        .id(INPUT_ID)
        .placeholder("Scrivi un messaggio…")
        .on_action(|action| Msg::Ai(Edit::Input(action)))
        .key_binding(|press| {
            let enter = matches!(press.key, keyboard::Key::Named(Named::Enter));
            if enter && press.modifiers.command() {
                return Some(text_editor::Binding::Custom(Msg::Ai(Edit::Send)));
            }
            text_editor::Binding::from_key_press(press)
        })
        .size(13)
        .padding(Padding::from([4.0, 6.0]))
        .height(Length::Fixed(72.0))
        .style(composer_editor_style(c));
    let mut composer_parts = column![].spacing(4).width(Length::Fill);
    if !ai.pending_images.is_empty() {
        composer_parts = composer_parts.push(
            row![
                text(format!("{} immagini in coda", ai.pending_images.len()))
                    .size(10)
                    .color(c.text_dim),
                Space::new().width(Length::Fill),
                ghost_button(c, "Rimuovi", Some(Msg::Ai(Edit::ClearImages))),
            ]
            .spacing(4)
            .align_y(iced::Alignment::Center),
        );
    }
    if let Some(pending) = &ai.edit_pending {
        composer_parts = composer_parts.push(
            row![
                text(format!("Modifica: «{}» → «{}»", pending.old, pending.new))
                    .size(11)
                    .color(c.text)
                    .width(Length::Fill),
                ghost_button(c, "▶ Applica", Some(Msg::Ai(Edit::ApplyPending))),
                ghost_button(c, "✕", Some(Msg::Ai(Edit::DismissPending))),
            ]
            .spacing(4)
            .align_y(iced::Alignment::Center),
        );
        if !pending.preview.trim().is_empty() {
            composer_parts = composer_parts.push(
                container(
                    text(pending.preview.clone())
                        .size(10)
                        .font(iced::Font::MONOSPACE)
                        .color(c.text_dim),
                )
                .padding(Padding::from([2.0, 6.0]))
                .width(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(c.bar)),
                    ..Default::default()
                }),
            );
        }
    }
    for (index, command) in ai.git_pending.iter().enumerate() {
        let label = format!(
            "{}{}",
            if command.danger { "⚠ " } else { "" },
            command.line()
        );
        let mut action = row![
            ghost_button(c, "▶ Esegui", Some(Msg::Ai(Edit::GitRun(index)))),
            ghost_button(c, "✕", Some(Msg::Ai(Edit::GitDismiss(index)))),
        ]
        .spacing(4)
        .align_y(iced::Alignment::Center);
        if !command.danger {
            action = row![
                ghost_button(c, "Sempre", Some(Msg::Ai(Edit::GitAlways(index)))),
                action,
            ]
            .spacing(4)
            .align_y(iced::Alignment::Center);
        }
        composer_parts = composer_parts.push(
            row![
                text(label)
                    .size(11)
                    .font(iced::Font::MONOSPACE)
                    .color(if command.danger { c.danger } else { c.text })
                    .width(Length::Fill),
                action,
            ]
            .spacing(4)
            .align_y(iced::Alignment::Center),
        );
        if !command.preview.trim().is_empty() {
            composer_parts = composer_parts.push(
                container(
                    text(command.preview.clone())
                        .size(10)
                        .font(iced::Font::MONOSPACE)
                        .color(c.text_dim),
                )
                .padding(Padding::from([2.0, 6.0]))
                .width(Length::Fill)
                .style(move |_| container::Style {
                    background: Some(Background::Color(c.bar)),
                    ..Default::default()
                }),
            );
        }
    }
    if !ai.queue.is_empty() {
        composer_parts = composer_parts.push(
            row![
                text(format!("{} messaggi in coda", ai.queue.len()))
                    .size(10)
                    .color(c.text_dim),
                Space::new().width(Length::Fill),
                ghost_button(c, "Svuota coda", Some(Msg::Ai(Edit::ClearQueue))),
            ]
            .spacing(4)
            .align_y(iced::Alignment::Center),
        );
    }
    composer_parts = composer_parts.push(input);
    let quick_actions = iced::widget::pick_list(
        (0..ACTIONS.len()).map(MoreChoice).collect::<Vec<_>>(),
        None::<MoreChoice>,
        |m| Msg::Ai(Edit::More(m)),
    )
    .placeholder("⚡ Azioni")
    .text_size(11)
    .padding(Padding::from([4.0, 8.0]))
    .width(Length::Fixed(112.0))
    .style(pick_style(c));
    let mut tools = row![
        icon_button(
            c,
            "＋",
            "Aggiungi contesto",
            Some(Msg::Ai(Edit::AddContext))
        ),
        icon_button(c, "📎", "Allega file…", Some(Msg::Ai(Edit::Attach))),
        quick_actions,
    ]
    .spacing(4)
    .align_y(iced::Alignment::Center)
    .width(Length::Fill);
    let estimate = token_estimate(ai);
    tools = tools
        .push(Space::new().width(Length::Fill))
        .push(text(estimate).size(10).color(c.text_dim))
        .push(ghost_button(
            c,
            if ai.options_open {
                "Opzioni ▴"
            } else {
                "Opzioni ▾"
            },
            Some(Msg::Ai(Edit::OptionsToggle)),
        ));
    let send = if running {
        with_tip(
            c,
            iced::widget::button(text("⏹ Ferma").size(12).color(Color::WHITE))
                .padding(Padding::from([6.0, 12.0]))
                .style(primary_button_style(true))
                .on_press(Msg::Ai(Edit::Stop))
                .into(),
            "Ferma generazione",
        )
    } else {
        let mut button = iced::widget::button(text("Invia").size(12).color(Color::WHITE))
            .padding(Padding::from([6.0, 14.0]))
            .style(primary_button_style(false));
        if !ai.input.text().trim().is_empty() {
            button = button.on_press(Msg::Ai(Edit::Send));
        }
        with_tip(c, button.into(), "Invia (Ctrl+Invio)")
    };
    tools = tools.push(send);
    composer_parts = composer_parts.push(tools);
    let composer_bg = if dark {
        color_mix(c.panel, Color::BLACK, 0.22)
    } else {
        Color::WHITE
    };
    body = body.push(
        container(composer_parts)
            .padding(Padding::from([6.0, 8.0]))
            .width(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(composer_bg)),
                border: Border {
                    color: color_mix(c.border, c.text_dim, 0.25),
                    width: 1.0,
                    radius: 10.0.into(),
                },
                ..Default::default()
            }),
    );
    container(body).padding(8).height(Length::Fill).into()
}

pub fn settings_overlay(state: &State) -> Element<'_, Msg> {
    let Some(ui) = &state.ai_settings else {
        return Space::new().into();
    };
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let mut form = column![
        text("AI Assistant — Configurazione").size(18).color(c.text),
        text("Anthropic API vs Claude Pro: l'abbonamento Claude.ai Pro dà accesso alla chat web; per l'API serve una chiave separata da console.anthropic.com. Le chiavi restano nel file segreti (permessi 0600).")
            .size(11)
            .color(c.text_dim),
    ]
    .spacing(8);
    for (index, p) in PROVIDERS.iter().enumerate() {
        let placeholder = if p.local {
            if p.id == "ollama" {
                "http://localhost:11434"
            } else {
                "http://localhost:8080"
            }
        } else {
            p.key_hint
                .split("(formato: ")
                .nth(1)
                .map_or("", |f| f.trim_end_matches(')'))
        };
        let mut field = text_input(placeholder, &ui.keys[index])
            .on_input(move |v| Msg::Ai(Edit::SettingsKey(index, v)))
            .size(12)
            .style(qt_line_edit_style(c));
        if !p.local && !ui.show[index] {
            field = field.secure(true);
        }
        let mut line = row![
            text(if p.local {
                format!("{} — URL:", p.name)
            } else {
                format!("{}:", p.name)
            })
            .size(12)
            .color(c.text)
            .width(Length::Fixed(190.0)),
            field,
        ]
        .spacing(6)
        .align_y(iced::Alignment::Center);
        if !p.local {
            line = line.push(settings_button(
                c,
                if ui.show[index] { "Nascondi" } else { "Mostra" },
                Msg::Ai(Edit::SettingsShow(index)),
            ));
        }
        form = form.push(line);
        if !p.note.is_empty() {
            form = form.push(row![
                Space::new().width(Length::Fixed(196.0)),
                text(p.note).size(10).color(c.text_dim)
            ]);
        }
    }
    form = form.push(
        row![
            text("Max token risposta:").size(12).color(c.text),
            text_input("64000", &ui.max_tokens)
                .on_input(|v| Msg::Ai(Edit::SettingsMax(v)))
                .size(12)
                .width(Length::Fixed(110.0))
                .style(qt_line_edit_style(c)),
        ]
        .spacing(6)
        .align_y(iced::Alignment::Center),
    );
    form = form.push(
        row![
            text("Agente ACP (comando):").size(12).color(c.text),
            text_input("opencode acp", &ui.acp_command)
                .on_input(|v| Msg::Ai(Edit::SettingsAcp(v)))
                .size(12)
                .width(Length::Fill)
                .style(qt_line_edit_style(c)),
        ]
        .spacing(6)
        .align_y(iced::Alignment::Center),
    );
    form = form.push(
        iced::widget::checkbox(ui.insecure_tls)
            .label(crate::i18n::tr(
                "Ignora verifica certificato TLS (proxy/rete locale)",
            ))
            .on_toggle(|on| Msg::Ai(Edit::SettingsTls(on)))
            .size(14)
            .text_size(12),
    );
    form = form.push(
        text("Disattiva il controllo dei certificati HTTPS per le richieste AI; usalo solo con proxy locali o reti fidate.")
            .size(10)
            .color(c.text_dim),
    );
    form = form.push(settings_divider(c)).push(
        row![
            Space::new().width(Length::Fill),
            settings_button(c, "OK", Msg::Ai(Edit::SettingsOk)),
            settings_button(c, "Annulla", Msg::Ai(Edit::SettingsCancel)),
        ]
        .spacing(8),
    );
    let panel = container(form)
        .width(Length::Fixed(720.0))
        .padding(Padding::from(18))
        .style(move |_| overlay_style(c, dark));
    mouse_area(
        container(mouse_area(panel).on_press(Msg::PanelPress))
            .center(Length::Fill)
            .style(|_| container::Style {
                background: Some(Background::Color(Color::from_rgba8(0, 0, 0, 0.35))),
                ..Default::default()
            }),
    )
    .on_press(Msg::Ai(Edit::SettingsCancel))
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;

    /// Server HTTP di una sola richiesta che risponde in streaming.
    fn serve(chunks: Vec<String>, content_type: &str) -> (String, std::thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let content_type = content_type.to_string();
        let handle = std::thread::spawn(move || {
            let (mut socket, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(socket.try_clone().unwrap());
            let mut request = String::new();
            let mut length = 0usize;
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                    length = value.trim().parse().unwrap();
                }
                request.push_str(&line);
                if line == "\r\n" {
                    break;
                }
            }
            let mut body = vec![0u8; length];
            std::io::Read::read_exact(&mut reader, &mut body).unwrap();
            request.push_str(&String::from_utf8_lossy(&body));
            write!(
                socket,
                "HTTP/1.1 200 OK\r\nContent-Type: {content_type}\r\nConnection: close\r\n\r\n"
            )
            .unwrap();
            for chunk in chunks {
                socket.write_all(chunk.as_bytes()).unwrap();
                socket.flush().unwrap();
            }
            request
        });
        (address, handle)
    }

    fn collect(request: &Request) -> (Result<(), String>, Vec<Stream>) {
        let events = std::sync::Mutex::new(Vec::new());
        let result = stream(request, &AtomicBool::new(false), |e| {
            events.lock().unwrap().push(e)
        });
        (result, events.into_inner().unwrap())
    }

    fn joined(events: &[Stream], think: bool) -> String {
        events
            .iter()
            .filter_map(|e| match (e, think) {
                (Stream::Text(t), false) | (Stream::Think(t), true) => Some(t.as_str()),
                _ => None,
            })
            .collect()
    }

    fn request(pid: &'static str, base: String, model: &str, thinking: bool) -> Request {
        Request {
            pid,
            base,
            model: model.into(),
            key: "sk-ant-prova".into(),
            messages: vec![Message::new(Role::User, "Ciao".into())],
            system: "Rispondi in italiano".into(),
            max_tokens: 1000,
            thinking,
            insecure_tls: false,
        }
    }

    #[test]
    fn anthropic_streams_text_thoughts_and_usage_with_current_parameters() {
        let events = [
            r#"{"type":"message_start","message":{"usage":{"input_tokens":12}}}"#,
            r#"{"type":"content_block_start","index":0,"content_block":{"type":"thinking"}}"#,
            r#"{"type":"content_block_delta","index":0,"delta":{"type":"thinking_delta","thinking":"Penso…"}}"#,
            r#"{"type":"content_block_delta","index":1,"delta":{"type":"text_delta","text":"Ciao "}}"#,
            r#"{"type":"content_block_delta","index":1,"delta":{"type":"text_delta","text":"a te"}}"#,
            r#"{"type":"message_delta","delta":{"stop_reason":"end_turn"},"usage":{"output_tokens":5}}"#,
            r#"{"type":"message_stop"}"#,
        ];
        let chunks = events
            .iter()
            .map(|e| format!("event: x\ndata: {e}\n\n"))
            .collect();
        let (base, server) = serve(chunks, "text/event-stream");
        let (result, events) = collect(&request("anthropic", base, "claude-opus-5-5", true));
        assert_eq!(result, Ok(()));
        assert_eq!(joined(&events, false), "Ciao a te");
        assert_eq!(joined(&events, true), "Penso…");
        assert!(events.iter().any(|e| matches!(e, Stream::Usage(12, 0))));
        assert!(events.iter().any(|e| matches!(e, Stream::Usage(0, 5))));
        let sent = server.join().unwrap();
        assert!(sent.starts_with("POST /v1/messages"), "{sent}");
        assert!(sent.contains("anthropic-version: 2026-10-21"));
        assert!(sent.contains("x-api-key: sk-ant-prova"));
        assert!(sent.contains("server-side-fallback-2026-07-01"));
        let body: Value =
            serde_json::from_str(&sent[sent.find("\r\n\r\n").unwrap() + 4..]).unwrap();
        assert_eq!(
            body["thinking"],
            json!({"type": "adaptive", "display": "summarized"})
        );
        assert_eq!(body["system"], "Rispondi in italiano");
        assert_eq!(body["fallbacks"], "default");
        assert!(body.get("temperature").is_none());
    }

    #[test]
    fn ollama_and_openai_compatible_streams_are_parsed_and_errors_shown() {
        let lines = vec![
            "{\"message\":{\"content\":\"Uno \"},\"done\":false}\n".to_string(),
            "{\"message\":{\"content\":\"due\"},\"done\":false}\n".to_string(),
            "{\"done\":true,\"prompt_eval_count\":7,\"eval_count\":20,\"eval_duration\":2000000000}\n"
                .to_string(),
        ];
        let (base, server) = serve(lines, "application/x-ndjson");
        let (result, events) = collect(&request("ollama", base, "llama3.2", false));
        assert_eq!(result, Ok(()));
        assert_eq!(joined(&events, false), "Uno due");
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Stream::Speed(s) if (*s - 10.0).abs() < 1e-6))
        );
        let sent = server.join().unwrap();
        assert!(sent.starts_with("POST /api/chat"));
        assert!(sent.contains("\"role\":\"system\""));

        let sse = vec![
            "data: {\"choices\":[{\"delta\":{\"reasoning_content\":\"hmm\"}}]}\n\n".to_string(),
            "data: {\"choices\":[{\"delta\":{\"content\":\"Risposta\"}}]}\n\n".to_string(),
            "data: {\"choices\":[],\"usage\":{\"prompt_tokens\":3,\"completion_tokens\":4},\"timings\":{\"predicted_per_second\":31.5}}\n\n".to_string(),
            "data: [DONE]\n\n".to_string(),
        ];
        let (base, server) = serve(sse, "text/event-stream");
        let (result, events) = collect(&request("llamacpp", base, "llama-3.2", false));
        assert_eq!(result, Ok(()));
        assert_eq!(joined(&events, false), "Risposta");
        assert_eq!(joined(&events, true), "hmm");
        assert!(events.iter().any(|e| matches!(e, Stream::Usage(3, 4))));
        assert!(
            server
                .join()
                .unwrap()
                .starts_with("POST /v1/chat/completions")
        );

        let (base, server) = serve(
            vec!["data: {\"type\":\"error\",\"error\":{\"message\":\"Overloaded\"}}\n\n".into()],
            "text/event-stream",
        );
        let (result, _) = collect(&request("anthropic", base, "claude-haiku-5-5", false));
        assert_eq!(result, Err("Overloaded".into()));
        let sent = server.join().unwrap();
        assert!(!sent.contains("fallback"), "haiku 5.5 non ha il ripiego");
    }

    #[test]
    fn code_blocks_slash_commands_and_key_checks() {
        assert_eq!(
            extract_code_block("Ecco:\n```rust\nfn a() {}\n```\nfine"),
            "fn a() {}"
        );
        let two = "```\na\n```\n```\nb\n```";
        assert_eq!(extract_code_block(two), two);
        assert_eq!(extract_code_block("solo testo"), "solo testo");
        assert!(validate_key("anthropic", "sk-ant-x").is_none());
        assert!(validate_key("gemini", "sk-x").is_some());
        assert!(validate_key("ollama", "").is_none());
    }

    #[test]
    fn the_panel_sends_through_the_dock_and_applies_the_answer() {
        use crate::menu_audit::{Doc, Env, fresh};
        let env = Env::new("ai-panel");
        let (mut state, _) = fresh(&env, 1, Doc::Md);
        let _ = crate::run_action(&mut state, Action::AiAssistant);
        assert!(state.panels.dock_open(DOCK));
        // Senza chiave: avviso nel pannello, nessuna richiesta.
        set_input(&mut state.ai, "/explain");
        let _ = update(&mut state, Edit::Send);
        assert!(state.ai.running.is_none());
        assert!(state.ai.history[0].content.contains("Chiave API mancante"));
        // Provider locale con un server finto: la risposta arriva a pezzi.
        let chunks = vec![
            "{\"message\":{\"content\":\"```md\\nNuovo testo\\n```\"},\"done\":false}\n"
                .to_string(),
            "{\"done\":true,\"eval_count\":3,\"eval_duration\":1000000000}\n".to_string(),
        ];
        let (base, server) = serve(chunks, "application/x-ndjson");
        state.settings.set_secret(&key_setting("ollama"), &base);
        let _ = update(&mut state, Edit::Provider(ProviderChoice(4)));
        let _ = update(&mut state, Edit::Clear);
        set_input(&mut state.ai, "/fix");
        let _ = update(&mut state, Edit::Send);
        let sent = server.join().unwrap();
        assert!(
            sent.contains("Trova e correggi tutti i bug"),
            "lo slash diventa il prompt"
        );
        // Gli eventi del thread arrivano come messaggi: qui a mano.
        let generation = state.ai.generation;
        let _ = update(
            &mut state,
            Edit::Event(generation, Stream::Text("```md\nNuovo testo\n```".into())),
        );
        let _ = update(&mut state, Edit::Event(generation, Stream::Done));
        assert!(state.ai.running.is_none());
        assert_eq!(state.ai.history.last().unwrap().role, Role::Assistant);
        let _ = update(&mut state, Edit::ToFile);
        assert!(
            state
                .active_editor()
                .unwrap()
                .text()
                .starts_with("Nuovo testo")
        );
        // Un evento di una richiesta vecchia non tocca la chat.
        let before = state.ai.history.len();
        let _ = update(
            &mut state,
            Edit::Event(generation - 1, Stream::Text("x".into())),
        );
        assert_eq!(state.ai.history.len(), before);
        assert_eq!(
            state.settings.get_string("ai/provider"),
            "ollama",
            "provider ricordato"
        );
    }

    #[test]
    fn ai_responses_are_selectable_plain_text_and_cannot_be_edited() {
        use crate::menu_audit::{Doc, Env, fresh};
        let env = Env::new("ai-selectable");
        let (mut state, _) = fresh(&env, 1, Doc::Md);
        assert!(!state.ai.formatted, "default selezionabile");
        state.ai.history.push(Message::new(
            Role::Assistant,
            "Ciao **mondo**\n\n- uno\n- due\n".into(),
        ));
        let _ = update(&mut state, Edit::Formatted(false));
        let text = state.ai.response_editors[&0].text();
        assert_eq!(text, "Ciao mondo\n\n• uno\n• due");
        let _ = update(&mut state, Edit::SelectResponse(0));
        let selection = state.ai.response_editors[&0]
            .selection()
            .unwrap_or_default();
        assert!(selection.contains("Ciao mondo"), "{selection}");
        let _ = update(
            &mut state,
            Edit::ResponseAction(0, text_editor::Action::Edit(text_editor::Edit::Insert('x'))),
        );
        assert_eq!(state.ai.response_editors[&0].text(), text);
        assert!(state.ai.response_editors[&0].selection().is_some());
        let _ = update(&mut state, Edit::ResponseMenu(0));
        assert!(state.popup_menu.is_some(), "menu contestuale Copia");
    }

    #[test]
    fn normal_message_context_uses_only_the_selected_text_when_present() {
        use crate::menu_audit::{Doc, Env, fresh, select, set_text};
        let env = Env::new("ai-selection-context");
        let (mut state, _) = fresh(&env, 1, Doc::Md);
        set_text(&mut state, "alfa beta\ngamma delta\n");
        select(&mut state, 5, 9);
        let context = message_context(&state).expect("contesto selezione");
        assert!(context.contains("(selected text)"), "{context}");
        assert!(context.contains("beta"), "{context}");
        assert!(
            !context.contains("gamma"),
            "inviato tutto il file: {context}"
        );
        // «Chiedi sul file» resta il file intero anche con selezione.
        let whole = file_context(&state).expect("contesto file");
        assert!(whole.contains("gamma"), "{whole}");
        assert!(!whole.contains("(selected text)"), "{whole}");
        // Senza selezione il messaggio normale allega di nuovo tutto il file.
        select(&mut state, 0, 0);
        let whole = message_context(&state).expect("contesto file completo");
        assert!(whole.contains("gamma") && !whole.contains("(selected text)"));
    }

    #[test]
    fn ai_sees_active_sheet_and_applies_csv_answer_to_it() {
        use crate::menu_audit::{Doc, Env, fresh};
        let env = Env::new("ai-sheet");
        let (mut state, _) = fresh(&env, 1, Doc::Md);
        let path = env.file("dati.csv");
        fs::write(&path, "nome,valore\nA,1\nB,2\n").unwrap();
        sheet_tab::open_path(&mut state, path);
        let tab = state.active().unwrap();
        assert!(state.sheet_tabs.contains_key(&tab));
        let context = file_context(&state).expect("contesto del foglio");
        assert!(context.contains("(spreadsheet)"), "{context}");
        assert!(context.contains("nome,valore"), "{context}");
        assert!(context.contains("```csv"), "{context}");
        assert!(context.contains("A,1"), "{context}");
        state
            .ai
            .history
            .push(Message::new(Role::User, "aggiorna".into()));
        state.ai.history.push(Message::new(
            Role::Assistant,
            "Ecco il foglio aggiornato:\n```csv\nnome,valore\nA,10\nB,20\n```\n".into(),
        ));
        let _ = update(&mut state, Edit::ToFile);
        let sheet = &state.sheet_tabs[&tab];
        assert_eq!(sheet.rows[0], vec!["A", "10"]);
        assert_eq!(sheet.rows[1], vec!["B", "20"]);
        assert!(
            state.status.contains("foglio aggiornato"),
            "{}",
            state.status
        );
        let _ = crate::sheet_tab::update(&mut state, tab, sheet_tab::Edit::Undo);
        assert_eq!(state.sheet_tabs[&tab].rows[0], vec!["A", "1"]);
    }
}

#[cfg(test)]
mod agent_tool_tests {
    use super::*;
    use crate::menu_audit::{Doc, Env, fresh};

    #[test]
    fn local_goto_replace_and_audit_work_without_provider() {
        let env = Env::new("ai-tools");
        let (mut state, _) = fresh(&env, 1, Doc::Md);
        let tab = state.active().unwrap();
        state.edit_tab(tab, |source, _| {
            Some(textops::Edit {
                start: 0,
                end: source.len(),
                text: "alfa\nbeta alfa\n".into(),
                selection: (0, 0),
            })
        });
        set_input(&mut state.ai, "/goto 2");
        let _ = update(&mut state, Edit::Send);
        assert_eq!(state.active_editor().unwrap().cursor_position().0, 1);
        assert!(
            state
                .settings
                .string_list("ai/audit_log")
                .iter()
                .any(|l| l.contains("goto 2"))
        );

        set_input(&mut state.ai, "/replace alfa => gamma");
        let _ = update(&mut state, Edit::Send);
        assert!(state.ai.edit_pending.is_some());
        let _ = update(&mut state, Edit::ApplyPending);
        assert_eq!(state.active_editor().unwrap().text(), "gamma\nbeta gamma\n");
        assert!(state.ai.edit_pending.is_none());

        // /clear (alias /reset, /new) azzera conversazione e contesto.
        state
            .ai
            .history
            .push(Message::new(Role::User, "domanda precedente".into()));
        state.ai.file_ctx = Some(42);
        set_input(&mut state.ai, "/clear");
        let _ = update(&mut state, Edit::Send);
        assert!(state.ai.history.is_empty());
        assert!(state.ai.file_ctx.is_none());
        assert!(state.ai.input.text().is_empty());
        assert!(state.ai.status.contains("contesto azzerato"));
    }

    #[test]
    fn insecure_tls_setting_round_trips_and_propagates_to_chat_request() {
        let env = Env::new("ai-tls");
        let (mut state, _) = fresh(&env, 1, Doc::Md);
        let _ = update(&mut state, Edit::SettingsOpen);
        let _ = update(&mut state, Edit::SettingsTls(true));
        let _ = update(&mut state, Edit::SettingsOk);
        assert!(state.settings.ai_insecure_tls());
        let reloaded = AppSettings::load_from(state.settings.path().to_path_buf(), None);
        assert!(reloaded.ai_insecure_tls());
        let req = Request {
            pid: "deepseek",
            base: String::new(),
            model: "deepseek-v4-pro".into(),
            key: "sk-test".into(),
            messages: vec![Message::new(Role::User, "ciao".into())],
            system: String::new(),
            max_tokens: 4096,
            thinking: false,
            insecure_tls: true,
        };
        assert!(to_chat_request(&req).insecure_tls);
    }

    #[test]
    fn always_approved_command_is_persisted() {
        let env = Env::new("ai-always");
        let (mut state, _) = fresh(&env, 1, Doc::Md);
        state.ai.git_pending.push(gitview::AiCommand {
            args: vec!["add".into(), "file.txt".into()],
            write: true,
            danger: false,
            preview: String::new(),
        });
        let _ = update(&mut state, Edit::GitAlways(0));
        assert!(
            state
                .settings
                .string_list("ai/git_allowed")
                .iter()
                .any(|sub| sub == "add")
        );
        let reloaded = AppSettings::load_from(state.settings.path().to_path_buf(), None);
        assert!(
            reloaded
                .string_list("ai/git_allowed")
                .iter()
                .any(|sub| sub == "add")
        );
    }

    #[test]
    fn sending_while_running_queues_the_message() {
        let env = Env::new("ai-queue");
        let (mut state, _) = fresh(&env, 1, Doc::Md);
        state.ai.running = Some(Running {
            cancel: Arc::new(AtomicBool::new(false)),
            started: Instant::now(),
            chars: 0,
            inline: None,
            usage: None,
            output_tokens: 0,
            speed: None,
        });
        set_input(&mut state.ai, "secondo messaggio");
        let _ = update(&mut state, Edit::Send);
        assert_eq!(state.ai.queue.len(), 1);
        assert_eq!(state.ai.queue[0].0, "secondo messaggio");
        assert!(state.ai.input.text().is_empty());
        let _ = update(&mut state, Edit::ClearQueue);
        assert!(state.ai.queue.is_empty());
    }

    #[test]
    fn acp_done_pushes_an_assistant_message() {
        let env = Env::new("ai-acp-done");
        let (mut state, _) = fresh(&env, 1, Doc::Md);
        let _ = update(&mut state, Edit::AcpDone(Ok("risposta agente".into())));
        assert_eq!(state.ai.history.last().unwrap().content, "risposta agente");
        let _ = update(&mut state, Edit::AcpDone(Err("errore".into())));
        assert!(state.ai.history.last().unwrap().content.contains("errore"));
    }
}
