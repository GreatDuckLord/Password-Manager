use std::path::PathBuf;

/// Recoverable failures from crypto, vault I/O, and clipboard operations.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("incorrect master password or corrupted vault")]
    Authentication,

    #[error("unsupported vault version {0}")]
    UnsupportedVersion(u8),

    #[error("vault file is not a recognized Password Manager vault")]
    InvalidFormat,

    #[error("master password is empty")]
    EmptyPassword,

    #[error("master passwords do not match")]
    PasswordMismatch,

    #[error("I/O error for {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("serialization error: {0}")]
    Serialize(#[from] serde_json::Error),

    #[error("key derivation failed: {0}")]
    KeyDerivation(String),

    #[error("encryption failed")]
    Encrypt,

    #[error("clipboard error: {0}")]
    Clipboard(String),

    #[error("import/export failed: {0}")]
    Transfer(String),
}

pub type Result<T> = std::result::Result<T, Error>;
