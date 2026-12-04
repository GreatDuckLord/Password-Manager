use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use uuid::Uuid;
use zeroize::Zeroize;

use crate::crypto::{
    decrypt, derive_key, encrypt, KdfParams, MasterKey, SecretString, NONCE_LEN,
};
use crate::error::{Error, Result};

/// On-disk magic: "PWM1"
const MAGIC: [u8; 4] = *b"PWM1";
const FORMAT_VERSION: u8 = 1;

/// A single stored credential.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Entry {
    pub id: Uuid,
    pub title: String,
    pub username: String,
    pub password: SecretString,
    pub url: String,
    pub notes: String,
    pub created_at: u64,
    pub updated_at: u64,
}

impl Entry {
    pub fn new(title: impl Into<String>) -> Self {
        let now = unix_now();
        Self {
            id: Uuid::new_v4(),
            title: title.into(),
            username: String::new(),
            password: SecretString::default(),
            url: String::new(),
            notes: String::new(),
            created_at: now,
            updated_at: now,
        }
    }

    pub fn touch(&mut self) {
        self.updated_at = unix_now();
    }
}

/// Decrypted in-memory vault.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Vault {
    pub entries: Vec<Entry>,
}

impl Vault {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
        }
    }

    pub fn upsert(&mut self, mut entry: Entry) {
        entry.touch();
        if let Some(existing) = self.entries.iter_mut().find(|e| e.id == entry.id) {
            *existing = entry;
        } else {
            if entry.created_at == 0 {
                entry.created_at = unix_now();
            }
            self.entries.push(entry);
        }
        self.sort();
    }

    pub fn remove(&mut self, id: Uuid) -> bool {
        let before = self.entries.len();
        self.entries.retain(|e| e.id != id);
        before != self.entries.len()
    }

    pub fn get(&self, id: Uuid) -> Option<&Entry> {
        self.entries.iter().find(|e| e.id == id)
    }

    pub fn get_mut(&mut self, id: Uuid) -> Option<&mut Entry> {
        self.entries.iter_mut().find(|e| e.id == id)
    }

    fn sort(&mut self) {
        self.entries
            .sort_by(|a, b| a.title.to_lowercase().cmp(&b.title.to_lowercase()));
    }
}

/// An unlocked vault bound to a file path and derived key.
pub struct OpenVault {
    pub path: PathBuf,
    pub vault: Vault,
    key: MasterKey,
    kdf: KdfParams,
}

impl OpenVault {
    /// Create a new encrypted vault file.
    pub fn create(path: impl AsRef<Path>, password: &SecretString) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        let kdf = KdfParams::generate();
        let key = derive_key(password, &kdf)?;
        let open = Self {
            path,
            vault: Vault::new(),
            key,
            kdf,
        };
        open.save()?;
        Ok(open)
    }

    /// Load and decrypt an existing vault file.
    pub fn open(path: impl AsRef<Path>, password: &SecretString) -> Result<Self> {
        let path = path.as_ref().to_path_buf();
        let bytes = fs::read(&path).map_err(|source| Error::Io {
            path: path.clone(),
            source,
        })?;
        let parsed = parse_file(&bytes)?;
        let key = derive_key(password, &parsed.kdf)?;
        let plaintext = decrypt(&key, &parsed.nonce, &parsed.ciphertext)?;
        let vault: Vault = serde_json::from_slice(&plaintext)?;
        Ok(Self {
            path,
            vault,
            key,
            kdf: parsed.kdf,
        })
    }

    /// Encrypt the current vault and write it to disk (atomic replace).
    pub fn save(&self) -> Result<()> {
        let plaintext = serde_json::to_vec(&self.vault)?;
        let (nonce, ciphertext) = encrypt(&self.key, &plaintext)?;
        let encoded = encode_file(&self.kdf, &nonce, &ciphertext);

        if let Some(parent) = self.path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent).map_err(|source| Error::Io {
                    path: parent.to_path_buf(),
                    source,
                })?;
            }
        }

        let tmp = self.path.with_extension("vault.tmp");
        fs::write(&tmp, &encoded).map_err(|source| Error::Io {
            path: tmp.clone(),
            source,
        })?;
        fs::rename(&tmp, &self.path).map_err(|source| Error::Io {
            path: self.path.clone(),
            source,
        })?;
        Ok(())
    }
}

impl Drop for OpenVault {
    fn drop(&mut self) {
        // Best-effort wipe of decrypted entry secrets when the vault is locked/closed.
        for entry in &mut self.vault.entries {
            entry.password.clear();
            entry.notes.zeroize();
            entry.username.zeroize();
            entry.title.zeroize();
            entry.url.zeroize();
        }
        self.vault.entries.clear();
    }
}

