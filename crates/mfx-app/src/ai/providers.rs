//! The provider catalogue and per-connection settings.
use anyhow::{bail, ensure, Result};
use serde::{Deserialize, Serialize};
use std::net::IpAddr;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Protocol {
    Openai,
    Anthropic,
    Gemini,
}

#[derive(Serialize, Clone, Debug)]
pub struct Provider {
    pub id: &'static str,
    pub name: &'static str,
    pub protocol: Protocol,
    pub base_url: &'static str,
    /// The service forwards requests to models from other companies.
    pub router: bool,
    pub local: bool,
    pub needs_key: bool,
    /// Where a person creates a key.
    pub key_url: &'static str,
    pub note: &'static str,
    /// Routing names offered in addition to discovered models.
    pub routes: &'static [&'static str],
}
const fn p(id: &'static str, name: &'static str, protocol: Protocol, base_url: &'static str, key_url: &'static str) -> Provider {
    Provider { id, name, protocol, base_url, router: false, local: false, needs_key: true, key_url, note: "", routes: &[] }
}
use Protocol::*;
pub const PROVIDERS: &[Provider] = &[
    Provider { router: true, local: true, routes: &["auto", "auto:fast", "auto:smart"], note: "Runs on your own computer or server and routes each request to a free model. MonsterFX shows which one answered when the server reports it.", ..p("freellmapi", "FreeLLMAPI", Openai, "http://localhost:3001/v1", "") },
    p("openai", "OpenAI", Openai, "https://api.openai.com/v1", "https://platform.openai.com/api-keys"),
    p("anthropic", "Anthropic Claude", Anthropic, "https://api.anthropic.com/v1", "https://console.anthropic.com/settings/keys"),
    p("gemini", "Google Gemini", Gemini, "https://generativelanguage.googleapis.com/v1beta", "https://aistudio.google.com/apikey"),
    Provider { router: true, routes: &["openrouter/auto"], ..p("openrouter", "OpenRouter", Openai, "https://openrouter.ai/api/v1", "https://openrouter.ai/keys") },
    p("groq", "Groq", Openai, "https://api.groq.com/openai/v1", "https://console.groq.com/keys"),
    p("together", "Together AI", Openai, "https://api.together.xyz/v1", "https://api.together.ai/settings/api-keys"),
    p("fireworks", "Fireworks AI", Openai, "https://api.fireworks.ai/inference/v1", "https://fireworks.ai/account/api-keys"),
    p("mistral", "Mistral", Openai, "https://api.mistral.ai/v1", "https://console.mistral.ai/api-keys"),
    p("deepseek", "DeepSeek", Openai, "https://api.deepseek.com/v1", "https://platform.deepseek.com/api_keys"),
    p("cohere", "Cohere", Openai, "https://api.cohere.ai/compatibility/v1", "https://dashboard.cohere.com/api-keys"),
    p("xai", "xAI", Openai, "https://api.x.ai/v1", "https://console.x.ai"),
    Provider { local: true, needs_key: false, note: "Start Ollama first and pull a model that supports tools.", ..p("ollama", "Ollama", Openai, "http://localhost:11434/v1", "") },
    Provider { local: true, needs_key: false, note: "In LM Studio, load a model and start the local server.", ..p("lmstudio", "LM Studio", Openai, "http://localhost:1234/v1", "") },
    Provider { needs_key: false, note: "Any service that offers /chat/completions.", ..p("custom_openai", "Custom (OpenAI compatible)", Openai, "", "") },
    Provider { needs_key: false, note: "Any service that offers /messages.", ..p("custom_anthropic", "Custom (Anthropic compatible)", Anthropic, "", "") },
];
pub fn provider(id: &str) -> Option<&'static Provider> {
    PROVIDERS.iter().find(|p| p.id == id)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Tri {
    #[default]
    Auto,
    On,
    Off,
}

