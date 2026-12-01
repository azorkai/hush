//! The database key, kept in the operating system's credential store
//! (Windows Credential Manager, macOS Keychain, Secret Service on Linux).
//!
//! The key is 32 random bytes from the OS generator, handed to SQLCipher as a raw
//! key (`x'..'`), so no password-based key derivation is involved. It never touches
//! the disk outside the credential store and is never logged.

use std::fmt;

use rand::RngCore;
use zeroize::Zeroizing;

const SERVICE: &str = "dev.hush.desktop";
const ACCOUNT: &str = "database-key";

pub struct DbKey(Zeroizing<String>);

impl DbKey {
    pub fn generate() -> Self {
        let mut bytes = Zeroizing::new([0u8; 32]);
        rand::rng().fill_bytes(bytes.as_mut());
        DbKey(Zeroizing::new(hex::encode(bytes.as_ref())))
    }

    fn parse(s: &str) -> Option<Self> {
        (s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
            .then(|| DbKey(Zeroizing::new(s.to_ascii_lowercase())))
    }

    /// Value for SQLCipher's `PRAGMA key`.
    pub fn pragma_value(&self) -> String {
        format!("\"x'{}'\"", self.0.as_str())
    }
}

impl fmt::Debug for DbKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("DbKey(<redacted>)")
    }
}

#[derive(Debug)]
pub enum KeyError {
    /// A database exists but its key is gone from the credential store.
    Missing,
    /// The credential store is unavailable or refused the request.
    Store(String),
}

impl fmt::Display for KeyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            KeyError::Missing => write!(
                f,
                "The database key is missing from the system credential store. \
                 The local database cannot be opened; unlink and link this device again."
            ),
            KeyError::Store(e) => write!(f, "System credential store unavailable: {e}"),
        }
    }
}

/// Loads the key, or creates and stores one when there is no database yet.
pub fn load_or_create(database_exists: bool) -> Result<DbKey, KeyError> {
    let entry = keyring::Entry::new(SERVICE, ACCOUNT).map_err(|e| KeyError::Store(e.to_string()))?;
    match entry.get_password() {
        Ok(s) => DbKey::parse(&s).ok_or_else(|| KeyError::Store("stored key is malformed".into())),
        Err(keyring::Error::NoEntry) if database_exists => Err(KeyError::Missing),
        Err(keyring::Error::NoEntry) => {
            let key = DbKey::generate();
            entry
                .set_password(key.0.as_str())
                .map_err(|e| KeyError::Store(e.to_string()))?;
            // Read back so a store that silently drops writes is caught before data is written.
            match entry.get_password() {
                Ok(s) if s == *key.0 => Ok(key),
                _ => Err(KeyError::Store("credential store did not keep the key".into())),
            }
        }
        Err(e) => Err(KeyError::Store(e.to_string())),
    }
}

/// Removes the key (used when the user resets the local data).
pub fn forget() -> Result<(), KeyError> {
    let entry = keyring::Entry::new(SERVICE, ACCOUNT).map_err(|e| KeyError::Store(e.to_string()))?;
    match entry.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(KeyError::Store(e.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_keys_are_64_hex_chars_and_distinct() {
        let a = DbKey::generate();
        let b = DbKey::generate();
        assert_eq!(a.0.len(), 64);
        assert!(DbKey::parse(&a.0).is_some());
        assert_ne!(*a.0, *b.0);
        assert!(a.pragma_value().starts_with("\"x'") && a.pragma_value().ends_with("'\""));
    }

    #[test]
    fn debug_does_not_leak() {
        assert_eq!(format!("{:?}", DbKey::generate()), "DbKey(<redacted>)");
    }

    #[test]
    fn parse_rejects_bad_input() {
        assert!(DbKey::parse("xyz").is_none());
        assert!(DbKey::parse(&"g".repeat(64)).is_none());
    }
}
