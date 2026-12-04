use aes_gcm_siv::aead::{Aead, KeyInit};
use aes_gcm_siv::{Aes256GcmSiv, Nonce};
use argon2::{Algorithm, Argon2, Params, Version};
use rand::rngs::OsRng;
use rand::{RngCore, Rng};
use serde::{Deserialize, Serialize};
use zeroize::{Zeroize, ZeroizeOnDrop};

use crate::error::{Error, Result};

/// AES-256-GCM-SIV key length.
pub const KEY_LEN: usize = 32;
/// GCM-SIV nonce length.
pub const NONCE_LEN: usize = 12;
/// Argon2 salt length.
pub const SALT_LEN: usize = 16;

/// Default Argon2id memory cost (64 MiB). Suitable for interactive desktop unlock.
pub const ARGON2_M_KIB: u32 = 64 * 1024;
pub const ARGON2_T_COST: u32 = 3;
pub const ARGON2_P_COST: u32 = 4;

/// Zeroizing 256-bit master key derived from the user's password.
#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct MasterKey([u8; KEY_LEN]);

impl MasterKey {
    pub fn as_bytes(&self) -> &[u8; KEY_LEN] {
        &self.0
    }
}

/// In-memory secret string. Contents are overwritten on drop.
#[derive(Clone, Default, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
#[serde(transparent)]
pub struct SecretString(String);

impl SecretString {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    pub fn expose(&self) -> &str {
        &self.0
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn clear(&mut self) {
        self.0.zeroize();
        self.0.clear();
    }
}

impl From<String> for SecretString {
    fn from(value: String) -> Self {
        Self(value)
    }
}

impl std::fmt::Debug for SecretString {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SecretString([redacted])")
    }
}

/// Parameters stored alongside ciphertext so the file remains portable.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct KdfParams {
    pub m_cost_kib: u32,
    pub t_cost: u32,
    pub p_cost: u32,
    pub salt: [u8; SALT_LEN],
}

impl KdfParams {
    pub fn generate() -> Self {
        let mut salt = [0u8; SALT_LEN];
        OsRng.fill_bytes(&mut salt);
        Self {
            m_cost_kib: ARGON2_M_KIB,
            t_cost: ARGON2_T_COST,
            p_cost: ARGON2_P_COST,
            salt,
        }
    }
}

/// Derive a 256-bit key from the master password using Argon2id.
pub fn derive_key(password: &SecretString, params: &KdfParams) -> Result<MasterKey> {
    if password.is_empty() {
        return Err(Error::EmptyPassword);
    }

    let argon_params = Params::new(
        params.m_cost_kib,
        params.t_cost,
        params.p_cost,
        Some(KEY_LEN),
    )
    .map_err(|e| Error::KeyDerivation(e.to_string()))?;

    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, argon_params);
    let mut key = [0u8; KEY_LEN];
    argon2
        .hash_password_into(password.expose().as_bytes(), &params.salt, &mut key)
        .map_err(|e| Error::KeyDerivation(e.to_string()))?;

    Ok(MasterKey(key))
}

/// Encrypt `plaintext` with AES-256-GCM-SIV. Returns (nonce, ciphertext+tag).
pub fn encrypt(key: &MasterKey, plaintext: &[u8]) -> Result<([u8; NONCE_LEN], Vec<u8>)> {
    let cipher = Aes256GcmSiv::new_from_slice(key.as_bytes()).map_err(|_| Error::Encrypt)?;
    let mut nonce_bytes = [0u8; NONCE_LEN];
    OsRng.fill_bytes(&mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);
    let ciphertext = cipher
        .encrypt(nonce, plaintext)
        .map_err(|_| Error::Encrypt)?;
    Ok((nonce_bytes, ciphertext))
}

/// Decrypt ciphertext produced by [`encrypt`]. Authentication failure maps to [`Error::Authentication`].
pub fn decrypt(key: &MasterKey, nonce: &[u8; NONCE_LEN], ciphertext: &[u8]) -> Result<Vec<u8>> {
    let cipher = Aes256GcmSiv::new_from_slice(key.as_bytes()).map_err(|_| Error::Authentication)?;
    let nonce = Nonce::from_slice(nonce);
    cipher
        .decrypt(nonce, ciphertext)
        .map_err(|_| Error::Authentication)
}

/// Generate a password from the selected character classes.
pub fn generate_password(
    length: usize,
    lowercase: bool,
    uppercase: bool,
    digits: bool,
    symbols: bool,
) -> String {
    let mut alphabet = String::new();
    if lowercase {
        alphabet.push_str("abcdefghijklmnopqrstuvwxyz");
    }
    if uppercase {
        alphabet.push_str("ABCDEFGHIJKLMNOPQRSTUVWXYZ");
    }
    if digits {
        alphabet.push_str("0123456789");
    }
    if symbols {
        alphabet.push_str("!@#$%^&*()-_=+[]{};:,.?/");
    }
    if alphabet.is_empty() {
        alphabet.push_str("abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789");
    }

    let chars: Vec<char> = alphabet.chars().collect();
    let len = length.clamp(8, 128);
    let mut rng = OsRng;
    (0..len)
        .map(|_| chars[rng.gen_range(0..chars.len())])
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fast_params() -> KdfParams {
        let mut params = KdfParams::generate();
        params.m_cost_kib = 8;
        params.t_cost = 1;
        params.p_cost = 1;
        params
    }

    #[test]
    fn encrypt_decrypt_roundtrip() {
        let password = SecretString::new("correct horse battery staple");
        let params = fast_params();
        let key = derive_key(&password, &params).expect("kdf");
        let (nonce, ct) = encrypt(&key, b"hello vault").expect("encrypt");
        let pt = decrypt(&key, &nonce, &ct).expect("decrypt");
        assert_eq!(pt, b"hello vault");
    }

    #[test]
    fn wrong_password_fails() {
        let params = fast_params();
        let key_ok = derive_key(&SecretString::new("alpha"), &params).unwrap();
        let key_bad = derive_key(&SecretString::new("bravo"), &params).unwrap();
        let (nonce, ct) = encrypt(&key_ok, b"secret").unwrap();
        let err = decrypt(&key_bad, &nonce, &ct).unwrap_err();
        assert!(matches!(err, Error::Authentication));
    }

    #[test]
    fn generated_password_has_requested_length() {
        let pw = generate_password(24, true, true, true, false);
        assert_eq!(pw.chars().count(), 24);
    }
}
