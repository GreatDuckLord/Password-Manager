mod lock;
mod workspace;
pub mod theme;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use eframe::egui;
use password_manager::clipboard;
use password_manager::crypto::SecretString;
use password_manager::transfer;
use password_manager::vault::{Entry, OpenVault};
use password_manager::Error;
use uuid::Uuid;
use zeroize::Zeroize;

pub struct App {
    screen: Screen,
    status: StatusLine,
}

enum Screen {
    Locked(LockState),
    Unlocked(Session),
}

struct LockState {
    path: String,
    password: String,
    confirm: String,
    creating: bool,
}

struct Session {
    open: OpenVault,
    filter: String,
    nav: NavFilter,
    selected: Option<Uuid>,
    draft: EntryDraft,
    editing: bool,
    show_password: bool,
    gen_len: usize,
    gen_lower: bool,
    gen_upper: bool,
    gen_digits: bool,
    gen_symbols: bool,
    dirty: bool,
    confirm_delete: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum NavFilter {
    All,
    Recent,
}

#[derive(Clone)]
struct EntryDraft {
    id: Option<Uuid>,
    title: String,
    username: String,
    password: String,
    url: String,
    notes: String,
}

impl EntryDraft {
    fn blank() -> Self {
        Self {
            id: None,
            title: String::new(),
            username: String::new(),
            password: String::new(),
            url: String::new(),
            notes: String::new(),
        }
    }

    fn from_entry(entry: &Entry) -> Self {
        Self {
            id: Some(entry.id),
            title: entry.title.clone(),
            username: entry.username.clone(),
            password: entry.password.expose().to_string(),
            url: entry.url.clone(),
            notes: entry.notes.clone(),
        }
    }

    fn clear_secrets(&mut self) {
        zeroize_string(&mut self.password);
        zeroize_string(&mut self.notes);
        self.title.clear();
        self.username.clear();
        self.url.clear();
        self.id = None;
    }

    fn into_entry(self) -> Entry {
        let mut entry = match self.id {
            Some(id) => {
                let mut e = Entry::new(&self.title);
                e.id = id;
                e
            }
            None => Entry::new(&self.title),
        };
        entry.username = self.username;
        entry.password = SecretString::new(self.password);
        entry.url = self.url;
        entry.notes = self.notes;
        entry
    }
}

struct StatusLine {
    message: String,
    error: bool,
    until: Option<Instant>,
}

impl StatusLine {
    fn new() -> Self {
        Self {
            message: String::new(),
            error: false,
            until: None,
        }
    }

    fn info(&mut self, msg: impl Into<String>) {
        self.message = msg.into();
        self.error = false;
        self.until = Some(Instant::now() + Duration::from_secs(5));
    }

    fn err(&mut self, msg: impl Into<String>) {
        self.message = msg.into();
        self.error = true;
        self.until = Some(Instant::now() + Duration::from_secs(8));
    }

    fn tick(&mut self) {
        if let Some(until) = self.until {
            if Instant::now() >= until {
                self.message.clear();
                self.until = None;
            }
        }
    }
}

enum Action {
    None,
    Create {
        path: String,
        password: String,
        confirm: String,
    },
    Unlock {
        path: String,
        password: String,
    },
    Save,
    Lock,
    Copy(String),
    Import(Vec<Entry>),
    Status(String, bool),
}

impl Action {
    fn is_none(&self) -> bool {
        matches!(self, Action::None)
    }
}

impl App {
    pub fn new() -> Self {
        Self {
            screen: Screen::Locked(LockState {
                path: default_vault_path(),
                password: String::new(),
                confirm: String::new(),
                creating: false,
            }),
            status: StatusLine::new(),
        }
    }

