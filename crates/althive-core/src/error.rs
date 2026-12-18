use serde::ser::{Serialize, SerializeStruct, Serializer};
use std::fmt;

/// Application-level error with stable machine-readable codes for the UI.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoreError {
    InvalidInput(String),
    NotFound(String),
    Duplicate(String),
    VaultLocked,
    VaultAuthFailed(String),
    VaultCorrupt(String),
    BackupPasswordRequired,
    LegacyEncryptedUnsupported,
    Crypto(String),
    Storage(String),
    Network(String),
    Auth(String),
    RobloxStatus { code: u16, message: String },
    Parse(String),
    Unsupported(String),
    NoLauncher(String),
    TooLarge(String),
}

impl CoreError {
    pub fn code(&self) -> &'static str {
        match self {
            CoreError::InvalidInput(_) => "INVALID_INPUT",
            CoreError::NotFound(_) => "NOT_FOUND",
            CoreError::Duplicate(_) => "DUPLICATE",
            CoreError::VaultLocked => "VAULT_LOCKED",
            CoreError::VaultAuthFailed(_) => "VAULT_AUTH_FAILED",
            CoreError::VaultCorrupt(_) => "VAULT_CORRUPT",
            CoreError::BackupPasswordRequired => "BACKUP_PASSWORD_REQUIRED",
            CoreError::LegacyEncryptedUnsupported => "LEGACY_ENCRYPTED_UNSUPPORTED",
            CoreError::Crypto(_) => "CRYPTO_ERROR",
            CoreError::Storage(_) => "STORAGE_ERROR",
            CoreError::Network(_) => "NETWORK_ERROR",
            CoreError::Auth(_) => "COOKIE_INVALID",
            CoreError::RobloxStatus { .. } => "ROBLOX_REQUEST_FAILED",
            CoreError::Parse(_) => "PARSE_ERROR",
            CoreError::Unsupported(_) => "UNSUPPORTED",
            CoreError::NoLauncher(_) => "NO_LAUNCHER",
            CoreError::TooLarge(_) => "TOO_LARGE",
        }
    }

    pub fn message(&self) -> String {
        self.to_string()
    }
}

impl fmt::Display for CoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CoreError::InvalidInput(message) => write!(f, "{message}"),
            CoreError::NotFound(message) => write!(f, "{message}"),
            CoreError::Duplicate(message) => write!(f, "{message}"),
            CoreError::VaultLocked => write!(f, "The vault is locked"),
            CoreError::VaultAuthFailed(message) => write!(f, "{message}"),
            CoreError::VaultCorrupt(message) => write!(f, "{message}"),
            CoreError::BackupPasswordRequired => {
                write!(f, "This backup requires a password to open")
            }
            CoreError::LegacyEncryptedUnsupported => write!(
                f,
                "Legacy encrypted account files are not supported; export plaintext data or an AltHive backup instead"
            ),
            CoreError::Crypto(message) => write!(f, "{message}"),
            CoreError::Storage(message) => write!(f, "{message}"),
            CoreError::Network(message) => write!(f, "{message}"),
            CoreError::Auth(message) => write!(f, "{message}"),
            CoreError::RobloxStatus { code, message } => {
                write!(f, "Roblox request failed (status {code}): {message}")
            }
            CoreError::Parse(message) => write!(f, "{message}"),
            CoreError::Unsupported(message) => write!(f, "{message}"),
            CoreError::NoLauncher(message) => write!(f, "{message}"),
            CoreError::TooLarge(message) => write!(f, "{message}"),
        }
    }
}

impl std::error::Error for CoreError {}

impl Serialize for CoreError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut state = serializer.serialize_struct("CoreError", 2)?;
        state.serialize_field("code", self.code())?;
        state.serialize_field("message", &self.message())?;
        state.end()
    }
}
