//! "Remember me": the Hooktheory username and password in the operating system's secure store
//! (the macOS Keychain, the Windows Credential Manager, or the Secret Service on Linux). They
//! are never written to a file, a log, or a project.

use std::sync::{Arc, Mutex};

/// The service name the entry is filed under.
const SERVICE: &str = "io.github.nikkomiu.numerals.hooktheory";
/// The one entry; its secret holds the username and the password.
const ACCOUNT: &str = "account";

/// Somewhere to keep one username and password.
pub trait CredentialStore: Send + 'static {
    fn load(&self) -> Result<Option<(String, String)>, String>;
    fn save(&self, username: &str, password: &str) -> Result<(), String>;
    fn delete(&self) -> Result<(), String>;
}

/// The operating system's secure store.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemStore;

impl SystemStore {
    fn entry() -> Result<keyring::Entry, String> {
        keyring::Entry::new(SERVICE, ACCOUNT).map_err(|e| e.to_string())
    }
}

/// The secret is the username, a newline, then the password (usernames have no newlines).
fn pack(username: &str, password: &str) -> String {
    format!("{username}\n{password}")
}

fn unpack(secret: &str) -> Option<(String, String)> {
    let (u, p) = secret.split_once('\n')?;
    (!u.is_empty() && !p.is_empty()).then(|| (u.to_string(), p.to_string()))
}

impl CredentialStore for SystemStore {
    fn load(&self) -> Result<Option<(String, String)>, String> {
        match Self::entry()?.get_password() {
            Ok(s) => Ok(unpack(&s)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(e.to_string()),
        }
    }

    fn save(&self, username: &str, password: &str) -> Result<(), String> {
        Self::entry()?
            .set_password(&pack(username, password))
            .map_err(|e| e.to_string())
    }

    fn delete(&self) -> Result<(), String> {
        match Self::entry()?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(e.to_string()),
        }
    }
}

/// A store in memory, for tests.
#[derive(Debug, Default, Clone)]
pub struct MemoryStore(pub Arc<Mutex<Option<(String, String)>>>);

impl CredentialStore for MemoryStore {
    fn load(&self) -> Result<Option<(String, String)>, String> {
        Ok(self.0.lock().map_err(|e| e.to_string())?.clone())
    }

    fn save(&self, username: &str, password: &str) -> Result<(), String> {
        *self.0.lock().map_err(|e| e.to_string())? = Some((username.into(), password.into()));
        Ok(())
    }

    fn delete(&self) -> Result<(), String> {
        *self.0.lock().map_err(|e| e.to_string())? = None;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packs_and_unpacks() {
        assert_eq!(
            unpack(&pack("someone", "p\nw")),
            Some(("someone".into(), "p\nw".into()))
        );
        assert_eq!(unpack("only-a-name"), None);
        assert_eq!(unpack("\npw"), None);
    }
}
