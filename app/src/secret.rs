//! The MCP server's secret, kept in the system's own store for secrets:
//! Windows' Credential Manager, macOS's Keychain, and on Linux the Secret
//! Service that GNOME Keyring and KWallet provide.
//!
//! **Why there.** Each is the system's own place for a user's secrets. It
//! keeps them encrypted with the user's sign-in, apart from other people
//! signed in to the same computer, and out of files, environment variables
//! and logs, where a secret is copied into backups, child programs and
//! crash reports. The editor makes the secret itself the first time it is
//! wanted, so there is nothing for the user to set up, and an AI model's
//! client asks the editor for it (`--mcp-headers`, see [`crate::mcp`]).
//! https://learn.microsoft.com/en-us/windows/win32/secauthn/credentials-management
//! https://developer.apple.com/documentation/security/keychain-services
//! https://specifications.freedesktop.org/secret-service-spec/latest/
//!
//! Where the store cannot be used, as on a Linux computer with no Secret
//! Service running (WSL, a server), the variable `BRICKWRIGHT_MCP_TOKEN` is
//! used instead (see [`crate::mcp::secret`]).

use keyring_core::Error;
use std::sync::Arc;

/// Where the secret is filed in the store: the program, and what for.
const SERVICE: &str = "brickwright";
const USER: &str = "mcp";

/// How many random bytes a secret made here has: 256 bits, far past
/// guessing one request at a time. Written as hex, twice as many letters.
const BYTES: usize = 32;

/// The system's own store for secrets.
fn store() -> Result<Arc<keyring_core::CredentialStore>, Error> {
    #[cfg(windows)]
    let store: Arc<keyring_core::CredentialStore> = windows_native_keyring_store::Store::new()?;
    #[cfg(target_os = "macos")]
    let store: Arc<keyring_core::CredentialStore> =
        apple_native_keyring_store::keychain::Store::new()?;
    #[cfg(target_os = "linux")]
    let store: Arc<keyring_core::CredentialStore> =
        dbus_secret_service_keyring_store::Store::new()?;
    Ok(store)
}

/// The secret in the system's store, made and kept there first if there is
/// none yet. Or why the store could not be used.
pub fn kept() -> Result<String, String> {
    let unusable = |e: Error| format!("the system's store for secrets could not be used ({e})");
    let entry = store().and_then(|store| store.build(SERVICE, USER, None)).map_err(unusable)?;
    match entry.get_password() {
        Ok(secret) => Ok(secret),
        Err(Error::NoEntry) => {
            let secret = made()?;
            entry.set_password(&secret).map_err(unusable)?;
            Ok(secret)
        }
        Err(e) => Err(unusable(e)),
    }
}

/// A new secret: random bytes from the system's own source of them,
/// written as hex.
fn made() -> Result<String, String> {
    let mut bytes = [0u8; BYTES];
    getrandom::fill(&mut bytes)
        .map_err(|e| format!("the system gave no random bytes for a secret ({e})"))?;
    Ok(hex(&bytes))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    /// A secret made here is long enough for the server to take, and two
    /// are never alike. The store itself is the system's, and tests leave
    /// it alone.
    #[test]
    fn a_secret_made_is_long_and_new() {
        let (a, b) = (super::made().unwrap(), super::made().unwrap());
        assert_eq!(a.len(), 2 * super::BYTES);
        assert!(a.bytes().all(|b| b.is_ascii_hexdigit()));
        assert_ne!(a, b);
        assert_eq!(super::hex(&[0, 15, 255]), "000fff");
    }
}
