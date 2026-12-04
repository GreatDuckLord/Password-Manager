#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, RichText, Ui};
use password_manager::clipboard;
use password_manager::crypto::SecretString;
use password_manager::vault::{Entry, OpenVault};
use password_manager::{generate_password, Error};
use uuid::Uuid;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([980.0, 640.0])
            .with_min_inner_size([760.0, 480.0])
            .with_title("Password Manager"),
        ..Default::default()
    };

    eframe::run_native(
        "Password Manager",
        options,
        Box::new(|cc| {
            cc.egui_ctx.set_visuals(egui::Visuals::dark());
            apply_style(&cc.egui_ctx);
            Ok(Box::new(App::new()))
        }),
    )
}

fn apply_style(ctx: &egui::Context) {
    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.button_padding = egui::vec2(10.0, 6.0);
    ctx.set_style(style);
}

struct App {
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
    selected: Option<Uuid>,
    draft: EntryDraft,
    show_password: bool,
    gen_len: usize,
    gen_lower: bool,
    gen_upper: bool,
    gen_digits: bool,
    gen_symbols: bool,
    dirty: bool,
    confirm_delete: bool,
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

impl App {
    fn new() -> Self {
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
        ctx.set_visuals(egui::Visuals::dark());
        self.status.tick();

        egui::TopBottomPanel::top("top").show(ctx, |ui| {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.heading("Password Manager");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if let Screen::Unlocked(session) = &self.screen {
                        ui.label(
                            RichText::new(session.open.path.display().to_string())
                                .small()
                                .color(Color32::from_gray(160)),
                        );
                    }
                });
            });
            ui.add_space(4.0);
        });

        egui::TopBottomPanel::bottom("status").show(ctx, |ui| {
            ui.horizontal(|ui| {
                if !self.status.message.is_empty() {
                    let color = if self.status.error {
                        Color32::from_rgb(255, 120, 120)
                    } else {
                        Color32::from_rgb(160, 220, 170)
                    };
                    ui.colored_label(color, &self.status.message);
                } else {
                    ui.weak("Local vault · Argon2id · AES-256-GCM-SIV");
                }
            });
        });

        let mut next_action = Action::None;
        match &mut self.screen {
            Screen::Locked(state) => {
                egui::CentralPanel::default().show(ctx, |ui| {
                    next_action = lock_ui(ui, state);
                });
            }
            Screen::Unlocked(session) => {
                next_action = unlocked_ui(ctx, session);
            }
        }

        match next_action {
            Action::None => {}
            Action::Create { path, password, confirm } => {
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
                        Ok(()) => self.status.info("Vault saved"),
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
            },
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
    Status(String, bool),
}

