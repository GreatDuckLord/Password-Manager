use std::thread;
use std::time::Duration;

use arboard::Clipboard;

use crate::error::{Error, Result};

const DEFAULT_CLEAR_SECS: u64 = 30;

/// Copy `text` to the system clipboard. After `clear_after`, clear the clipboard
/// only if it still contains exactly this value (so we do not wipe a later copy).
pub fn copy_text(text: &str, clear_after: Option<Duration>) -> Result<()> {
    let mut clipboard = Clipboard::new().map_err(|e| Error::Clipboard(e.to_string()))?;
    clipboard
        .set_text(text.to_string())
        .map_err(|e| Error::Clipboard(e.to_string()))?;

    let delay = clear_after.unwrap_or(Duration::from_secs(DEFAULT_CLEAR_SECS));
    if delay.is_zero() {
        return Ok(());
    }

    let expected = text.to_string();
    thread::spawn(move || {
        thread::sleep(delay);
        if let Ok(mut clipboard) = Clipboard::new() {
            if clipboard.get_text().ok().as_deref() == Some(expected.as_str()) {
                let _ = clipboard.set_text(String::new());
            }
        }
    });
    Ok(())
}

/// Immediately clear the clipboard.
pub fn clear() -> Result<()> {
    let mut clipboard = Clipboard::new().map_err(|e| Error::Clipboard(e.to_string()))?;
    clipboard
        .set_text(String::new())
        .map_err(|e| Error::Clipboard(e.to_string()))
}
