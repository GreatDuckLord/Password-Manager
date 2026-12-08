//! Core library for the desktop password manager: crypto, vault files, and clipboard.

pub mod clipboard;
pub mod crypto;
pub mod error;
pub mod transfer;
pub mod vault;

pub use crypto::{generate_password, SecretString};
pub use error::{Error, Result};
pub use vault::{Entry, OpenVault, Vault};
