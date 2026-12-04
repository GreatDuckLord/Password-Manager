# Password Manager

A local-only Windows desktop password manager. Vault files are encrypted at rest with **Argon2id** key derivation and **AES-256-GCM-SIV**. The master password never leaves the process, and sensitive buffers are zeroized when dropped.

This is an offline app: there is no account, no cloud sync, and no network requirement.

## Prerequisites (Windows)

1. **Rust toolchain** — install [rustup](https://rustup.rs/) (stable, `x86_64-pc-windows-msvc`).
2. **C++ build tools** — Visual Studio Build Tools with the *Desktop development with C++* workload (needed by some native crates).
3. A recent **Windows 10/11** machine.

Confirm the toolchain:

```powershell
rustc --version
cargo --version
```

## Build and run

From this directory:

```powershell
# Debug (faster compile, console window for logs)
cargo run

# Release (recommended for daily use; no console window)
cargo run --release
```

Check compilation without launching the GUI:

```powershell
cargo check
```

Run library tests (crypto round-trip and vault save/load):

```powershell
cargo test
```

## Using the app

1. **Create vault** — choose a path (for example `C:\Users\<you>\Documents\personal.vault`), set a strong master password, and confirm it.
2. **Unlock** — open an existing `.vault` file and enter the master password.
3. Add, edit, or delete entries. Use **Copy** to put a password on the clipboard; the clipboard is cleared after a short delay if it still holds that value.
4. **Save** writes the encrypted vault to disk. **Lock** wipes in-memory secrets and returns to the unlock screen.

Keep a backup of your `.vault` file. If you forget the master password, the data cannot be recovered.

## Project structure

| Path | Role |
|------|------|
| `src/lib.rs` | Library crate root and public API |
| `src/crypto.rs` | Argon2id KDF, AES-256-GCM-SIV, password generation, zeroizing secrets |
| `src/vault.rs` | Vault entries, encrypted file format, serialize / deserialize |
| `src/clipboard.rs` | Windows-friendly clipboard copy and timed clear (`arboard`) |
| `src/error.rs` | Shared error types |
| `src/main.rs` | Thin `eframe` / `egui` desktop runner (dark mode by default) |

Core logic lives in the library. The binary only owns UI state and calls into `password_manager`.

## File format (brief)

A `.vault` file is a small binary envelope:

- ASCII magic `PWM1`
- version byte
- Argon2 parameters + salt
- 12-byte nonce
- AES-GCM-SIV ciphertext of a JSON document containing the entries

Wrong master passwords fail authenticated decryption; the file is not decrypted in that case.

## Security notes

- Encryption is local and modern, but this is a personal tool, not a formally audited product.
- Prefer a unique, high-entropy master password.
- Do not commit `*.vault` files or share them unencrypted.
