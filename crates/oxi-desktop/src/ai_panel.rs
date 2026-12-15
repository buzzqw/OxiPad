//! AI Assistant (P-01), come `plugins/ai_plugin.py`: dock «AI Assistant»
//! (Ctrl+Alt+A) con provider Anthropic, OpenAI, Gemini, DeepSeek, Ollama e
//! llama.cpp; risposta in streaming, «Extended Thinking» con i pensieri in
//! un riquadro richiudibile, «✏ Inline edit», «▶ System prompt»,
//! «📄 Chiedi sul file», «✏ Chiedi sulla selezione», azioni rapide e
//! «Altro ▾», comandi slash (/explain /fix /refactor /doc /test /review
//! /optimize /file), «+ Contesto», «📎 Allega file» (testo; immagini per
//! Anthropic e Gemini), «⬇ Al file», «↔ Diff» (Confronta e unisci),
//! «📄 Nuovo tab», «📋 Copia», «↻ Rigenera», «Pulisci chat», «▶ Invia» /
//! «⏹ Ferma», stima token e costo, velocità tok/s; «↻» ricarica i modelli
//! dal provider, «⚙» le chiavi (nel file segreti, 0600), gli URL locali e
//! il massimo di token.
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
use serde_json::{Value, json};

use super::*;

pub const DOCK: usize = 10;
pub const DOCK_WIDTH: u16 = 460;
pub const INPUT_ID: &str = "oxipad-ai-input";
const DEFAULT_MAX_TOKENS: u32 = 64_000;
const ANTHROPIC_VERSION: &str = "2026-10-21";
/// Ogni quanto il thread consegna il testo accumulato (come upstream).
const FLUSH: Duration = Duration::from_millis(40);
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