    fn lock(&mut self, path: String) {
        if let Screen::Unlocked(session) = &mut self.screen {
            session.draft.clear_secrets();
            zeroize_string(&mut session.filter);
        }
        self.screen = Screen::Locked(LockState {
            path,
            password: String::new(),
            confirm: String::new(),
            creating: false,
        });
        self.status.info("Vault locked");
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        theme::apply(ctx);
        self.status.tick();

        let next_action = match &mut self.screen {
            Screen::Locked(state) => lock::show(ctx, state),
            Screen::Unlocked(session) => workspace::show(ctx, session, &self.status),
        };

        match next_action {
            Action::None => {}
            Action::Create {
                path,
                password,
                confirm,
            } => {
                if password.is_empty() {
                    self.status.err("Master password cannot be empty");
                } else if password != confirm {
                    self.status.err("Master passwords do not match");
                } else {
                    let secret = SecretString::new(password);
                    match OpenVault::create(&path, &secret) {
                        Ok(open) => {
                            self.screen = Screen::Unlocked(Session::from_open(open));
                            self.status.info("Vault created");
                        }
                        Err(e) => self.status.err(e.to_string()),
                    }
                }
            }
            Action::Unlock { path, password } => {
                let secret = SecretString::new(password);
                match OpenVault::open(&path, &secret) {
                    Ok(open) => {
                        self.screen = Screen::Unlocked(Session::from_open(open));
                        self.status.info("Vault unlocked");
                    }
                    Err(Error::Authentication) => {
                        self.status.err("Incorrect master password or damaged file")
                    }
                    Err(e) => self.status.err(e.to_string()),
                }
            }
            Action::Save => {
                if let Screen::Unlocked(session) = &self.screen {
                    match session.open.save() {
                        Ok(()) => {
                            if let Screen::Unlocked(session) = &mut self.screen {
                                session.dirty = false;
                            }
                            self.status.info("Vault saved");
                        }
                        Err(e) => self.status.err(e.to_string()),
                    }
                }
            }
            Action::Lock => {
                let path = match &self.screen {
                    Screen::Unlocked(s) => s.open.path.display().to_string(),
                    Screen::Locked(s) => s.path.clone(),
                };
                self.lock(path);
            }
            Action::Copy(text) => match clipboard::copy_text(&text, Some(Duration::from_secs(30))) {
                Ok(()) => self.status.info("Copied · clipboard clears in 30s"),
                Err(e) => self.status.err(e.to_string()),
            }
            Action::Import(entries) => {
                if let Screen::Unlocked(session) = &mut self.screen {
                    let (added, skipped) = transfer::merge_entries(&mut session.open.vault, entries);
                    session.dirty = true;
                    match session.open.save() {
                        Ok(()) => {
                            session.dirty = false;
                            self.status.info(format!(
                                "Imported {added} login(s) · {skipped} duplicate(s) skipped"
                            ));
                        }
                        Err(e) => self.status.err(e.to_string()),
                    }
                }
            }
            Action::Status(msg, is_err) => {
                if is_err {
                    self.status.err(msg);
                } else {
                    self.status.info(msg);
                }
            }
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if let Screen::Unlocked(session) = &mut self.screen {
            session.draft.clear_secrets();
            if session.dirty {
                let _ = session.open.save();
            }
        }
        let _ = clipboard::clear();
    }
}

impl Session {
    fn from_open(open: OpenVault) -> Self {
        Self {
            open,
            filter: String::new(),
            nav: NavFilter::All,
            selected: None,
            draft: EntryDraft::blank(),
            editing: false,
            show_password: false,
            gen_len: 20,
            gen_lower: true,
            gen_upper: true,
            gen_digits: true,
            gen_symbols: true,
            dirty: false,
            confirm_delete: false,
        }
    }
}

fn default_vault_path() -> String {
    let mut path = PathBuf::from("vault.vault");
    if let Some(home) = std::env::var_os("USERPROFILE") {
        path = PathBuf::from(home).join("Documents").join("vault.vault");
    }
    path.display().to_string()
}

fn zeroize_string(value: &mut String) {
    value.zeroize();
    value.clear();
}
