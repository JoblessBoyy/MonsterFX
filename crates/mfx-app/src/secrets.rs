//! API keys live in the operating system's credential store (Credential Manager on Windows).
//! There is deliberately no file or database fallback: if the store is unavailable, saving fails.
use anyhow::{anyhow, Result};
use parking_lot::Mutex;
use std::collections::HashMap;

pub trait Secrets: Send + Sync {
    fn set(&self, id: &str, key: &str) -> Result<()>;
    fn get(&self, id: &str) -> Result<Option<String>>;
    fn remove(&self, id: &str) -> Result<()>;
    /// Where keys are kept, for the settings page.
    fn place(&self) -> &'static str;
}

pub struct System;
const SERVICE: &str = "MonsterFX AI connection";
fn entry(id: &str) -> Result<keyring::Entry> {
    keyring::Entry::new(SERVICE, id).map_err(|e| anyhow!("the system credential store is not available: {e}"))
}
impl Secrets for System {
    fn set(&self, id: &str, key: &str) -> Result<()> {
        entry(id)?.set_password(key).map_err(|e| anyhow!("the key could not be saved in the system credential store: {e}"))
    }
    fn get(&self, id: &str) -> Result<Option<String>> {
        match entry(id)?.get_password() {
            Ok(k) => Ok(Some(k)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(anyhow!("the key could not be read from the system credential store: {e}")),
        }
    }
    fn remove(&self, id: &str) -> Result<()> {
        match entry(id)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(anyhow!("the key could not be removed: {e}")),
        }
    }
    fn place(&self) -> &'static str {
        if cfg!(windows) { "Windows Credential Manager" } else { "system credential store" }
    }
}

/// Keeps keys for the life of the process only. Used by tests and the development server.
#[derive(Default)]
pub struct Memory(Mutex<HashMap<String, String>>);
impl Secrets for Memory {
    fn set(&self, id: &str, key: &str) -> Result<()> {
        self.0.lock().insert(id.into(), key.into());
        Ok(())
    }
    fn get(&self, id: &str) -> Result<Option<String>> {
        Ok(self.0.lock().get(id).cloned())
    }
    fn remove(&self, id: &str) -> Result<()> {
        self.0.lock().remove(id);
        Ok(())
    }
    fn place(&self) -> &'static str {
        "memory only (development)"
    }
}

/// Remove anything that looks like a credential from text that may be logged or shown.
pub fn redact(text: &str, known: Option<&str>) -> String {
    let mut s = text.to_string();
    if let Some(k) = known.filter(|k| k.len() >= 4) {
        s = s.replace(k, "[key removed]");
    }
    let mut out = String::with_capacity(s.len());
    let is_tok = |c: char| c.is_ascii_alphanumeric() || "-_.~+/=".contains(c);
    let mut rest = s.as_str();
    let mut after_scheme = false;
    while !rest.is_empty() {
        let n = rest.find(|c: char| !is_tok(c)).unwrap_or(rest.len());
        if n == 0 {
            let c = rest.chars().next().unwrap();
            out.push(c);
            if !c.is_whitespace() && c != ':' && c != '"' {
                after_scheme = false;
            }
            rest = &rest[c.len_utf8()..];
            continue;
        }
        let w = &rest[..n];
        let low = w.to_ascii_lowercase();
        let prefixed = ["sk-", "sk_", "gsk_", "xai-", "aiza", "fw_", "hf_", "key-", "pk-", "rk-"].iter().any(|p| low.starts_with(p)) && w.len() >= 12;
        if after_scheme && matches!(low.as_str(), "bearer" | "basic" | "token") {
            // "Authorization: Bearer <key>": the key is still to come.
            out.push_str(w);
        } else if prefixed || after_scheme && w.len() >= 6 {
            out.push_str("[key removed]");
            after_scheme = false;
        } else {
            out.push_str(w);
            after_scheme = matches!(low.as_str(), "bearer" | "x-api-key" | "x-goog-api-key" | "api-key" | "authorization" | "api_key" | "apikey" | "key=");
        }
        rest = &rest[n..];
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn redaction() {
        let k = "zq9-secret-value";
        for t in [format!("failed with {k}."), "Authorization: Bearer abcdef123456".into(), "{\"x-api-key\":\"abcdef123\"}".into(), "bad key sk-ant-abc123DEF456ghi".into(), "gsk_ABCDEFGHIJKLMNOP".into()] {
            let r = redact(&t, Some(k));
            assert!(r.contains("[key removed]"), "{r}");
            assert!(!r.contains("abcdef") && !r.contains("secret") && !r.contains("abc123") && !r.contains("GHIJ"), "{r}");
        }
        assert_eq!(redact("HTTP 401 from api.example.com", None), "HTTP 401 from api.example.com");
    }
}
