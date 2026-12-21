//! Provider AI condivisi tra pannello AI del desktop e builtin
//! `oxipad.ai` (ed `ai_chat` dei plugin WASM): builder delle
//! richieste per Anthropic/OpenAI/Gemini/DeepSeek/Ollama/llama.cpp,
//! trasporto in streaming con parser SSE/NDJSON, chat sincrona
//! non-streaming e parsing delle risposte intere.
//!
//! Qui vivono solo dati puri e I/O HTTP (`oxi-http`): impostazioni,
//! segreti e threading restano dei chiamanti.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

pub const ANTHROPIC_VERSION: &str = "2026-10-21";

const FALLBACK_MODELS: [&str; 5] = [
    "claude-fable-5-2",
    "claude-fable-5-1",
    "claude-opus-5-5",
    "claude-opus-5",
    "claude-sonnet-5-5",
];

/// Ogni quanto il trasporto consegna il testo accumulato.
const FLUSH: Duration = Duration::from_millis(40);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    User,
    Assistant,
    System,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ImagePart {
    pub media_type: String,
    pub data: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChatMessage {
    pub role: Role,
    pub content: String,
    pub images: Vec<ImagePart>,
}

impl ChatMessage {
    pub fn user(content: impl Into<String>) -> Self {
        Self {
            role: Role::User,
            content: content.into(),
            images: Vec::new(),
        }
    }
}

/// Richiesta già risolta (provider, modello, chiave, system): il
/// chiamante materializza impostazioni e segreti, qui arriva tutto
/// pronto. `provider` è uno degli id noti (`anthropic`, `openai`,
/// `gemini`, `deepseek`, `ollama`, `llamacpp`).
#[derive(Debug, Clone, PartialEq)]
pub struct ChatRequest {
    pub provider: String,
    pub base_url: String,
    pub model: String,
    pub api_key: String,
    pub system: String,
    pub max_tokens: u32,
    pub thinking: bool,
    /// Disattiva la verifica del certificato TLS (solo se scelto dall'utente).
    pub insecure_tls: bool,
    pub messages: Vec<ChatMessage>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum StreamEvent {
    Text(String),
    Think(String),
    Usage(u64, u64),
    Speed(f64),
    Note(String),
}

/// Richiesta pronta per `oxi-http`: URL, header, body JSON e se le
/// righe sono SSE (`data:`) o NDJSON grezze.
#[derive(Debug, Clone)]
pub struct BuiltRequest {
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Value,
    pub sse: bool,
}

fn default_model(provider: &str) -> Option<&'static str> {
    Some(match provider {
        "anthropic" => "claude-opus-5-5",
        "openai" => "gpt-5",
        "gemini" => "gemini-2.5-flash",
        "deepseek" => "deepseek-v4-pro",
        "ollama" => "llama3.2",
        "llamacpp" => "llama-3.2",
        _ => return None,
    })
}

fn need_key(name: &str, key: &str, streaming: bool) -> Result<(), String> {
    if !streaming && key.trim().is_empty() {
        Err(format!(
            "chiave API mancante per {name}: impostala nel pannello AI (⚙)"
        ))
    } else {
        Ok(())
    }
}

fn text_with_images(message: &ChatMessage, anthropic: bool) -> Value {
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

/// Costruisce URL/header/body per il provider. `streaming` commuta
/// solo i campi di streaming (flag `stream`, suffisso Gemini,
/// `stream_options` OpenAI, ripiego Anthropic): il resto è identico
/// tra pannello e builtin. Senza chiave, i provider remoti rifiutano
/// solo in non-streaming (lo streaming del pannello la valida prima).
pub fn build_request(request: &ChatRequest, streaming: bool) -> Result<BuiltRequest, String> {
    let model = if request.model.trim().is_empty() {
        default_model(&request.provider)
            .unwrap_or_default()
            .to_string()
    } else {
        request.model.clone()
    };
    let key = request.api_key.trim();
    let base = request.base_url.trim_end_matches('/');
    let plain_messages = || -> Vec<Value> {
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
        messages
    };
    let built = match request.provider.as_str() {
        "anthropic" => {
            need_key("Anthropic", key, streaming)?;
            let messages: Vec<Value> = request
                .messages
                .iter()
                .map(|m| json!({"role": role_name(m.role), "content": text_with_images(m, true)}))
                .collect();
            let mut body = json!({
                "model": model,
                "max_tokens": request.max_tokens,
                "stream": streaming,
                "messages": messages,
            });
            if !request.system.is_empty() {
                body["system"] = Value::String(request.system.clone());
            }
            if request.thinking {
                body["thinking"] = json!({"type": "adaptive", "display": "summarized"});
            }
            let mut headers = vec![
                ("x-api-key".to_string(), key.to_string()),
                (
                    "anthropic-version".to_string(),
                    ANTHROPIC_VERSION.to_string(),
                ),
            ];
            if streaming && FALLBACK_MODELS.contains(&model.as_str()) {
                body["fallbacks"] = Value::String("default".into());
                headers.push((
                    "anthropic-beta".to_string(),
                    "server-side-fallback-2026-07-01".to_string(),
                ));
            }
            let base = if base.is_empty() {
                "https://api.anthropic.com"
            } else {
                base
            };
            BuiltRequest {
                url: format!("{base}/v1/messages"),
                headers,
                body,
                sse: true,
            }
        }
        "gemini" => {
            need_key("Gemini", key, streaming)?;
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
            let base = if base.is_empty() {
                "https://generativelanguage.googleapis.com"
            } else {
                base
            };
            let suffix = if streaming {
                ":streamGenerateContent?alt=sse"
            } else {
                ":generateContent"
            };
            BuiltRequest {
                url: format!("{base}/v1beta/models/{model}{suffix}"),
                headers: vec![("x-goog-api-key".to_string(), key.to_string())],
                body,
                sse: true,
            }
        }
        "ollama" => {
            let base = if base.is_empty() {
                "http://localhost:11434"
            } else {
                base
            };
            BuiltRequest {
                url: format!("{base}/api/chat"),
                headers: Vec::new(),
                body: json!({"model": model, "messages": plain_messages(), "stream": streaming}),
                sse: false,
            }
        }
        "openai" | "deepseek" | "llamacpp" => {
            let pid = request.provider.as_str();
            if pid != "llamacpp" {
                need_key(
                    if pid == "openai" {
                        "OpenAI"
                    } else {
                        "DeepSeek"
                    },
                    key,
                    streaming,
                )?;
            }
            let mut body = json!({
                "model": model,
                "messages": plain_messages(),
            });
            if streaming {
                body["stream"] = json!(true);
            }
            let url = match pid {
                "openai" => {
                    body["max_completion_tokens"] = json!(request.max_tokens);
                    if streaming {
                        body["stream_options"] = json!({"include_usage": true});
                    }
                    let base = if base.is_empty() {
                        "https://api.openai.com"
                    } else {
                        base
                    };
                    format!("{base}/v1/chat/completions")
                }
                "deepseek" => {
                    body["max_tokens"] = json!(request.max_tokens);
                    let base = if base.is_empty() {
                        "https://api.deepseek.com"
                    } else {
                        base
                    };
                    format!("{base}/chat/completions")
                }
                _ => {
                    let base = if base.is_empty() {
                        "http://localhost:8080"
                    } else {
                        base
                    };
                    format!("{base}/v1/chat/completions")
                }
            };
            let headers = if key.is_empty() {
                Vec::new()
            } else {
                vec![("Authorization".to_string(), format!("Bearer {key}"))]
            };
            BuiltRequest {
                url,
                headers,
                body,
                sse: true,
            }
        }
        other => {
            return Err(format!(
                "provider AI sconosciuto: {other} (usa anthropic, openai, gemini, deepseek, ollama, llamacpp)"
            ));
        }
    };
    Ok(built)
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

/// Esegue la richiesta in streaming; `emit` riceve testo e pensieri
/// a pezzi (al più ogni 40 ms), uso dei token e velocità.
pub fn stream(
    request: &ChatRequest,
    cancel: &AtomicBool,
    emit: impl Fn(StreamEvent),
) -> Result<(), String> {
    let built = build_request(request, true)?;
    let (url, headers, body, sse) = (built.url, built.headers, built.body, built.sse);
    let provider = request.provider.as_str();
    let mut text_buffer = String::new();
    let mut think_buffer = String::new();
    let mut last_flush = Instant::now();
    let mut error: Option<String> = None;
    let started = Instant::now();
    let mut output_chars = 0usize;
    let flush = |text: &mut String, think: &mut String, emit: &dyn Fn(StreamEvent)| {
        if !think.is_empty() {
            emit(StreamEvent::Think(std::mem::take(think)));
        }
        if !text.is_empty() {
            emit(StreamEvent::Text(std::mem::take(text)));
        }
    };
    let header_refs: Vec<(&str, &str)> = headers
        .iter()
        .map(|(name, value)| (name.as_str(), value.as_str()))
        .collect();
    let result = oxi_http::post_json_lines_tls(
        &url,
        &header_refs,
        &body.to_string(),
        Duration::from_secs(20),
        Duration::from_secs(300),
        request.insecure_tls,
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
            match provider {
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
                        emit(StreamEvent::Usage(input, 0));
                    }
                    "message_delta" => {
                        if let Some(output) = event
                            .pointer("/usage/output_tokens")
                            .and_then(Value::as_u64)
                        {
                            emit(StreamEvent::Usage(0, output));
                        }
                        match event.pointer("/delta/stop_reason").and_then(Value::as_str) {
                            Some("refusal") => emit(StreamEvent::Note(
                                "⚠ Il modello ha rifiutato la richiesta.".into(),
                            )),
                            Some("max_tokens") => emit(StreamEvent::Note(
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
                        emit(StreamEvent::Usage(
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
                        emit(StreamEvent::Usage(
                            event["prompt_eval_count"].as_u64().unwrap_or(0),
                            output,
                        ));
                        let nanos = event["eval_duration"].as_u64().unwrap_or(0);
                        if nanos > 0 {
                            emit(StreamEvent::Speed(output as f64 / (nanos as f64 / 1e9)));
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
                        emit(StreamEvent::Usage(
                            usage["prompt_tokens"].as_u64().unwrap_or(0),
                            usage["completion_tokens"].as_u64().unwrap_or(0),
                        ));
                    }
                    if let Some(speed) = event
                        .pointer("/timings/predicted_per_second")
                        .and_then(Value::as_f64)
                    {
                        emit(StreamEvent::Speed(speed));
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

/// Chat sincrona non-streaming: costruisce, invia (60 s) e parsa la
/// risposta intera. È l'ingresso del builtin e di `ai_chat` (ABI 3).
pub fn chat(request: &ChatRequest) -> Result<String, String> {
    let built = build_request(request, false)?;
    let header_refs: Vec<(&str, &str)> = built
        .headers
        .iter()
        .map(|(name, value)| (name.as_str(), value.as_str()))
        .collect();
    let response = oxi_http::post_json_tls(
        &built.url,
        &header_refs,
        &built.body.to_string(),
        Duration::from_secs(60),
        request.insecure_tls,
    )
    .map_err(friendly_error)?;
    parse_response(&request.provider, &response.body).map_err(|error| {
        let snippet: String = response.body.chars().take(300).collect();
        format!("{error} (HTTP {}, corpo: {snippet})", response.status)
    })
}

/// Estrae il testo da una risposta non-streaming del provider
/// (Anthropic/Gemini hanno parser propri; gli altri condividono la
/// forma OpenAI-compatibile, inclusi i nomi Ollama).
pub fn parse_response(provider: &str, body: &str) -> Result<String, String> {
    match provider {
        "anthropic" => parse_anthropic_response(body),
        "gemini" => parse_gemini_response(body),
        _ => parse_openai_response(body),
    }
}

fn parse_anthropic_response(body: &str) -> Result<String, String> {
    let value: Value =
        serde_json::from_str(body).map_err(|error| format!("JSON Anthropic: {error}"))?;
    if let Some(blocks) = value.get("content").and_then(Value::as_array) {
        let text: String = blocks
            .iter()
            .filter(|block| block.get("type").and_then(Value::as_str) == Some("text"))
            .filter_map(|block| block.get("text").and_then(Value::as_str))
            .collect::<Vec<_>>()
            .join("");
        if !text.is_empty() {
            return Ok(text);
        }
    }
    if let Some(error) = value.get("error") {
        return Err(format!("endpoint Anthropic: {error}"));
    }
    Err("risposta Anthropic senza blocchi di testo".into())
}

fn parse_gemini_response(body: &str) -> Result<String, String> {
    let value: Value =
        serde_json::from_str(body).map_err(|error| format!("JSON Gemini: {error}"))?;
    if let Some(parts) = value
        .get("candidates")
        .and_then(Value::as_array)
        .and_then(|candidates| candidates.first())
        .and_then(|candidate| candidate.get("content"))
        .and_then(|content| content.get("parts"))
        .and_then(Value::as_array)
    {
        let text: String = parts
            .iter()
            .filter_map(|part| part.get("text").and_then(Value::as_str))
            .collect::<Vec<_>>()
            .join("");
        if !text.is_empty() {
            return Ok(text);
        }
    }
    if let Some(error) = value.get("error") {
        return Err(format!("endpoint Gemini: {error}"));
    }
    Err("risposta Gemini senza candidates[0].content.parts".into())
}

fn parse_openai_response(body: &str) -> Result<String, String> {
    let value: Value = serde_json::from_str(body).map_err(|error| format!("JSON AI: {error}"))?;
    if let Some(content) = value
        .get("choices")
        .and_then(Value::as_array)
        .and_then(|choices| choices.first())
        .and_then(|choice| choice.get("message"))
        .and_then(|message| message.get("content"))
        .and_then(Value::as_str)
    {
        return Ok(content.to_string());
    }
    if let Some(content) = value
        .get("message")
        .and_then(|message| message.get("content"))
        .and_then(Value::as_str)
    {
        return Ok(content.to_string());
    }
    if let Some(content) = value.get("response").and_then(Value::as_str) {
        return Ok(content.to_string());
    }
    if let Some(content) = value.get("output").and_then(Value::as_str) {
        return Ok(content.to_string());
    }
    if let Some(content) = value
        .get("choices")
        .and_then(Value::as_array)
        .and_then(|choices| choices.first())
        .and_then(|choice| choice.get("text"))
        .and_then(Value::as_str)
    {
        return Ok(content.to_string());
    }
    if let Some(error) = value.get("error") {
        return Err(format!("endpoint AI: {error}"));
    }
    Err("risposta AI senza `choices[0].message.content`".into())
}

pub fn fetch_models(pid: &str, key: &str, base: &str) -> Result<Vec<String>, String> {
    fetch_models_tls(pid, key, base, false)
}

pub fn fetch_models_tls(
    pid: &str,
    key: &str,
    base: &str,
    insecure_tls: bool,
) -> Result<Vec<String>, String> {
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
    let response = oxi_http::get_with_headers_tls(&url, &header_refs, timeout, insecure_tls)
        .map_err(friendly_error)?;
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

#[cfg(test)]
mod tests {
    use super::*;

    fn request(provider: &str) -> ChatRequest {
        ChatRequest {
            provider: provider.to_string(),
            base_url: String::new(),
            model: String::new(),
            api_key: "chiave-probe".to_string(),
            system: String::new(),
            max_tokens: 4096,
            thinking: false,
            insecure_tls: false,
            messages: vec![ChatMessage::user("ciao")],
        }
    }

    #[test]
    fn builders_shape_streaming_and_not() {
        let anthropic = build_request(&request("anthropic"), false).unwrap();
        assert_eq!(anthropic.url, "https://api.anthropic.com/v1/messages");
        assert_eq!(anthropic.body["stream"], json!(false));
        assert!(anthropic.body.get("fallbacks").is_none());
        let streaming = build_request(&request("anthropic"), true).unwrap();
        assert_eq!(streaming.body["stream"], json!(true));
        let gemini = build_request(&request("gemini"), false).unwrap();
        assert!(gemini.url.ends_with(":generateContent"), "{}", gemini.url);
        let gemini_stream = build_request(&request("gemini"), true).unwrap();
        assert!(
            gemini_stream
                .url
                .ends_with(":streamGenerateContent?alt=sse"),
            "{}",
            gemini_stream.url
        );
        let ollama = build_request(&request("ollama"), false).unwrap();
        assert_eq!(ollama.url, "http://localhost:11434/api/chat");
        assert_eq!(ollama.body["stream"], json!(false));
        assert!(!ollama.sse);
    }

    #[test]
    fn unknown_provider_and_missing_key_are_errors() {
        assert!(build_request(&request("sconosciuto"), false).is_err());
        let mut no_key = request("anthropic");
        no_key.api_key.clear();
        let err = build_request(&no_key, false).unwrap_err();
        assert!(err.contains("chiave API mancante"), "{err}");
        // In streaming la chiave la valida il chiamante (pannello).
        assert!(build_request(&no_key, true).is_ok());
    }

    #[test]
    fn provider_responses_are_extracted() {
        let anthropic = r#"{"content":[{"type":"thinking","thinking":"segreto"},{"type":"text","text":"risposta "},{"type":"text","text":"finale"}]}"#;
        assert_eq!(
            parse_response("anthropic", anthropic).unwrap(),
            "risposta finale"
        );
        let gemini = r#"{"candidates":[{"content":{"parts":[{"text":"parte "},{"text":"due"}]}}]}"#;
        assert_eq!(parse_response("gemini", gemini).unwrap(), "parte due");
        let openai = r#"{"choices":[{"message":{"content":"risposta"}}]}"#;
        assert_eq!(parse_response("openai", openai).unwrap(), "risposta");
        let ollama = r#"{"message":{"content":"locale"}}"#;
        assert_eq!(parse_response("ollama", ollama).unwrap(), "locale");
    }
}
