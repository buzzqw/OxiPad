//! Aiuti del dialogo «Impostazioni AI»: servizi preimpostati, controllo
//! dei campi ed elenco dei modelli offerti dall'endpoint.
//!
//! Il percorso «legacy» del plugin AI usa un endpoint completo
//! OpenAI-compatibile (`…/chat/completions`) oppure Ollama nativo
//! (`…/api/generate`): i preset compilano endpoint e modello suggerito,
//! la validazione spiega cosa manca prima di salvare.

use std::time::Duration;

/// Servizio con endpoint noto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Preset {
    pub name: &'static str,
    pub endpoint: &'static str,
    /// Modello suggerito (modificabile; «Elenca modelli» mostra gli altri).
    pub model: &'static str,
    /// Dove si ottiene la chiave; vuoto = servizio locale senza chiave.
    pub key_url: &'static str,
}

/// Nome del preset «Personalizzato» (endpoint non riconosciuto).
pub(crate) const CUSTOM: &str = "Personalizzato";

pub(crate) const PRESETS: &[Preset] = &[
    Preset {
        name: "OpenAI",
        endpoint: "https://api.openai.com/v1/chat/completions",
        model: "gpt-4o-mini",
        key_url: "https://platform.openai.com/api-keys",
    },
    Preset {
        name: "DeepSeek",
        endpoint: "https://api.deepseek.com/chat/completions",
        model: "deepseek-chat",
        key_url: "https://platform.deepseek.com/api_keys",
    },
    Preset {
        name: "Mistral",
        endpoint: "https://api.mistral.ai/v1/chat/completions",
        model: "mistral-small-latest",
        key_url: "https://console.mistral.ai/api-keys",
    },
    Preset {
        name: "Groq",
        endpoint: "https://api.groq.com/openai/v1/chat/completions",
        model: "llama-3.1-8b-instant",
        key_url: "https://console.groq.com/keys",
    },
    Preset {
        name: "OpenRouter",
        endpoint: "https://openrouter.ai/api/v1/chat/completions",
        model: "openai/gpt-4o-mini",
        key_url: "https://openrouter.ai/keys",
    },
    Preset {
        name: "Ollama (locale)",
        endpoint: "http://localhost:11434/v1/chat/completions",
        model: "llama3.2",
        key_url: "",
    },
    Preset {
        name: "LM Studio (locale)",
        endpoint: "http://localhost:1234/v1/chat/completions",
        model: "",
        key_url: "",
    },
    Preset {
        name: "llama.cpp server (locale)",
        endpoint: "http://localhost:8080/v1/chat/completions",
        model: "",
        key_url: "",
    },
];

/// Endpoint effettivo: vuoto = OpenAI (default del plugin).
pub(crate) fn effective_endpoint(endpoint: &str) -> &str {
    let endpoint = endpoint.trim();
    if endpoint.is_empty() {
        PRESETS[0].endpoint
    } else {
        endpoint
    }
}

/// Preset che corrisponde all'endpoint (senza `/` finale), se c'è.
pub(crate) fn preset_for(endpoint: &str) -> Option<&'static Preset> {
    let endpoint = effective_endpoint(endpoint).trim_end_matches('/');
    PRESETS.iter().find(|preset| preset.endpoint == endpoint)
}

pub(crate) fn preset_named(name: &str) -> Option<&'static Preset> {
    PRESETS.iter().find(|preset| preset.name == name)
}

/// Nomi per la scelta del servizio, «Personalizzato» in coda.
pub(crate) fn preset_names() -> Vec<String> {
    PRESETS
        .iter()
        .map(|preset| preset.name.to_string())
        .chain(std::iter::once(CUSTOM.to_string()))
        .collect()
}

pub(crate) fn is_local(endpoint: &str) -> bool {
    let endpoint = effective_endpoint(endpoint);
    let Some((_, rest)) = endpoint.split_once("://") else {
        return false;
    };
    // Solo l'host dell'URL: la sottostringa «://localhost» in una query o
    // in un percorso non rende locale un endpoint remoto.
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let authority = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host);
    if let Some(rest) = authority.strip_prefix('[') {
        let Some((host, after)) = rest.split_once(']') else {
            return false;
        };
        return (after.is_empty() || after.starts_with(':')) && host.eq_ignore_ascii_case("::1");
    }
    let host = authority
        .rsplit_once(':')
        .map_or(authority, |(host, _)| host);
    matches!(
        host.to_ascii_lowercase().as_str(),
        "localhost" | "127.0.0.1" | "0.0.0.0"
    )
}

/// Problemi dei campi, in ordine di importanza (vuoto = tutto a posto).
pub(crate) fn problems(endpoint: &str, model: &str, has_key: bool) -> Vec<String> {
    let mut out = Vec::new();
    let effective = effective_endpoint(endpoint);
    if !(effective.starts_with("http://") || effective.starts_with("https://")) {
        out.push("L'endpoint deve iniziare con http:// o https://".to_string());
        return out;
    }
    let path = effective.trim_end_matches('/');
    if !(path.ends_with("/chat/completions") || path.ends_with("/api/generate")) {
        out.push(
            "L'endpoint di solito termina con /chat/completions (servizi compatibili OpenAI) \
             o /api/generate (Ollama nativo)"
                .to_string(),
        );
    }
    if effective.starts_with("http://") && !is_local(effective) {
        out.push("Endpoint remoto senza https: la chiave viaggerebbe in chiaro".to_string());
    }
    if !has_key && !is_local(effective) {
        out.push("Manca la chiave API: i servizi remoti la richiedono".to_string());
    }
    if model.trim().is_empty() && preset_for(endpoint).is_none_or(|p| !p.model.is_empty()) {
        out.push(
            "Modello vuoto: si userà gpt-4o-mini, che altri servizi possono non avere".to_string(),
        );
    }
    out
}

