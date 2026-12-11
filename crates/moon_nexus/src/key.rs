// SPDX-License-Identifier: GPL-3.0-or-later
//
// Written with reference to Mod Organizer 2 (GPL-3.0, https://github.com/ModOrganizer2/modorganizer):
// - src/settings.cpp (where MO2 keeps the Nexus API key: `ModOrganizer2_APIKEY`)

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

/// MO2's credential: a generic Windows credential with this target name.
const MO2_TARGET: &str = "ModOrganizer2_APIKEY";

/// The key MO2 saved, to move over without pasting it again. Windows only: MO2 runs there.
///
/// # Errors
///
/// No credential store, or it refused.
pub fn load_mo2() -> Result<Option<String>> {
    if !cfg!(windows) {
        return Ok(None);
    }
    // Make sure the platform store is set up (done by the first entry).
    entry()?;
    #[expect(clippy::disallowed_types, reason = "keyring_core takes a std HashMap")]
    let modifiers = std::collections::HashMap::from([("target", MO2_TARGET)]);
    let mo2 = keyring_core::Entry::new_with_modifiers("ModOrganizer2", "APIKEY", &modifiers)?;
    match mo2.get_secret() {
        Ok(bytes) => Ok(decode(&bytes).filter(|k| !k.is_empty())),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(e) => Err(e.into()),
    }
}

/// A key as stored by another program: UTF-16 (Windows' wide strings) when every other byte
/// of the ASCII key is zero, else UTF-8; a trailing NUL is dropped.
fn decode(bytes: &[u8]) -> Option<String> {
    let wide = bytes.len().is_multiple_of(2) && !bytes.is_empty() && bytes.iter().skip(1).step_by(2).all(|&b| b == 0);
    let text = if wide {
        let units: Vec<u16> = bytes.as_chunks::<2>().0.iter().map(|&c| u16::from_le_bytes(c)).collect();
        String::from_utf16(&units).ok()?
    } else {
        String::from_utf8(bytes.to_vec()).ok()?
    };
    Some(text.trim_end_matches('\0').trim().to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_wide_and_narrow_keys() {
        let wide: Vec<u8> = "abc=\0".encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert_eq!(decode(&wide).as_deref(), Some("abc="));
        assert_eq!(decode(b"abc=").as_deref(), Some("abc="));
        assert_eq!(decode(&[0xff, 0xfe, 0xfd]), None);
    }
}
