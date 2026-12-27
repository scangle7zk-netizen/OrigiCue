//! Windows Credential Manager (`keyring`) secret management for Provider API keys.
//! Owned by `rust-core`.
//!
//! Security rule: NEVER persist plaintext API keys in SQLite, config files, or logs.

use keyring::Entry;

use crate::error::{AppError, AppResult};
use crate::models::{ProviderSecretStatus, KEYRING_SERVICE_NAME};

fn build_account_name(provider_id: &str) -> AppResult<String> {
    let trimmed = provider_id.trim();
    if trimmed.is_empty() {
        return Err(AppError::validation("Provider 标识不能为空。"));
    }
    if trimmed.len() > 128 || trimmed.chars().any(char::is_control) {
        return Err(AppError::validation("Provider 标识格式非法。"));
    }
    Ok(format!("provider:{trimmed}"))
}

fn open_entry(provider_id: &str) -> AppResult<Entry> {
    let account = build_account_name(provider_id)?;
    Entry::new(KEYRING_SERVICE_NAME, &account)
        .map_err(|err| AppError::secret_store(err.to_string()))
}

/// Reads a provider API key from Windows Credential Manager (`None` if absent).
pub fn get_provider_api_key(provider_id: &str) -> AppResult<Option<String>> {
    let entry = open_entry(provider_id)?;
    match entry.get_password() {
        Ok(secret) => {
            let trimmed = secret.trim();
            if trimmed.is_empty() {
                Ok(None)
            } else {
                Ok(Some(trimmed.to_string()))
            }
        }
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(err) => Err(AppError::secret_store(err.to_string())),
    }
}

/// Checks whether a provider has a non-empty API key stored in Credential Manager
/// without returning the plaintext secret.
pub fn has_provider_api_key(provider_id: &str) -> AppResult<bool> {
    Ok(get_provider_api_key(provider_id)?.is_some())
}

/// Returns the non-sensitive secret status (`has_api_key` and `masked_api_key`) for UI display.
pub fn get_provider_secret_status(provider_id: &str) -> AppResult<ProviderSecretStatus> {
    let trimmed_id = provider_id.trim();
    let existing = get_provider_api_key(trimmed_id)?;
    let (has_api_key, masked_api_key) = match existing {
        Some(secret) => (true, Some(mask_api_key(&secret))),
        None => (false, None),
    };
    Ok(ProviderSecretStatus {
        provider_id: trimmed_id.to_string(),
        has_api_key,
        masked_api_key,
    })
}

/// Stores or replaces a provider API key in Windows Credential Manager.
pub fn set_provider_api_key(provider_id: &str, api_key: &str) -> AppResult<ProviderSecretStatus> {
    let trimmed_id = provider_id.trim();
    let trimmed_key = api_key.trim();
    if trimmed_key.is_empty() {
        return Err(AppError::validation("API Key 不能为空。"));
    }
    if trimmed_key.len() > 4096 || trimmed_key.chars().any(|c| c == '\r' || c == '\n' || c == '\0') {
        return Err(AppError::validation("API Key 包含非法换行符或长度超限。"));
    }

    let entry = open_entry(trimmed_id)?;
    entry.set_password(trimmed_key).map_err(|err| {
        AppError::secret_store(err.to_string()).with_redacted_secrets(&[trimmed_key])
    })?;

    Ok(ProviderSecretStatus {
        provider_id: trimmed_id.to_string(),
        has_api_key: true,
        masked_api_key: Some(mask_api_key(trimmed_key)),
    })
}

/// Removes a provider API key from Windows Credential Manager.
pub fn clear_provider_api_key(provider_id: &str) -> AppResult<ProviderSecretStatus> {
    let trimmed_id = provider_id.trim();
    let entry = open_entry(trimmed_id)?;
    match entry.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(ProviderSecretStatus {
            provider_id: trimmed_id.to_string(),
            has_api_key: false,
            masked_api_key: None,
        }),
        Err(err) => Err(AppError::secret_store(err.to_string())),
    }
}

/// Returns a safely masked representation (e.g. `sk-a••••1234`) suitable for UI display.
pub fn mask_api_key(key: &str) -> String {
    let trimmed = key.trim();
    let chars: Vec<char> = trimmed.chars().collect();
    if chars.len() <= 8 {
        return "••••••••".to_string();
    }
    let prefix: String = chars.iter().take(4).collect();
    let suffix: String = chars[chars.len() - 4..].iter().collect();
    format!("{prefix}••••{suffix}")
}