/// Saved in the settings database. The key itself is never part of this.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Conn {
    pub id: String,
    pub name: String,
    pub provider: String,
    pub base_url: String,
    /// default | bearer | none | header
    pub auth: String,
    pub header: String,
    /// Default model for this connection.
    pub model: String,
    pub timeout: u64,
    pub retries: u32,
    pub max_tokens: u32,
    /// Only sent when set; some models refuse it.
    pub temperature: Option<f64>,
    pub stream: bool,
    pub tools: Tri,
    pub vision: Tri,
    /// The user accepted sending requests to this address without encryption.
    pub allow_http: bool,
    pub models: Vec<Model>,
    /// What the last connection test measured.
    pub checked: Option<Checked>,
    pub enabled: bool,
}
impl Default for Conn {
    fn default() -> Self {
        Conn { id: String::new(), name: String::new(), provider: "custom_openai".into(), base_url: String::new(), auth: "default".into(), header: String::new(), model: String::new(), timeout: 120, retries: 2, max_tokens: 4096, temperature: None, stream: true, tools: Tri::Auto, vision: Tri::Auto, allow_http: false, models: vec![], checked: None, enabled: true }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct Model {
    pub id: String,
    pub name: String,
    pub context: Option<u64>,
    /// Reported by the provider; None when it does not say.
    pub tools: Option<bool>,
    pub vision: Option<bool>,
    pub owner: Option<String>,
    /// A routing name rather than a model.
    pub route: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
#[serde(default)]
pub struct Checked {
    pub at: i64,
    pub ok: bool,
    pub model: String,
    pub stream: Option<bool>,
    pub tools: Option<bool>,
    pub vision: Option<bool>,
    pub json: Option<bool>,
}
impl Conn {
    pub fn info(&self) -> &'static Provider {
        provider(&self.provider).unwrap_or(provider("custom_openai").unwrap())
    }
    pub fn protocol(&self) -> Protocol {
        self.info().protocol
    }
    pub fn check(&self) -> Result<()> {
        ensure!(provider(&self.provider).is_some(), "unknown provider '{}'", self.provider);
        ensure!(!self.name.trim().is_empty(), "give the connection a name");
        ensure!(["default", "bearer", "none", "header"].contains(&self.auth.as_str()), "unknown sign-in method");
        if self.auth == "header" {
            ensure!(!self.header.is_empty() && self.header.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'), "the header name is not valid");
        }
        self.url("").map(|_| ())
    }
    /// Endpoint URL, refusing addresses that would send a key without encryption.
    pub fn url(&self, path: &str) -> Result<reqwest::Url> {
        let b = self.base_url.trim().trim_end_matches('/');
        ensure!(!b.is_empty(), "enter the address of the service");
        let u: reqwest::Url = match format!("{b}{path}").parse() {
            Ok(u) => u,
            Err(e) => bail!("the address is not valid: {e}"),
        };
        ensure!(u.username().is_empty() && u.password().is_none(), "put the key in the key field, not in the address");
        match u.scheme() {
            "https" => {}
            "http" => ensure!(is_private(&u) || self.allow_http, "this address does not use HTTPS, so your key and project details could be read on the way. Use https:// or allow it for this connection."),
            s => bail!("addresses must start with https:// or http://, not {s}://"),
        }
        Ok(u)
    }
    pub fn known_model(&self, id: &str) -> Option<&Model> {
        self.models.iter().find(|m| m.id == id)
    }
    /// Whether to offer tools to this model: the user's choice, then what a test measured, then
    /// what the provider reports. Unknown counts as yes; a refusal switches to structured replies.
    pub fn use_tools(&self, model: &str) -> bool {
        match self.tools {
            Tri::On => true,
            Tri::Off => false,
            Tri::Auto => self.checked.as_ref().filter(|c| c.model == model).and_then(|c| c.tools).or(self.known_model(model).and_then(|m| m.tools)).unwrap_or(true),
        }
    }
    pub fn use_vision(&self, model: &str) -> bool {
        match self.vision {
            Tri::On => true,
            Tri::Off => false,
            Tri::Auto => self.checked.as_ref().filter(|c| c.model == model).and_then(|c| c.vision).or(self.known_model(model).and_then(|m| m.vision)).unwrap_or(false),
        }
    }
}
/// This computer or the local network.
pub fn is_private(u: &reqwest::Url) -> bool {
    let h = u.host_str().unwrap_or("").trim_start_matches('[').trim_end_matches(']');
    if h == "localhost" || h.ends_with(".localhost") {
        return true;
    }
    match h.parse::<IpAddr>() {
        Ok(IpAddr::V4(a)) => a.is_loopback() || a.is_private() || a.is_link_local(),
        Ok(IpAddr::V6(a)) => a.is_loopback() || (a.segments()[0] & 0xfe00) == 0xfc00,
        _ => h.ends_with(".local"),
    }
}

/// Which model answered, as reported. Nothing here is guessed.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Identity {
    pub connection: String,
    pub endpoint: String,
    /// What the user picked.
    pub selected: String,
    /// What was sent in the request.
    pub requested: String,
    pub actual_model: Option<String>,
    pub actual_provider: Option<String>,
    /// Where the two values above came from.
    pub source: Option<String>,
}
pub fn is_route(m: &str) -> bool {
    m == "auto" || m.starts_with("auto:") || m == "openrouter/auto" || m == "default" || m.is_empty()
}
impl Identity {
    pub fn fill(&mut self, routed: Option<&str>, body_model: Option<&str>, body_provider: Option<&str>) {
        if let Some(r) = routed.map(str::trim).filter(|r| !r.is_empty() && !is_route(r)) {
            self.source = Some("X-Routed-Via header".into());
            match r.split_once('/') {
                Some((p, m)) if !m.is_empty() => {
                    self.actual_provider = Some(p.trim().into());
                    self.actual_model = Some(m.trim().into());
                }
                // A single word does not say whether it names a model or a company.
                _ => self.actual_provider = Some(r.into()),
            }
        }
        if self.actual_model.is_none() {
            if let Some(m) = body_model.map(str::trim).filter(|m| !is_route(m)) {
                self.actual_model = Some(m.into());
                self.source.get_or_insert("response body".into());
            }
        }
        if self.actual_provider.is_none() {
            self.actual_provider = body_provider.map(str::trim).filter(|p| !p.is_empty()).map(Into::into);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn plain_http_is_only_for_private_addresses() {
        let c = |u: &str, a| Conn { base_url: u.into(), allow_http: a, ..Default::default() }.url("/models").is_ok();
        assert!(c("http://localhost:3001/v1", false) && c("http://127.0.0.1:1/v1/", false) && c("http://192.168.1.4:8080", false) && c("http://[::1]:80", false) && c("https://x.example/v1", false));
        assert!(!c("http://api.example.com/v1", false) && c("http://api.example.com/v1", true));
        assert!(!c("ftp://localhost", true) && !c("", true) && !c("https://user:pw@x.example", true) && !c("http://localhost.evil.example", false));
    }
    #[test]
    fn identity_is_reported_not_guessed() {
        let f = |r, b, p| { let mut i = Identity { selected: "auto".into(), ..Default::default() }; i.fill(r, b, p); (i.actual_provider, i.actual_model) };
        let s = |x: &str| Some(x.to_string());
        assert_eq!(f(Some("groq/llama-3.3-70b"), Some("auto"), None), (s("groq"), s("llama-3.3-70b")));
        assert_eq!(f(Some("groq/openai/gpt-oss-120b"), None, None), (s("groq"), s("openai/gpt-oss-120b")));
        assert_eq!(f(None, Some("auto:fast"), None), (None, None));
        assert_eq!(f(None, Some("m-1"), Some("Acme")), (s("Acme"), s("m-1")));
        assert_eq!(f(Some("cerebras"), Some("auto"), None), (s("cerebras"), None));
    }
}
