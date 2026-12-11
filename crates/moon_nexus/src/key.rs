//! The API key, kept in the OS credential store (Windows Credential Manager, macOS Keychain,
//! the Secret Service on Linux), never in the manager's database: that file is copied in
//! backups and shared to report bugs, and anyone holding the key acts as the user on Nexus.
//!
//! Without a credential store (a bare Linux session) the key is not saved: the user pastes
//! it again next time rather than it being left in a plain file.

use crate::Result;

/// The store's service name; one key per OS user.
const SERVICE: &str = "moon_vfs";
const ACCOUNT: &str = "nexusmods-api-key";

fn entry() -> Result<keyring::Entry> {
    Ok(keyring::Entry::new(SERVICE, ACCOUNT)?)
}

/// The saved key, if any.
///
/// # Errors
///
/// No credential store, or it refused.
pub fn load() -> Result<Option<String>> {
    match entry()?.get_password() {
        Ok(key) => Ok(Some(key)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// Save the key, replacing the one saved.
///
/// # Errors
///
/// No credential store, or it refused.
pub fn save(key: &str) -> Result<()> {
    Ok(entry()?.set_password(key.trim())?)
}

/// Forget the key (log out). No key saved is not an error.
///
/// # Errors
///
/// No credential store, or it refused.
pub fn delete() -> Result<()> {
    match entry()?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(e) => Err(e.into()),
    }
}
