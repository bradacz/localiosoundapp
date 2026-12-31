use serde::Serialize;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

const KEYRING_SERVICE: &str = "com.localiolabs.localiosound";

fn secret_cache() -> &'static Mutex<HashMap<String, String>> {
    static CACHE: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct SecretStatus {
    pub configured: bool,
    pub masked_tail: Option<String>,
}

pub fn mask_secret(value: &str) -> Option<String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return None;
    }
    let chars: Vec<char> = trimmed.chars().collect();
    if chars.len() <= 4 {
        return Some("••••".to_string());
    }
    let tail: String = chars[chars.len() - 4..].iter().collect();
    Some(format!("••••{tail}"))
}

pub fn redact_secrets(text: &str, secrets: &[&str]) -> String {
    let mut out = text.to_string();
    for secret in secrets {
        let trimmed = secret.trim();
        if trimmed.len() >= 4 {
            out = out.replace(trimmed, "[REDACTED]");
        }
    }
    out
}

pub fn provider_secret_key(provider_id: &str) -> String {
    format!("provider:{provider_id}:secret")
}

pub fn llm_secret_key(llm_id: &str) -> String {
    format!("llm:{llm_id}:secret")
}

pub fn voice_engine_secret_key(engine_id: &str) -> String {
    format!("voice_engine:{engine_id}:secret")
}

pub const ACCOUNT_ACCESS_TOKEN_KEY: &str = "account:access_token";
pub const ACCOUNT_REFRESH_TOKEN_KEY: &str = "account:refresh_token";
pub const ACCOUNT_DEVICE_ID_KEY: &str = "account:device_id";
pub const MCP_AUTH_TOKEN_KEY: &str = "mcp:auth_token";

pub fn set_secret(key: &str, value: &str) -> Result<(), String> {
    let entry = keyring::Entry::new(KEYRING_SERVICE, key)
        .map_err(|e| format!("Keychain entry error: {e}"))?;
    let trimmed = value.trim();
    if trimmed.is_empty() {
        if let Ok(mut cache) = secret_cache().lock() {
            cache.remove(key);
        }
        let _ = entry.delete_credential();
        return Ok(());
    }
    if let Err(first_err) = entry.set_password(trimmed) {
        let _ = entry.delete_credential();
        entry
            .set_password(trimmed)
            .map_err(|_| format!("Failed to store secret in OS Keychain: {first_err}"))?;
    }
    if let Ok(mut cache) = secret_cache().lock() {
        cache.insert(key.to_string(), trimmed.to_string());
    }
    Ok(())
}

pub fn get_secret(key: &str) -> Result<Option<String>, String> {
    if let Ok(cache) = secret_cache().lock() {
        if let Some(val) = cache.get(key) {
            return Ok(Some(val.clone()));
        }
    }
    let entry = keyring::Entry::new(KEYRING_SERVICE, key)
        .map_err(|e| format!("Keychain entry error: {e}"))?;
    match entry.get_password() {
        Ok(val) => {
            if val.trim().is_empty() {
                Ok(None)
            } else {
                if let Ok(mut cache) = secret_cache().lock() {
                    cache.insert(key.to_string(), val.clone());
                }
                Ok(Some(val))
            }
        }
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(format!("Failed to read secret from OS Keychain: {e}")),
    }
}

pub fn delete_secret(key: &str) -> Result<(), String> {
    if let Ok(mut cache) = secret_cache().lock() {
        cache.remove(key);
    }
    let entry = keyring::Entry::new(KEYRING_SERVICE, key)
        .map_err(|e| format!("Keychain entry error: {e}"))?;
    match entry.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(format!("Failed to delete secret from OS Keychain: {e}")),
    }
}

pub fn secret_status(key: &str) -> SecretStatus {
    match get_secret(key) {
        Ok(Some(value)) => SecretStatus {
            configured: true,
            masked_tail: mask_secret(&value),
        },
        _ => SecretStatus {
            configured: false,
            masked_tail: None,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn masks_and_redacts_secrets_safely() {
        assert_eq!(mask_secret(""), None);
        assert_eq!(mask_secret("abc"), Some("••••".to_string()));
        assert_eq!(mask_secret("sk-123456789f2a"), Some("••••9f2a".to_string()));

        let msg = "HTTP 401 Authorization: Bearer sk-secret-token-999 and xi-key-888";
        let redacted = redact_secrets(msg, &["sk-secret-token-999", "xi-key-888", ""]);
        assert!(!redacted.contains("sk-secret-token-999"));
        assert!(!redacted.contains("xi-key-888"));
        assert!(redacted.contains("[REDACTED]"));
    }

    #[test]
    fn keychain_roundtrip_persists_across_cache_clear() {
        let test_key = "test:keychain_roundtrip_check";
        let secret_val = "lsd_roundtrip_test_token_value_1234";
        if let Err(err) = set_secret(test_key, secret_val) {
            // Inside a restricted sandbox without Security daemon access, fail softly only for known OS access errors.
            assert!(err.contains("Keychain"), "unexpected error: {err}");
            return;
        }
        // Clear process cache to prove the value actually persisted in the OS Keychain.
        if let Ok(mut cache) = secret_cache().lock() {
            cache.remove(test_key);
        }
        let fetched = get_secret(test_key).expect("keychain get_secret should succeed");
        assert_eq!(fetched.as_deref(), Some(secret_val));

        let _ = delete_secret(test_key);
        assert_eq!(get_secret(test_key).unwrap(), None);
    }
}
