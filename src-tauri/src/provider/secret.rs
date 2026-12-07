//! Provider API keys, kept in the OS credential store (Windows Credential
//! Manager, macOS Keychain, the Secret Service on Linux) as spec 7 asks.
//! Never in the database, never in logs, never sent back to the webview.
//! Read only when a run or a check needs the key.

use keyring::{Entry, Error};

use crate::error::{AppError, AppResult};

const SERVICE: &str = "com.vestige.desktop";

/// The credential names, one per provider.
pub const OPENAI_KEY: &str = "openai-api-key";

pub fn get(name: &str) -> AppResult<Option<String>> {
    match entry(name)?.get_password() {
        Ok(secret) => Ok(Some(secret)),
        Err(Error::NoEntry) => Ok(None),
        Err(error) => Err(unavailable(error)),
    }
}

pub fn set(name: &str, secret: &str) -> AppResult<()> {
    entry(name)?.set_password(secret).map_err(unavailable)
}

pub fn delete(name: &str) -> AppResult<()> {
    match entry(name)?.delete_credential() {
        Ok(()) | Err(Error::NoEntry) => Ok(()),
        Err(error) => Err(unavailable(error)),
    }
}

fn entry(name: &str) -> AppResult<Entry> {
    Entry::new(SERVICE, name).map_err(unavailable)
}

fn unavailable(error: Error) -> AppError {
    AppError::Provider(format!("The system credential store is unavailable: {error}"))
}