struct ParsedFile {
    kdf: KdfParams,
    nonce: [u8; NONCE_LEN],
    ciphertext: Vec<u8>,
}

fn encode_file(kdf: &KdfParams, nonce: &[u8; NONCE_LEN], ciphertext: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(4 + 1 + 12 + SALT_AND_NONCE_OVERHEAD + ciphertext.len());
    out.extend_from_slice(&MAGIC);
    out.push(FORMAT_VERSION);
    out.extend_from_slice(&kdf.m_cost_kib.to_le_bytes());
    out.extend_from_slice(&kdf.t_cost.to_le_bytes());
    out.extend_from_slice(&kdf.p_cost.to_le_bytes());
    out.extend_from_slice(&kdf.salt);
    out.extend_from_slice(nonce);
    out.extend_from_slice(&(ciphertext.len() as u32).to_le_bytes());
    out.extend_from_slice(ciphertext);
    out
}

const SALT_AND_NONCE_OVERHEAD: usize = 16 + NONCE_LEN + 4;

fn parse_file(bytes: &[u8]) -> Result<ParsedFile> {
    const HEADER: usize = 4 + 1 + 4 + 4 + 4 + 16 + NONCE_LEN + 4;
    if bytes.len() < HEADER {
        return Err(Error::InvalidFormat);
    }
    if bytes[0..4] != MAGIC {
        return Err(Error::InvalidFormat);
    }
    let version = bytes[4];
    if version != FORMAT_VERSION {
        return Err(Error::UnsupportedVersion(version));
    }

    let mut off = 5;
    let m_cost_kib = read_u32(bytes, &mut off)?;
    let t_cost = read_u32(bytes, &mut off)?;
    let p_cost = read_u32(bytes, &mut off)?;
    let mut salt = [0u8; 16];
    salt.copy_from_slice(read_slice(bytes, &mut off, 16)?);
    let mut nonce = [0u8; NONCE_LEN];
    nonce.copy_from_slice(read_slice(bytes, &mut off, NONCE_LEN)?);
    let ct_len = read_u32(bytes, &mut off)? as usize;
    if bytes.len() != off + ct_len {
        return Err(Error::InvalidFormat);
    }
    let ciphertext = bytes[off..].to_vec();

    Ok(ParsedFile {
        kdf: KdfParams {
            m_cost_kib,
            t_cost,
            p_cost,
            salt,
        },
        nonce,
        ciphertext,
    })
}

fn read_u32(bytes: &[u8], off: &mut usize) -> Result<u32> {
    let slice = read_slice(bytes, off, 4)?;
    Ok(u32::from_le_bytes(slice.try_into().unwrap()))
}

fn read_slice<'a>(bytes: &'a [u8], off: &mut usize, n: usize) -> Result<&'a [u8]> {
    let end = off.checked_add(n).ok_or(Error::InvalidFormat)?;
    if end > bytes.len() {
        return Err(Error::InvalidFormat);
    }
    let slice = &bytes[*off..end];
    *off = end;
    Ok(slice)
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;

    #[test]
    fn create_save_open_roundtrip() {
        let dir = env::temp_dir().join(format!("pwm-test-{}.vault", Uuid::new_v4()));
        let password = SecretString::new("test-master-password-ok");
        {
            let mut open = OpenVault::create(&dir, &password).expect("create");
            let mut entry = Entry::new("Example");
            entry.username = "user@example.com".into();
            entry.password = SecretString::new("hunter2-not-really");
            open.vault.upsert(entry);
            open.save().expect("save");
        }
        let opened = OpenVault::open(&dir, &password).expect("open");
        assert_eq!(opened.vault.entries.len(), 1);
        assert_eq!(opened.vault.entries[0].title, "Example");
        assert_eq!(
            opened.vault.entries[0].password.expose(),
            "hunter2-not-really"
        );
        let _ = fs::remove_file(&dir);
    }

    #[test]
    fn wrong_password_rejected() {
        let dir = env::temp_dir().join(format!("pwm-test-{}.vault", Uuid::new_v4()));
        let password = SecretString::new("right-password");
        OpenVault::create(&dir, &password).expect("create");
        let err = match OpenVault::open(&dir, &SecretString::new("wrong-password")) {
            Err(e) => e,
            Ok(_) => panic!("wrong password must not unlock the vault"),
        };
        assert!(matches!(err, Error::Authentication));
        let _ = fs::remove_file(&dir);
    }
}