/// Modelli Anthropic che accettano il ripiego lato server sui rifiuti.
const FALLBACK_MODELS: [&str; 5] = [
    "claude-fable-5-2",
    "claude-fable-5-1",
    "claude-opus-5-5",
    "claude-opus-5",
    "claude-sonnet-5-5",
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

#[derive(Debug, Clone)]
pub struct Message {
    pub role: Role,
    pub content: String,
    pub images: Vec<Image>,
    items: Vec<markdown::Item>,
}

impl Message {
    fn new(role: Role, content: String) -> Self {
        let items = if role == Role::Assistant {
            markdown::parse(&content).collect()
        } else {
            Vec::new()
        };
        Self {
            role,
            content,
            images: Vec::new(),
            items,
        }
    }

    fn reparse(&mut self) {
        self.items = markdown::parse(&self.content).collect();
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
    pub system_open: bool,
    pub system: String,
    pub input: text_editor::Content,
    pub history: Vec<Message>,
    pub pending_images: Vec<Image>,
    pub thoughts: String,
    pub thoughts_open: bool,
    running: Option<Running>,
    generation: u64,
    pub status: String,
    loaded: bool,
}

#[derive(Debug, Clone)]
pub struct SettingsUi {
    pub keys: Vec<String>,
    pub show: Vec<bool>,
    pub max_tokens: String,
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
    Link(String),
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
    })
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

fn code_of(state: &State, limit: usize, selection_first: bool) -> Option<(String, String)> {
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
fn ensure_loaded(state: &mut State) {
    if state.ai.loaded {
        return;
    }
    let settings = &state.settings;
    let provider = settings.get_string("ai/provider");
    let model = settings.get_string("ai/assistant_model");
    let system = settings.get_string("ai/system_prompt");
    let ai = &mut state.ai;
    ai.loaded = true;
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

/// Voci del menu contestuale e pulsanti: contesto nella casella o invio.
pub fn ask_about_file(state: &mut State) -> Task<Msg> {
    let open = open(state);
    if let Some((language, code)) = code_of(state, 10_000, false) {
        let name = crate::active_path(state)
            .and_then(|path| path.file_name().map(|n| n.to_string_lossy().into_owned()))
            .unwrap_or_else(|| "file".to_string());
        set_input(
            &mut state.ai,
            &format!("File: {name}\n\n```{language}\n{code}\n```\n\n"),
        );
    }
    open
}

pub fn ask_about_selection(state: &mut State) -> Task<Msg> {
    let has_selection = state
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
}

fn send(state: &mut State) -> Task<Msg> {
    ensure_loaded(state);
    if state.ai.running.is_some() {
        return Task::none();
    }
    let mut text = state.ai.input.text().trim().to_string();
    if text.is_empty() {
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

fn friendly_error(error: oxi_http::HttpError) -> String {
    match error {
        oxi_http::HttpError::Status(code, body) => {
            let detail = serde_json::from_str::<Value>(&body)
                .ok()
                .and_then(|v| {
                    v.pointer("/error/message")
                        .or_else(|| v.pointer("/error"))
                        .and_then(Value::as_str)
                        .map(str::to_string)
                })
                .unwrap_or(body);
            let hint = match code {
                401 | 403 => "chiave API non valida o senza permessi",
                404 => "modello o indirizzo non trovato",
                429 => "troppe richieste o credito esaurito",
                500..=599 => "il servizio ha un problema, riprova tra poco",
                _ => "richiesta rifiutata",
            };
            format!("HTTP {code}: {hint}. {detail}")
        }
        other => other.to_string(),
    }
}

fn text_with_images(message: &Message, anthropic: bool) -> Value {
    if message.images.is_empty() {
        return Value::String(message.content.clone());
    }
    let mut parts: Vec<Value> = message
        .images
        .iter()
        .map(|image| {
            if anthropic {
                json!({"type": "image", "source": {"type": "base64", "media_type": image.media_type, "data": image.data}})
            } else {
                Value::Null
            }
        })
        .collect();
    parts.push(json!({"type": "text", "text": message.content}));
    Value::Array(parts)
}

fn role_name(role: Role) -> &'static str {
    if role == Role::Assistant {
        "assistant"
    } else {
        "user"
    }
}

/// Esegue la richiesta in streaming; `emit` riceve testo e pensieri a
/// pezzi (al più ogni 40 ms), uso dei token e velocità.
pub fn stream(request: &Request, cancel: &AtomicBool, emit: impl Fn(Stream)) -> Result<(), String> {
    let mut text_buffer = String::new();
    let mut think_buffer = String::new();
    let mut last_flush = Instant::now();
    let mut error: Option<String> = None;
    let started = Instant::now();
    let mut output_chars = 0usize;
    let flush = |text: &mut String, think: &mut String, emit: &dyn Fn(Stream)| {
        if !think.is_empty() {
            emit(Stream::Think(std::mem::take(think)));
        }
        if !text.is_empty() {
            emit(Stream::Text(std::mem::take(text)));
        }
    };
    let (url, headers, body, sse): (String, Vec<(String, String)>, Value, bool) = match request.pid
    {
        "anthropic" => {
            let messages: Vec<Value> = request
                .messages
                .iter()
                .map(|m| json!({"role": role_name(m.role), "content": text_with_images(m, true)}))
                .collect();
            let mut body = json!({
                "model": request.model,
                "max_tokens": request.max_tokens,
                "stream": true,
                "messages": messages,
            });
            if !request.system.is_empty() {
                body["system"] = Value::String(request.system.clone());
            }
            if request.thinking {
                body["thinking"] = json!({"type": "adaptive", "display": "summarized"});
            }
            let mut headers = vec![
                ("x-api-key".to_string(), request.key.trim().to_string()),
                (
                    "anthropic-version".to_string(),
                    ANTHROPIC_VERSION.to_string(),
                ),
            ];
            if FALLBACK_MODELS.contains(&request.model.as_str()) {
                body["fallbacks"] = Value::String("default".into());
                headers.push((
                    "anthropic-beta".to_string(),
                    "server-side-fallback-2026-07-01".to_string(),
                ));
            }
            let base = if request.base.is_empty() {
                "https://api.anthropic.com"
            } else {
                &request.base
            };
            (format!("{base}/v1/messages"), headers, body, true)
        }
        "gemini" => {
            let contents: Vec<Value> = request
                .messages
                .iter()
                .map(|m| {
                    let mut parts: Vec<Value> = m
                        .images
                        .iter()
                        .map(|i| json!({"inline_data": {"mime_type": i.media_type, "data": i.data}}))
                        .collect();
                    parts.push(json!({"text": m.content}));
                    json!({"role": if m.role == Role::Assistant {"model"} else {"user"}, "parts": parts})
                })
                .collect();
            let mut body = json!({
                "contents": contents,
                "generationConfig": {"maxOutputTokens": request.max_tokens},
            });
            if !request.system.is_empty() {
                body["systemInstruction"] = json!({"parts": [{"text": request.system}]});
            }
            let base = if request.base.is_empty() {
                "https://generativelanguage.googleapis.com"
            } else {
                &request.base
            };
            (
                format!(
                    "{base}/v1beta/models/{}:streamGenerateContent?alt=sse",
                    request.model
                ),
                vec![("x-goog-api-key".to_string(), request.key.trim().to_string())],
                body,
                true,
            )
        }
        "ollama" => {
            let mut messages: Vec<Value> = Vec::new();
            if !request.system.is_empty() {
                messages.push(json!({"role": "system", "content": request.system}));
            }
            messages.extend(
                request
                    .messages
                    .iter()
                    .map(|m| json!({"role": role_name(m.role), "content": m.content})),
            );
            (
                format!("{}/api/chat", request.base),
                Vec::new(),
                json!({"model": request.model, "messages": messages, "stream": true}),
                false,
            )
        }
        _ => {
            // OpenAI, DeepSeek e llama.cpp: API compatibile OpenAI.
            let mut messages: Vec<Value> = Vec::new();
            if !request.system.is_empty() {
                messages.push(json!({"role": "system", "content": request.system}));
            }
            messages.extend(
                request
                    .messages
                    .iter()
                    .map(|m| json!({"role": role_name(m.role), "content": m.content})),
            );
            let mut body = json!({
                "model": request.model,
                "messages": messages,
                "stream": true,
            });
            let url = match request.pid {
                "openai" => {
                    body["max_completion_tokens"] = json!(request.max_tokens);
                    body["stream_options"] = json!({"include_usage": true});
                    let base = if request.base.is_empty() {
                        "https://api.openai.com"
                    } else {
                        &request.base
                    };
                    format!("{base}/v1/chat/completions")
                }
                "deepseek" => {
                    body["max_tokens"] = json!(request.max_tokens);
                    let base = if request.base.is_empty() {
                        "https://api.deepseek.com"
                    } else {
                        &request.base
                    };
                    format!("{base}/chat/completions")
                }
                _ => format!("{}/v1/chat/completions", request.base),
            };
            let headers = if request.key.trim().is_empty() {
                Vec::new()
            } else {
                vec![(
                    "Authorization".to_string(),
                    format!("Bearer {}", request.key.trim()),
                )]
            };
            (url, headers, body, true)
        }
    };
    let header_refs: Vec<(&str, &str)> = headers
        .iter()
        .map(|(name, value)| (name.as_str(), value.as_str()))
        .collect();
    let result = oxi_http::post_json_lines(
        &url,
        &header_refs,
        &body.to_string(),
        Duration::from_secs(20),
        Duration::from_secs(300),
        |line| {
            if cancel.load(Ordering::Relaxed) {
                return false;
            }
            let payload = if sse {
                match line.strip_prefix("data:") {
                    Some(data) => data.trim(),
                    None => return true,
                }
            } else {
                line.trim()
            };
            if payload.is_empty() {
                return true;
            }
            if payload == "[DONE]" {
                return false;
            }
            let Ok(event) = serde_json::from_str::<Value>(payload) else {
                return true;
            };
            let mut text = |piece: &str| {
                output_chars += piece.chars().count();
                text_buffer.push_str(piece);
            };
            match request.pid {
                "anthropic" => match event["type"].as_str().unwrap_or("") {
                    "content_block_delta" => {
                        let delta = &event["delta"];
                        match delta["type"].as_str().unwrap_or("") {
                            "text_delta" => text(delta["text"].as_str().unwrap_or("")),
                            "thinking_delta" => {
                                think_buffer.push_str(delta["thinking"].as_str().unwrap_or(""));
                            }
                            _ => {}
                        }
                    }
                    "message_start" => {
                        let input = event
                            .pointer("/message/usage/input_tokens")
                            .and_then(Value::as_u64)
                            .unwrap_or(0);
                        emit(Stream::Usage(input, 0));
                    }
                    "message_delta" => {
                        if let Some(output) = event
                            .pointer("/usage/output_tokens")
                            .and_then(Value::as_u64)
                        {
                            emit(Stream::Usage(0, output));
                        }
                        match event.pointer("/delta/stop_reason").and_then(Value::as_str) {
                            Some("refusal") => emit(Stream::Note(
                                "⚠ Il modello ha rifiutato la richiesta.".into(),
                            )),
                            Some("max_tokens") => emit(Stream::Note(
                                "⚠ Risposta troncata: raggiunto il massimo di token (⚙).".into(),
                            )),
                            _ => {}
                        }
                    }
                    "error" => {
                        error = Some(
                            event
                                .pointer("/error/message")
                                .and_then(Value::as_str)
                                .unwrap_or("errore del servizio")
                                .to_string(),
                        );
                        return false;
                    }
                    _ => {}
                },
                "gemini" => {
                    if let Some(parts) = event
                        .pointer("/candidates/0/content/parts")
                        .and_then(Value::as_array)
                    {
                        for part in parts {
                            let piece = part["text"].as_str().unwrap_or("");
                            if part["thought"].as_bool() == Some(true) {
                                think_buffer.push_str(piece);
                            } else {
                                text(piece);
                            }
                        }
                    }
                    if let Some(usage) = event.get("usageMetadata") {
                        emit(Stream::Usage(
                            usage["promptTokenCount"].as_u64().unwrap_or(0),
                            usage["candidatesTokenCount"].as_u64().unwrap_or(0),
                        ));
                    }
                    if let Some(message) = event.pointer("/error/message").and_then(Value::as_str) {
                        error = Some(message.to_string());
                        return false;
                    }
                }
                "ollama" => {
                    if let Some(message) = event.get("error").and_then(Value::as_str) {
                        error = Some(message.to_string());
                        return false;
                    }
                    if let Some(piece) = event.pointer("/message/thinking").and_then(Value::as_str)
                    {
                        think_buffer.push_str(piece);
                    }
                    text(
                        event
                            .pointer("/message/content")
                            .and_then(Value::as_str)
                            .unwrap_or(""),
                    );
                    if event["done"].as_bool() == Some(true) {
                        let output = event["eval_count"].as_u64().unwrap_or(0);
                        emit(Stream::Usage(
                            event["prompt_eval_count"].as_u64().unwrap_or(0),
                            output,
                        ));
                        let nanos = event["eval_duration"].as_u64().unwrap_or(0);
                        if nanos > 0 {
                            emit(Stream::Speed(output as f64 / (nanos as f64 / 1e9)));
                        }
                        return false;
                    }
                }
                _ => {
                    if let Some(message) = event.pointer("/error/message").and_then(Value::as_str) {
                        error = Some(message.to_string());
                        return false;
                    }
                    let delta = event.pointer("/choices/0/delta");
                    if let Some(delta) = delta {
                        if let Some(piece) = delta
                            .get("reasoning_content")
                            .or_else(|| delta.get("reasoning"))
                            .and_then(Value::as_str)
                        {
                            think_buffer.push_str(piece);
                        }
                        text(delta["content"].as_str().unwrap_or(""));
                    }
                    if let Some(usage) = event.get("usage").filter(|u| u.is_object()) {
                        emit(Stream::Usage(
                            usage["prompt_tokens"].as_u64().unwrap_or(0),
                            usage["completion_tokens"].as_u64().unwrap_or(0),
                        ));
                    }
                    if let Some(speed) = event
                        .pointer("/timings/predicted_per_second")
                        .and_then(Value::as_f64)
                    {
                        emit(Stream::Speed(speed));
                    }
                }
            }
            if last_flush.elapsed() >= FLUSH {
                flush(&mut text_buffer, &mut think_buffer, &emit);
                last_flush = Instant::now();
            }
            true
        },
    );
    flush(&mut text_buffer, &mut think_buffer, &emit);
    if let Some(error) = error {
        return Err(error);
    }
    result.map_err(friendly_error)?;
    let _ = (started, output_chars);
    Ok(())
}

/// Elenco dei modelli dal provider (pulsante «↻»).
pub fn fetch_models(pid: &str, key: &str, base: &str) -> Result<Vec<String>, String> {
    let timeout = Duration::from_secs(15);
    let key = key.trim();
    let (url, headers): (String, Vec<(&str, String)>) = match pid {
        "anthropic" => (
            "https://api.anthropic.com/v1/models?limit=100".into(),
            vec![
                ("x-api-key", key.to_string()),
                ("anthropic-version", ANTHROPIC_VERSION.to_string()),
            ],
        ),
        "openai" => (
            "https://api.openai.com/v1/models".into(),
            vec![("Authorization", format!("Bearer {key}"))],
        ),
        "deepseek" => (
            "https://api.deepseek.com/models".into(),
            vec![("Authorization", format!("Bearer {key}"))],
        ),
        "gemini" => (
            "https://generativelanguage.googleapis.com/v1beta/models?pageSize=200".into(),
            vec![("x-goog-api-key", key.to_string())],
        ),
        "ollama" => (format!("{base}/api/tags"), Vec::new()),
        _ => (format!("{base}/v1/models"), Vec::new()),
    };
    let header_refs: Vec<(&str, &str)> = headers.iter().map(|(n, v)| (*n, v.as_str())).collect();
    let response =
        oxi_http::get_with_headers(&url, &header_refs, timeout).map_err(friendly_error)?;
    let value: Value = serde_json::from_str(&response.body).map_err(|e| e.to_string())?;
    let mut list: Vec<String> = match pid {
        "gemini" => value["models"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|m| {
                m["supportedGenerationMethods"]
                    .as_array()
                    .is_some_and(|methods| methods.iter().any(|x| x == "generateContent"))
            })
            .filter_map(|m| m["name"].as_str())
            .map(|name| name.trim_start_matches("models/").to_string())
            .collect(),
        "ollama" => value["models"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|m| m["name"].as_str().map(str::to_string))
            .collect(),
        _ => value["data"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|m| m["id"].as_str().map(str::to_string))
            .filter(|id| {
                pid != "openai"
                    || id.starts_with("gpt")
                    || id.starts_with('o')
                    || id.starts_with("chatgpt")
            })
            .collect(),
    };
    if pid == "openai" {
        list.sort();
    }
    if list.is_empty() {
        return Err("nessun modello nella risposta".into());
    }
    Ok(list)
}

fn last_response(ai: &Ai) -> Option<&str> {
    ai.history
        .iter()
        .rev()
        .find(|m| m.role == Role::Assistant)
        .map(|m| m.content.as_str())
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
        (running.output_tokens > 0 && elapsed > 0.0).then(|| running.output_tokens as f64 / elapsed)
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

fn on_event(state: &mut State, event: Stream) -> Task<Msg> {
    let ai = &mut state.ai;
    match event {
        Stream::Text(piece) => {
            if let Some(running) = &mut ai.running {
                running.chars += piece.chars().count();
            }
            match ai.history.last_mut() {
                Some(last) if last.role == Role::Assistant => {
                    last.content.push_str(&piece);
                    last.reparse();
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
        Stream::Done => finish(state),
        Stream::Error(error) => {
            push_system(ai, format!("❌ {error}"));
            ai.running = None;
            ai.status = "Errore".into();
        }
    }
    Task::none()
}

pub fn update(state: &mut State, edit: Edit) -> Task<Msg> {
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
            state.ai.status = "⟳ Aggiornamento modelli…".into();
            let (sender, receiver) = futures::channel::oneshot::channel();
            std::thread::spawn(move || {
                let _ = sender.send(fetch_models(pid, &key, &base));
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
        Edit::Send => return send(state),
        Edit::Stop => {
            if let Some(running) = state.ai.running.take() {
                running.cancel.store(true, Ordering::Relaxed);
                push_system(&mut state.ai, "⏹ Generazione interrotta");
                state.ai.status.clear();
            }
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
            if let Some(answer) = last_response(&state.ai).map(str::to_string)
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
            ai.thoughts.clear();
            ai.pending_images.clear();
            ai.status.clear();
        }
        Edit::ThoughtsToggle => state.ai.thoughts_open = !state.ai.thoughts_open,
        Edit::Link(url) => state.status = open_url(&url),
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
    match fs::read(path) {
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

pub fn view(state: &State) -> Element<'_, Msg> {
    let ai = &state.ai;
    let c = chrome(state);
    let dark = state.settings.is_dark();
    let small = |label: &str, message: Option<Msg>| -> Element<'_, Msg> {
        let mut b = iced::widget::button(text(label.to_string()).size(11))
            .padding(Padding::from([3.0, 7.0]))
            .style(chrome_button_style(c, 4.0));
        if let Some(message) = message {
            b = b.on_press(message);
        }
        b.into()
    };
    let running = ai.running.is_some();
    let providers: Vec<ProviderChoice> = (0..PROVIDERS.len()).map(ProviderChoice).collect();
    let mut model_list = models(ai);
    if !model_list.contains(&ai.model) {
        model_list.insert(0, ai.model.clone());
    }
    let top = row![
        text("Provider:").size(11).color(c.text),
        iced::widget::pick_list(providers, Some(ProviderChoice(ai.provider)), |p| {
            Msg::Ai(Edit::Provider(p))
        })
        .text_size(11)
        .width(Length::FillPortion(3)),
        text("Modello:").size(11).color(c.text),
        iced::widget::pick_list(model_list, Some(ai.model.clone()), |m| Msg::Ai(
            Edit::Model(m)
        ))
        .text_size(11)
        .width(Length::FillPortion(4)),
        small("↻", Some(Msg::Ai(Edit::RefreshModels))),
        small("⚙", Some(Msg::Ai(Edit::SettingsOpen))),
    ]
    .spacing(4)
    .align_y(iced::Alignment::Center);
    let mut options = row![].spacing(10).align_y(iced::Alignment::Center);
    if thinking_supported(ai) {
        options = options.push(
            iced::widget::checkbox(ai.thinking)
                .label(crate::i18n::tr("Extended Thinking"))
                .on_toggle(|on| Msg::Ai(Edit::Thinking(on)))
                .size(13)
                .text_size(11),
        );
    }
    options = options.push(
        iced::widget::checkbox(ai.inline)
            .label(crate::i18n::tr("✏ Inline edit"))
            .on_toggle(|on| Msg::Ai(Edit::Inline(on)))
            .size(13)
            .text_size(11),
    );
    options = options.push(Space::new().width(Length::Fill)).push(small(
        if ai.system_open {
            "▼ System prompt"
        } else {
            "▶ System prompt"
        },
        Some(Msg::Ai(Edit::SystemToggle)),
    ));
    let mut body = column![top, options].spacing(6);
    if ai.system_open {
        body = body.push(
            text_input(
                "Prompt di sistema (opzionale) — es. 'Rispondi sempre in italiano'",
                &ai.system,
            )
            .on_input(|v| Msg::Ai(Edit::System(v)))
            .size(11)
            .style(qt_line_edit_style(c)),
        );
    }
    let mut actions = row![
        small("Chiedi sul file", Some(Msg::Ai(Edit::AskFile))),
        small(
            "✏ Chiedi sulla selezione",
            Some(Msg::Ai(Edit::AskSelection))
        ),
    ]
    .spacing(4);
    let quick: Vec<Element<'_, Msg>> = (0..4)
        .map(|i| small(ACTIONS[i].0, (!running).then_some(Msg::Ai(Edit::Action(i)))))
        .collect();
    let more = iced::widget::pick_list(
        (4..ACTIONS.len()).map(MoreChoice).collect::<Vec<_>>(),
        None::<MoreChoice>,
        |m| Msg::Ai(Edit::More(m)),
    )
    .placeholder("Altro ▾")
    .text_size(11)
    .padding(Padding::from([3.0, 6.0]));
    actions = actions.push(Space::new().width(Length::Fill));
    body = body.push(actions).push(
        row(quick)
            .push(more)
            .spacing(4)
            .align_y(iced::Alignment::Center),
    );
    // Chat.
    let theme = if dark { Theme::Dark } else { Theme::Light };
    let mut chat = column![].spacing(8).padding(Padding {
        top: 4.0,
        right: 14.0,
        bottom: 4.0,
        left: 4.0,
    });
    if ai.history.is_empty() {
        chat = chat.push(
            text("Scrivi un messaggio o usa «Chiedi sul file». I comandi /explain /fix /refactor /doc /test /review /optimize /file lavorano sulla selezione.")
                .size(11)
                .color(c.text_dim),
        );
    }
    for message in &ai.history {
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
                container(text(shown).size(12).color(c.text))
                    .padding(8)
                    .width(Length::Fill)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(Color::from_rgba8(
                            0x30, 0x8c, 0xc6, 0.18,
                        ))),
                        border: Border {
                            radius: 6.0.into(),
                            ..Default::default()
                        },
                        ..Default::default()
                    })
                    .into()
            }
            Role::Assistant => container(
                markdown::view(message.items.iter(), {
                    let mut settings = markdown::Settings::with_text_size(12, theme.clone());
                    settings.code_size = 12.0.into();
                    settings.h1_size = 17.0.into();
                    settings.h2_size = 15.0.into();
                    settings.h3_size = 13.0.into();
                    settings
                })
                .map(|url| Msg::Ai(Edit::Link(url))),
            )
            .padding(8)
            .width(Length::Fill)
            .style(move |_| container::Style {
                background: Some(Background::Color(c.panel_alt)),
                border: Border {
                    radius: 6.0.into(),
                    color: c.border,
                    width: 1.0,
                },
                ..Default::default()
            })
            .into(),
            Role::System => text(message.content.clone())
                .size(11)
                .color(Color::from_rgb8(0xe0, 0xa8, 0x00))
                .into(),
        };
        chat = chat.push(bubble);
    }
    body = body.push(
        container(scrollable(chat).anchor_bottom().height(Length::Fill))
            .height(Length::FillPortion(5))
            .style(move |_| container::Style {
                border: Border {
                    color: c.border,
                    width: 1.0,
                    radius: 3.0.into(),
                },
                ..Default::default()
            }),
    );
    if !ai.thoughts.is_empty() {
        body = body.push(small(
            if ai.thoughts_open {
                "▼ Pensieri"
            } else {
                "▶ Pensieri"
            },
            Some(Msg::Ai(Edit::ThoughtsToggle)),
        ));
        if ai.thoughts_open {
            body =
                body.push(
                    container(
                        scrollable(text(ai.thoughts.clone()).size(11).color(c.text_dim).font(
                            Font {
                                style: iced::font::Style::Italic,
                                ..Font::DEFAULT
                            },
                        ))
                        .anchor_bottom(),
                    )
                    .height(Length::FillPortion(2))
                    .padding(4),
                );
        }
    }
    let input = text_editor(&ai.input)
        .id(INPUT_ID)
        .placeholder(
            "Scrivi un messaggio…  (/explain /fix /refactor /file)  Ctrl+Enter per inviare",
        )
        .on_action(|action| Msg::Ai(Edit::Input(action)))
        .key_binding(|press| {
            let enter = matches!(press.key, keyboard::Key::Named(Named::Enter));
            if enter && press.modifiers.command() {
                return Some(text_editor::Binding::Custom(Msg::Ai(Edit::Send)));
            }
            text_editor::Binding::from_key_press(press)
        })
        .size(12)
        .height(Length::Fixed(90.0));
    body = body.push(input);
    let mut attach_row = row![
        small("+ Contesto", Some(Msg::Ai(Edit::AddContext))),
        small("Allega file…", Some(Msg::Ai(Edit::Attach))),
    ]
    .spacing(4)
    .align_y(iced::Alignment::Center);
    if !ai.pending_images.is_empty() {
        attach_row = attach_row
            .push(
                text(format!("{} immagini in coda", ai.pending_images.len()))
                    .size(11)
                    .color(c.text_dim),
            )
            .push(small("✕", Some(Msg::Ai(Edit::ClearImages))));
    }
    attach_row = attach_row
        .push(Space::new().width(Length::Fill))
        .push(text(token_estimate(ai)).size(11).color(c.text_dim));
    body = body.push(attach_row);
    let has_answer = !running && last_response(ai).is_some();
    let answer = |edit: Edit| has_answer.then_some(Msg::Ai(edit));
    body = body.push(
        row![
            small("⬇ Al file", answer(Edit::ToFile)),
            small("↔ Diff", answer(Edit::Diff)),
            small("Nuovo tab", answer(Edit::NewTab)),
            small("Copia", answer(Edit::Copy)),
        ]
        .spacing(4),
    );
    let send_button = if running {
        small("⏹ Ferma", Some(Msg::Ai(Edit::Stop)))
    } else {
        small("▶ Invia", Some(Msg::Ai(Edit::Send)))
    };
    body = body.push(
        row![
            small(
                "↻ Rigenera",
                (!running && !ai.history.is_empty()).then_some(Msg::Ai(Edit::Regenerate))
            ),
            small("Pulisci chat", Some(Msg::Ai(Edit::Clear))),
            Space::new().width(Length::Fill),
            send_button,
        ]
        .spacing(4),
    );
    body = body.push(text(ai.status.clone()).size(11).color(c.text_dim));
    container(body).padding(6).height(Length::Fill).into()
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
}