impl Session {
    fn from_open(open: OpenVault) -> Self {
        Self {
            open,
            filter: String::new(),
            selected: None,
            draft: EntryDraft::blank(),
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

fn lock_ui(ui: &mut Ui, state: &mut LockState) -> Action {
    let mut action = Action::None;

    ui.vertical_centered(|ui| {
        ui.add_space(48.0);
        ui.label(RichText::new("Unlock or create a vault").size(22.0));
        ui.add_space(16.0);
    });

    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.set_max_width(520.0);
        ui.horizontal(|ui| {
            ui.label("Vault file");
            ui.add(egui::TextEdit::singleline(&mut state.path).desired_width(340.0));
            if ui.button("Browse…").clicked() {
                if let Some(path) = rfd::FileDialog::new()
                    .add_filter("Vault", &["vault"])
                    .save_file()
                {
                    state.path = path.display().to_string();
                }
            }
        });

        ui.horizontal(|ui| {
            ui.selectable_value(&mut state.creating, false, "Unlock");
            ui.selectable_value(&mut state.creating, true, "Create new");
        });

        ui.label("Master password");
        ui.add(
            egui::TextEdit::singleline(&mut state.password)
                .password(true)
                .desired_width(480.0),
        );

        if state.creating {
            ui.label("Confirm master password");
            ui.add(
                egui::TextEdit::singleline(&mut state.confirm)
                    .password(true)
                    .desired_width(480.0),
            );
            if ui.button("Create vault").clicked() {
                action = Action::Create {
                    path: state.path.clone(),
                    password: std::mem::take(&mut state.password),
                    confirm: std::mem::take(&mut state.confirm),
                };
            }
        } else if ui.button("Unlock").clicked() {
            action = Action::Unlock {
                path: state.path.clone(),
                password: std::mem::take(&mut state.password),
            };
        }
    });

    action
}

fn unlocked_ui(ctx: &egui::Context, session: &mut Session) -> Action {
    let mut action = Action::None;

    egui::SidePanel::left("list")
        .resizable(true)
        .default_width(260.0)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut session.filter)
                        .hint_text("Search…")
                        .desired_width(160.0),
                );
                if ui.button("New").clicked() {
                    session.selected = None;
                    session.draft = EntryDraft::blank();
                    session.confirm_delete = false;
                    session.show_password = false;
                }
            });
            ui.separator();

            let filter = session.filter.to_lowercase();
            let ids: Vec<(Uuid, String)> = session
                .open
                .vault
                .entries
                .iter()
                .filter(|e| {
                    filter.is_empty()
                        || e.title.to_lowercase().contains(&filter)
                        || e.username.to_lowercase().contains(&filter)
                        || e.url.to_lowercase().contains(&filter)
                })
                .map(|e| (e.id, e.title.clone()))
                .collect();

            egui::ScrollArea::vertical().show(ui, |ui| {
                for (id, title) in ids {
                    let selected = session.selected == Some(id);
                    let label = if title.trim().is_empty() {
                        "(untitled)"
                    } else {
                        title.as_str()
                    };
                    if ui.selectable_label(selected, label).clicked() {
                        if let Some(entry) = session.open.vault.get(id) {
                            session.selected = Some(id);
                            session.draft = EntryDraft::from_entry(entry);
                            session.confirm_delete = false;
                            session.show_password = false;
                        }
                    }
                }
            });
        });

    egui::CentralPanel::default().show(ctx, |ui| {
        ui.horizontal(|ui| {
            if ui.button("Save vault").clicked() {
                action = Action::Save;
                session.dirty = false;
            }
            if ui.button("Lock").clicked() {
                action = Action::Lock;
            }
            if session.dirty {
                ui.colored_label(Color32::from_rgb(230, 180, 80), "Unsaved changes");
            }
        });
        ui.separator();

        ui.label("Title");
        ui.text_edit_singleline(&mut session.draft.title);
        ui.label("Username");
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut session.draft.username).desired_width(360.0));
            if ui.button("Copy").clicked() {
                action = Action::Copy(session.draft.username.clone());
            }
        });
        ui.label("Password");
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut session.draft.password)
                    .password(!session.show_password)
                    .desired_width(360.0),
            );
            ui.checkbox(&mut session.show_password, "Show");
            if ui.button("Copy").clicked() {
                action = Action::Copy(session.draft.password.clone());
            }
        });

        ui.horizontal(|ui| {
            ui.label("Length");
            ui.add(egui::Slider::new(&mut session.gen_len, 8..=64));
            ui.checkbox(&mut session.gen_lower, "a-z");
            ui.checkbox(&mut session.gen_upper, "A-Z");
            ui.checkbox(&mut session.gen_digits, "0-9");
            ui.checkbox(&mut session.gen_symbols, "Symbols");
            if ui.button("Generate").clicked() {
                session.draft.password = generate_password(
                    session.gen_len,
                    session.gen_lower,
                    session.gen_upper,
                    session.gen_digits,
                    session.gen_symbols,
                );
            }
        });

        ui.label("URL");
        ui.text_edit_singleline(&mut session.draft.url);
        ui.label("Notes");
        ui.add(
            egui::TextEdit::multiline(&mut session.draft.notes)
                .desired_width(f32::INFINITY)
                .desired_rows(6),
        );

        ui.horizontal(|ui| {
            if ui.button("Save entry").clicked() {
                if session.draft.title.trim().is_empty() {
                    action = Action::Status("Title is required".into(), true);
                } else {
                    let entry = session.draft.clone().into_entry();
                    let id = entry.id;
                    session.open.vault.upsert(entry);
                    session.selected = Some(id);
                    session.dirty = true;
                    if let Err(e) = session.open.save() {
                        action = Action::Status(e.to_string(), true);
                    } else {
                        session.dirty = false;
                        action = Action::Status("Entry saved".into(), false);
                    }
                }
            }

            if session.selected.is_some() {
                if session.confirm_delete {
                    ui.colored_label(Color32::from_rgb(255, 140, 140), "Delete this entry?");
                    if ui.button("Confirm delete").clicked() {
                        if let Some(id) = session.selected.take() {
                            session.open.vault.remove(id);
                            session.draft = EntryDraft::blank();
                            session.confirm_delete = false;
                            session.dirty = true;
                            if let Err(e) = session.open.save() {
                                action = Action::Status(e.to_string(), true);
                            } else {
                                session.dirty = false;
                                action = Action::Status("Entry deleted".into(), false);
                            }
                        }
                    }
                    if ui.button("Cancel").clicked() {
                        session.confirm_delete = false;
                    }
                } else if ui.button("Delete").clicked() {
                    session.confirm_delete = true;
                }
            }
        });
    });

    action
}

fn default_vault_path() -> String {
    let mut path = PathBuf::from("vault.vault");
    if let Some(home) = std::env::var_os("USERPROFILE") {
        path = PathBuf::from(home).join("Documents").join("vault.vault");
    }
    path.display().to_string()
}

fn zeroize_string(value: &mut String) {
    use zeroize::Zeroize;
    value.zeroize();
    value.clear();
}
