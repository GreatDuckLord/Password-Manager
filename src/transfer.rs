use std::fs::File;
use std::io::{Read, Write};
use std::path::Path;

use uuid::Uuid;

use crate::crypto::SecretString;
use crate::error::{Error, Result};
use crate::vault::{Entry, Vault};

const CSV_HEADERS: [&str; 5] = ["title", "username", "password", "url", "notes"];

/// Serialize vault entries to a CSV document (UTF-8, header row).
pub fn entries_to_csv(vault: &Vault) -> Result<String> {
    let mut writer = csv::Writer::from_writer(Vec::new());
    writer
        .write_record(CSV_HEADERS)
        .map_err(|e| Error::Transfer(e.to_string()))?;
    for entry in &vault.entries {
        writer
            .write_record([
                entry.title.as_str(),
                entry.username.as_str(),
                entry.password.expose(),
                entry.url.as_str(),
                entry.notes.as_str(),
            ])
            .map_err(|e| Error::Transfer(e.to_string()))?;
    }
    let bytes = writer
        .into_inner()
        .map_err(|e| Error::Transfer(e.to_string()))?;
    String::from_utf8(bytes).map_err(|e| Error::Transfer(e.to_string()))
}

/// Parse CSV bytes/text into new entries. Accepts common header aliases
/// (`name`/`title`, `login_username`, `login_uri`, etc.).
pub fn entries_from_csv(csv_text: &str) -> Result<Vec<Entry>> {
    let mut reader = csv::ReaderBuilder::new()
        .flexible(true)
        .trim(csv::Trim::Headers)
        .from_reader(csv_text.as_bytes());
    let headers = reader
        .headers()
        .map_err(|e| Error::Transfer(e.to_string()))?
        .clone();

    let idx = |aliases: &[&str]| {
        headers.iter().position(|h| {
            let n = h.trim().to_ascii_lowercase().replace([' ', '-'], "_");
            aliases.iter().any(|a| n == *a)
        })
    };

    let title_i = idx(&["title", "name", "service"]);
    let user_i = idx(&["username", "user", "login_username", "email"]);
    let pass_i = idx(&["password", "login_password", "pass"]);
    let url_i = idx(&["url", "uri", "website", "login_uri", "login_url"]);
    let notes_i = idx(&["notes", "note", "extra"]);

    if title_i.is_none() && user_i.is_none() && pass_i.is_none() {
        return Err(Error::Transfer(
            "CSV is missing login columns (need title, username, or password)".into(),
        ));
    }

    let cell = |record: &csv::StringRecord, i: Option<usize>| {
        i.and_then(|i| record.get(i)).unwrap_or("").trim().to_string()
    };

    let mut entries = Vec::new();
    for record in reader.records() {
        let record = record.map_err(|e| Error::Transfer(e.to_string()))?;
        let title = cell(&record, title_i);
        let username = cell(&record, user_i);
        let password = cell(&record, pass_i);
        let url = cell(&record, url_i);
        let notes = cell(&record, notes_i);
        if title.is_empty() && username.is_empty() && password.is_empty() {
            continue;
        }
        let mut entry = Entry::new(if title.is_empty() {
            if username.is_empty() {
                "Imported login".to_string()
            } else {
                username.clone()
            }
        } else {
            title
        });
        entry.id = Uuid::new_v4();
        entry.username = username;
        entry.password = SecretString::new(password);
        entry.url = url;
        entry.notes = notes;
        entries.push(entry);
    }
    Ok(entries)
}

pub fn export_csv_file(path: impl AsRef<Path>, vault: &Vault) -> Result<()> {
    let path = path.as_ref();
    let csv = entries_to_csv(vault)?;
    std::fs::write(path, csv).map_err(|source| Error::Io {
        path: path.to_path_buf(),
        source,
    })
}