/// URL dell'elenco modelli ricavato dall'endpoint di chat.
pub(crate) fn models_url(endpoint: &str) -> Option<String> {
    let effective = effective_endpoint(endpoint).trim_end_matches('/');
    if let Some(base) = effective.strip_suffix("/chat/completions") {
        return Some(format!("{base}/models"));
    }
    effective
        .strip_suffix("/api/generate")
        .map(|base| format!("{base}/api/tags"))
}

/// Nomi dei modelli da una risposta `/models` (OpenAI: `data[].id`) o
/// `/api/tags` (Ollama: `models[].name`), ordinati e senza doppioni.
pub(crate) fn parse_models(body: &str) -> Result<Vec<String>, String> {
    let value: serde_json::Value =
        serde_json::from_str(body).map_err(|error| format!("risposta non JSON: {error}"))?;
    let pick = |list: &str, field: &str| -> Option<Vec<String>> {
        value.get(list)?.as_array().map(|items| {
            items
                .iter()
                .filter_map(|item| item.get(field)?.as_str().map(str::to_string))
                .collect()
        })
    };
    let mut models = pick("data", "id")
        .or_else(|| pick("models", "name"))
        .ok_or_else(|| "risposta senza elenco di modelli".to_string())?;
    models.sort();
    models.dedup();
    Ok(models)
}

/// Interroga l'endpoint (bloccante: da `spawn_blocking`).
pub(crate) fn fetch_models(endpoint: &str, key: &str) -> Result<Vec<String>, String> {
    let url = models_url(endpoint).ok_or_else(|| {
        "endpoint non riconosciuto: serve …/chat/completions o …/api/generate".to_string()
    })?;
    let auth = format!("Bearer {}", key.trim());
    let headers: Vec<(&str, &str)> = if key.trim().is_empty() {
        Vec::new()
    } else {
        vec![("Authorization", auth.as_str())]
    };
    let response = oxi_http::get_with_headers(&url, &headers, Duration::from_secs(15))
        .map_err(|error| error.to_string())?;
    parse_models(&response.body)
}

/// Variabili d'ambiente che scavalcano i campi del dialogo.
pub(crate) fn env_overrides() -> Vec<&'static str> {
    ["OXIPAD_AI_ENDPOINT", "OXIPAD_AI_MODEL", "OXIPAD_AI_KEY"]
        .into_iter()
        .filter(|name| std::env::var(name).is_ok_and(|value| !value.trim().is_empty()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_round_trip_and_custom_endpoint() {
        for preset in PRESETS {
            assert_eq!(preset_for(preset.endpoint), Some(preset));
            assert!(
                problems(preset.endpoint, preset.model, true).is_empty(),
                "{}",
                preset.name
            );
        }
        assert_eq!(preset_for("").map(|p| p.name), Some("OpenAI"));
        assert!(preset_for("https://example.com/v1/chat/completions").is_none());
        assert_eq!(preset_names().last().map(String::as_str), Some(CUSTOM));
    }

    #[test]
    fn problems_explain_what_is_missing() {
        assert!(problems("ftp://x", "m", true)[0].contains("http"));
        assert!(
            problems(
                "https://api.openai.com/v1/chat/completions",
                "gpt-4o-mini",
                false
            )
            .iter()
            .any(|p| p.contains("chiave"))
        );
        // Locale: nessuna chiave richiesta.
        assert!(
            problems(
                "http://localhost:11434/v1/chat/completions",
                "llama3.2",
                false
            )
            .is_empty()
        );
        assert!(
            problems("http://example.com/v1/chat/completions", "m", true)
                .iter()
                .any(|p| p.contains("https"))
        );
        // «localhost» in query o in un host più lungo non è un server locale.
        assert!(!is_local("http://localhost.evil.test/v1/chat/completions"));
        assert!(!is_local(
            "http://example.com/v1/chat/completions?next=://localhost"
        ));
        assert!(is_local("http://[::1]:8080/v1/chat/completions"));
        assert!(is_local("http://user@127.0.0.1:1234/v1/chat/completions"));
        assert!(
            problems("https://example.com/v1", "m", true)
                .iter()
                .any(|p| p.contains("/chat/completions"))
        );
    }

    #[test]
    fn models_url_and_parsing() {
        assert_eq!(
            models_url("").as_deref(),
            Some("https://api.openai.com/v1/models")
        );
        assert_eq!(
            models_url("http://localhost:11434/api/generate").as_deref(),
            Some("http://localhost:11434/api/tags")
        );
        assert!(models_url("https://example.com/v1").is_none());
        assert_eq!(
            parse_models(r#"{"data":[{"id":"b"},{"id":"a"},{"id":"a"}]}"#).unwrap(),
            vec!["a", "b"]
        );
        assert_eq!(
            parse_models(r#"{"models":[{"name":"llama3.2:latest"}]}"#).unwrap(),
            vec!["llama3.2:latest"]
        );
        assert!(parse_models("{}").is_err());
        assert!(parse_models("<html>").is_err());
    }
}