pub fn export_zip_file(path: impl AsRef<Path>, vault: &Vault) -> Result<()> {
    let path = path.as_ref();
    let csv = entries_to_csv(vault)?;
    let file = File::create(path).map_err(|source| Error::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let mut zip = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    zip.start_file("passwords.csv", options)
        .map_err(|e| Error::Transfer(e.to_string()))?;
    zip.write_all(csv.as_bytes())
        .map_err(|e| Error::Transfer(e.to_string()))?;
    zip.finish()
        .map_err(|e| Error::Transfer(e.to_string()))?;
    Ok(())
}

pub fn import_path(path: impl AsRef<Path>) -> Result<Vec<Entry>> {
    let path = path.as_ref();
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    match ext.as_str() {
        "zip" => import_zip(path),
        _ => {
            let text = std::fs::read_to_string(path).map_err(|source| Error::Io {
                path: path.to_path_buf(),
                source,
            })?;
            entries_from_csv(&text)
        }
    }
}

fn import_zip(path: &Path) -> Result<Vec<Entry>> {
    let file = File::open(path).map_err(|source| Error::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| Error::Transfer(e.to_string()))?;
    let mut csv_text = None;
    for i in 0..archive.len() {
        let mut item = archive
            .by_index(i)
            .map_err(|e| Error::Transfer(e.to_string()))?;
        if item.is_dir() {
            continue;
        }
        let name = item.name().replace('\\', "/");
        if name.rsplit('/').next().unwrap_or(name.as_str()).eq_ignore_ascii_case("passwords.csv")
            || name.to_ascii_lowercase().ends_with(".csv")
        {
            let mut buf = String::new();
            item.read_to_string(&mut buf)
                .map_err(|e| Error::Transfer(e.to_string()))?;
            csv_text = Some(buf);
            if name.rsplit('/').next().unwrap_or("").eq_ignore_ascii_case("passwords.csv") {
                break;
            }
        }
    }
    let csv_text = csv_text.ok_or_else(|| {
        Error::Transfer("ZIP archive does not contain a CSV file".into())
    })?;
    entries_from_csv(&csv_text)
}

/// Insert imported entries, skipping exact title/username/url/password duplicates.
/// Returns (added, skipped).
pub fn merge_entries(vault: &mut Vault, incoming: Vec<Entry>) -> (usize, usize) {
    let mut added = 0;
    let mut skipped = 0;
    for entry in incoming {
        let duplicate = vault.entries.iter().any(|existing| {
            existing.title == entry.title
                && existing.username == entry.username
                && existing.url == entry.url
                && existing.password.expose() == entry.password.expose()
        });
        if duplicate {
            skipped += 1;
        } else {
            vault.upsert(entry);
            added += 1;
        }
    }
    (added, skipped)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::env;

    fn sample_vault() -> Vault {
        let mut vault = Vault::new();
        let mut a = Entry::new("Proton");
        a.username = "me@proton.ch".into();
        a.password = SecretString::new("secret,with,commas");
        a.url = "https://mail.proton.me/".into();
        vault.upsert(a);
        vault
    }

    #[test]
    fn csv_roundtrip_preserves_commas() {
        let vault = sample_vault();
        let csv = entries_to_csv(&vault).unwrap();
        let parsed = entries_from_csv(&csv).unwrap();
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].title, "Proton");
        assert_eq!(parsed[0].password.expose(), "secret,with,commas");
        assert_eq!(parsed[0].url, "https://mail.proton.me/");
    }

    #[test]
    fn zip_roundtrip() {
        let path = env::temp_dir().join(format!("pwm-export-{}.zip", Uuid::new_v4()));
        let vault = sample_vault();
        export_zip_file(&path, &vault).expect("zip");
        let parsed = import_path(&path).expect("import zip");
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].username, "me@proton.ch");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn merge_skips_duplicates() {
        let mut vault = sample_vault();
        let again = entries_from_csv(&entries_to_csv(&vault).unwrap()).unwrap();
        let (added, skipped) = merge_entries(&mut vault, again);
        assert_eq!(added, 0);
        assert_eq!(skipped, 1);
        assert_eq!(vault.entries.len(), 1);
    }
}
