use std::time::{SystemTime, UNIX_EPOCH};

use eframe::egui::{self, Align2, Color32, FontId, RichText, Sense};
use password_manager::generate_password;
use password_manager::transfer;
use uuid::Uuid;

use super::theme;
use super::{Action, EntryDraft, NavFilter, Session, StatusLine};

pub fn show(ctx: &egui::Context, session: &mut Session, status: &StatusLine) -> Action {
    let mut action = Action::None;

    egui::SidePanel::left("nav")
        .exact_width(216.0)
        .resizable(false)
        .frame(theme::nav_frame())
        .show(ctx, |ui| {
            nav_sidebar(ui, session, &mut action);
        });

    egui::SidePanel::left("list")
        .default_width(300.0)
        .min_width(240.0)
        .resizable(true)
        .frame(theme::list_frame())
        .show(ctx, |ui| {
            list_pane(ui, session, &mut action);
        });

    egui::CentralPanel::default()
        .frame(theme::detail_frame())
        .show(ctx, |ui| {
            detail_pane(ui, session, status, &mut action);
        });

    action
}

fn nav_sidebar(ui: &mut egui::Ui, session: &mut Session, action: &mut Action) {
    ui.label(
        RichText::new("Password Manager")
            .strong()
            .size(16.0)
            .color(Color32::WHITE),
    );
    ui.label(theme::muted("Local vault"));
    ui.add_space(16.0);

    ui.label(theme::section_label("VAULT"));
    ui.add_space(6.0);
    let total = session.open.vault.entries.len();
    if nav_item(ui, session.nav == NavFilter::All, "All items", Some(total)) {
        session.nav = NavFilter::All;
    }
    if nav_item(ui, session.nav == NavFilter::Recent, "Recent", None) {
        session.nav = NavFilter::Recent;
    }

    ui.add_space(18.0);
    ui.label(theme::section_label("TRANSFER"));
    ui.add_space(6.0);
    if ui
        .add_sized([ui.available_width(), 30.0], theme::ghost_button("Import CSV / ZIP"))
        .clicked()
    {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("CSV or ZIP", &["csv", "zip"])
            .pick_file()
        {
            match transfer::import_path(&path) {
                Ok(entries) => *action = Action::Import(entries),
                Err(e) => *action = Action::Status(e.to_string(), true),
            }
        }
    }
    if ui
        .add_sized([ui.available_width(), 30.0], theme::ghost_button("Export CSV"))
        .clicked()
    {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("CSV", &["csv"])
            .set_file_name("passwords.csv")
            .save_file()
        {
            match transfer::export_csv_file(&path, &session.open.vault) {
                Ok(()) => *action = Action::Status("Exported CSV (plaintext)".into(), false),
                Err(e) => *action = Action::Status(e.to_string(), true),
            }
        }
    }
    if ui
        .add_sized([ui.available_width(), 30.0], theme::ghost_button("Export ZIP"))
        .clicked()
    {
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("ZIP", &["zip"])
            .set_file_name("passwords.zip")
            .save_file()
        {
            match transfer::export_zip_file(&path, &session.open.vault) {
                Ok(()) => *action = Action::Status("Exported ZIP (plaintext CSV inside)".into(), false),
                Err(e) => *action = Action::Status(e.to_string(), true),
            }
        }
    }

    ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
        ui.add_space(8.0);
        if ui
            .add_sized([ui.available_width(), 34.0], theme::ghost_button("Lock"))
            .clicked()
        {
            *action = Action::Lock;
        }
        ui.add_space(6.0);
        if ui
            .add_sized([ui.available_width(), 34.0], theme::accent_button("Save vault"))
            .clicked()
        {
            *action = Action::Save;
        }
        if session.dirty {
            ui.label(RichText::new("Unsaved changes").color(theme::WARN).size(12.0));
        }
        ui.label(
            RichText::new(session.open.path.display().to_string())
                .color(theme::MUTED)
                .size(11.0),
        );
    });
}

fn nav_item(ui: &mut egui::Ui, selected: bool, label: &str, count: Option<usize>) -> bool {
    let fill = if selected {
        theme::ACCENT
    } else {
        Color32::TRANSPARENT
    };
    let text = if selected {
        Color32::from_rgb(28, 20, 48)
    } else {
        theme::TEXT
    };
    let mut clicked = false;
    let frame = egui::Frame::new()
        .fill(fill)
        .corner_radius(8)
        .inner_margin(egui::Margin::symmetric(10, 8));
    let response = frame
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(label).color(text).strong());
                if let Some(count) = count {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new(count.to_string()).color(text).size(12.0));
                    });
                }
            });
        })
        .response
        .interact(Sense::click());
    if response.hovered() && !selected {
        ui.painter().rect_filled(
            response.rect,
            8.0,
            theme::ROW_HOVER.gamma_multiply(0.5),
        );
    }
    if response.clicked() {
        clicked = true;
    }
    clicked
}

fn list_pane(ui: &mut egui::Ui, session: &mut Session, _action: &mut Action) {
    let mut new_clicked = false;
    // Allocate the New control first (right-to-left) so the search field cannot overlap it
    // and swallow clicks.
    ui.horizontal(|ui| {
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui
                .add_sized(
                    [36.0, 32.0],
                    egui::Button::new(RichText::new("+").strong().size(18.0))
                        .fill(theme::ACCENT_DEEP)
                        .corner_radius(18),
                )
                .on_hover_text("New login")
                .clicked()
            {
                new_clicked = true;
            }
            ui.add(
                egui::TextEdit::singleline(&mut session.filter)
                    .hint_text("Search vault")
                    .desired_width(ui.available_width())
                    .margin(egui::Margin::symmetric(10, 8)),
            );
        });
    });
    if new_clicked {
        session.selected = None;
        session.draft = EntryDraft::blank();
        session.editing = true;
        session.confirm_delete = false;
        session.show_password = false;
    }
    ui.add_space(8.0);

    let now = unix_now();
    let filter = session.filter.to_lowercase();
    let nav = session.nav;
    let mut rows: Vec<(Uuid, String, String)> = session
        .open
        .vault
        .entries
        .iter()
        .filter(|e| {
            let text_ok = filter.is_empty()
                || e.title.to_lowercase().contains(&filter)
                || e.username.to_lowercase().contains(&filter)
                || e.url.to_lowercase().contains(&filter);
            let recency_ok = match nav {
                NavFilter::All => true,
                NavFilter::Recent => now.saturating_sub(e.updated_at) < 14 * 24 * 3600,
            };
            text_ok && recency_ok
        })
        .map(|e| (e.id, e.title.clone(), e.username.clone()))
        .collect();

    if nav == NavFilter::Recent {
        rows.sort_by(|a, b| {
            let ta = session.open.vault.get(a.0).map(|e| e.updated_at).unwrap_or(0);
            let tb = session.open.vault.get(b.0).map(|e| e.updated_at).unwrap_or(0);
            tb.cmp(&ta)
        });
    }

    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            if rows.is_empty() {
                ui.add_space(24.0);
                ui.label(theme::muted("No logins match this filter"));
            }
            for (id, title, username) in rows {
                let selected = session.selected == Some(id);
                if !new_clicked && item_row(ui, id, &title, &username, selected) {
                    let draft = session.open.vault.get(id).map(EntryDraft::from_entry);
                    if let Some(draft) = draft {
                        session.selected = Some(id);
                        session.draft = draft;
                        session.editing = false;
                        session.confirm_delete = false;
                        session.show_password = false;
                    }
                }
            }
        });
}

fn item_row(ui: &mut egui::Ui, id: Uuid, title: &str, username: &str, selected: bool) -> bool {
    ui.push_id(id, |ui| {
        let size = egui::vec2(ui.available_width(), 52.0);
        let (rect, response) = ui.allocate_exact_size(size, Sense::click());
        let fill = if selected {
            theme::ROW_SELECTED
        } else if response.hovered() {
            theme::ROW_HOVER
        } else {
            Color32::TRANSPARENT
        };
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 10.0, fill);

        let avatar_center = egui::pos2(rect.left() + 25.0, rect.center().y);
        painter.circle_filled(avatar_center, 17.0, theme::avatar_color(title));
        let ch = title
            .chars()
            .next()
            .unwrap_or('?')
            .to_uppercase()
            .to_string();
        painter.text(
            avatar_center,
            Align2::CENTER_CENTER,
            ch,
            FontId::proportional(14.0),
            Color32::WHITE,
        );

        let label = if title.trim().is_empty() {
            "(untitled)"
        } else {
            title
        };
        let sub = if username.trim().is_empty() {
            "No username"
        } else {
            username
        };
        let text_x = rect.left() + 50.0;
        painter.text(
            egui::pos2(text_x, rect.center().y - 8.0),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(14.0),
            theme::TEXT,
        );
        painter.text(
            egui::pos2(text_x, rect.center().y + 10.0),
            Align2::LEFT_CENTER,
            sub,
            FontId::proportional(12.0),
            theme::MUTED,
        );

        response.clicked()
    })
    .inner
}

fn avatar(ui: &mut egui::Ui, title: &str) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(34.0, 34.0), Sense::hover());
    let color = theme::avatar_color(title);
    ui.painter().circle_filled(rect.center(), 17.0, color);
    let ch = title
        .chars()
        .next()
        .unwrap_or('?')
        .to_uppercase()
        .to_string();
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        ch,
        FontId::proportional(14.0),
        Color32::WHITE,
    );
}

fn detail_pane(ui: &mut egui::Ui, session: &mut Session, status: &StatusLine, action: &mut Action) {
    if !status.message.is_empty() {
        let color = if status.error { theme::DANGER } else { theme::OK };
        ui.colored_label(color, &status.message);
        ui.add_space(8.0);
    }

    let has_draft = session.selected.is_some() || session.editing;
    if !has_draft {
        ui.add_space(72.0);
        ui.vertical_centered(|ui| {
            ui.label(theme::muted("Select a login or press + to create one"));
        });
        return;
    }

    egui::ScrollArea::vertical().show(ui, |ui| {
        theme::card().show(ui, |ui| {
            ui.horizontal(|ui| {
                avatar(ui, &session.draft.title);
                ui.add_space(10.0);
                ui.vertical(|ui| {
                    if session.editing {
                        ui.add(
                            egui::TextEdit::singleline(&mut session.draft.title)
                                .hint_text("Title")
                                .desired_width(280.0),
                        );
                    } else {
                        let title = if session.draft.title.trim().is_empty() {
                            "New login"
                        } else {
                            session.draft.title.as_str()
                        };
                        ui.label(theme::heading(title));
                    }
                    ui.label(theme::muted("Login"));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if session.editing {
                        if ui.add(theme::accent_button("Save")).clicked() {
                            save_entry(session, action);
                        }
                    } else if ui.add(theme::accent_button("Edit")).clicked() {
                        session.editing = true;
                    }
                });
            });
        });

        ui.add_space(12.0);
        ui.label(theme::section_label("LOGIN CREDENTIALS"));
        ui.add_space(6.0);
        theme::card().show(ui, |ui| {
            credential_row(
                ui,
                "Username",
                &mut session.draft.username,
                session.editing,
                false,
                action,
            );
            ui.add_space(8.0);
            ui.separator();
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.label(theme::muted("Password"));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui
                        .add(theme::ghost_button("Copy"))
                        .on_hover_text("Copy password")
                        .clicked()
                    {
                        *action = Action::Copy(session.draft.password.clone());
                    }
                    let eye = if session.show_password { "Hide" } else { "Reveal" };
                    if ui.add(theme::ghost_button(eye)).clicked() {
                        session.show_password = !session.show_password;
                    }
                });
            });
            if session.editing {
                ui.add(
                    egui::TextEdit::singleline(&mut session.draft.password)
                        .password(!session.show_password)
                        .desired_width(f32::INFINITY),
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    ui.label(theme::muted("Length"));
                    ui.add(egui::Slider::new(&mut session.gen_len, 8..=64));
                });
                ui.horizontal(|ui| {
                    ui.checkbox(&mut session.gen_lower, "a-z");
                    ui.checkbox(&mut session.gen_upper, "A-Z");
                    ui.checkbox(&mut session.gen_digits, "0-9");
                    ui.checkbox(&mut session.gen_symbols, "Symbols");
                    if ui.add(theme::ghost_button("Generate")).clicked() {
                        session.draft.password = generate_password(
                            session.gen_len,
                            session.gen_lower,
                            session.gen_upper,
                            session.gen_digits,
                            session.gen_symbols,
                        );
                    }
                });
            } else {
                let shown = if session.show_password {
                    session.draft.password.clone()
                } else {
                    "••••••••••••".into()
                };
                ui.label(RichText::new(shown).monospace().color(theme::TEXT));
            }
        });

        ui.add_space(12.0);
        ui.label(theme::section_label("WEBSITE"));
        ui.add_space(6.0);
        theme::card().show(ui, |ui| {
            credential_row(
                ui,
                "URL",
                &mut session.draft.url,
                session.editing,
                false,
                action,
            );
            if !session.draft.url.is_empty() && !session.editing {
                ui.add_space(4.0);
                ui.hyperlink(&session.draft.url);
            }
        });

        ui.add_space(12.0);
        ui.label(theme::section_label("NOTES"));
        ui.add_space(6.0);
        theme::card().show(ui, |ui| {
            if session.editing {
                ui.add(
                    egui::TextEdit::multiline(&mut session.draft.notes)
                        .desired_width(f32::INFINITY)
                        .desired_rows(4)
                        .hint_text("Private notes"),
                );
            } else if session.draft.notes.trim().is_empty() {
                ui.label(theme::muted("No notes"));
            } else {
                ui.label(&session.draft.notes);
            }
        });

        if let Some(id) = session.selected {
            if let Some(entry) = session.open.vault.get(id) {
                ui.add_space(12.0);
                ui.label(theme::section_label("ITEM HISTORY"));
                ui.add_space(6.0);
                theme::card().show(ui, |ui| {
                    ui.label(theme::muted(format!(
                        "Last edited: {}",
                        format_unix(entry.updated_at)
                    )));
                    ui.label(theme::muted(format!(
                        "Created: {}",
                        format_unix(entry.created_at)
                    )));
                });
            }
        }

        ui.add_space(16.0);
        ui.horizontal(|ui| {
            if session.selected.is_some() {
                if session.confirm_delete {
                    ui.label(RichText::new("Delete this login?").color(theme::DANGER));
                    if ui.add(theme::danger_button("Confirm delete")).clicked() {
                        if let Some(id) = session.selected.take() {
                            session.open.vault.remove(id);
                            session.draft = EntryDraft::blank();
                            session.editing = false;
                            session.confirm_delete = false;
                            session.dirty = true;
                            if let Err(e) = session.open.save() {
                                *action = Action::Status(e.to_string(), true);
                            } else {
                                session.dirty = false;
                                *action = Action::Status("Entry deleted".into(), false);
                            }
                        }
                    }
                    if ui.add(theme::ghost_button("Cancel")).clicked() {
                        session.confirm_delete = false;
                    }
                } else if ui.add(theme::danger_button("Delete")).clicked() {
                    session.confirm_delete = true;
                }
            }
        });
    });
}

fn credential_row(
    ui: &mut egui::Ui,
    label: &str,
    value: &mut String,
    editing: bool,
    _password: bool,
    action: &mut Action,
) {
    ui.horizontal(|ui| {
        ui.label(theme::muted(label));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.add(theme::ghost_button("Copy")).clicked() {
                *action = Action::Copy(value.clone());
            }
        });
    });
    if editing {
        ui.add(egui::TextEdit::singleline(value).desired_width(f32::INFINITY));
    } else {
        let shown = if value.trim().is_empty() {
            "—"
        } else {
            value.as_str()
        };
        ui.label(RichText::new(shown).color(theme::TEXT));
    }
}

fn save_entry(session: &mut Session, action: &mut Action) {
    if session.draft.title.trim().is_empty() {
        *action = Action::Status("Title is required".into(), true);
        return;
    }
    let entry = session.draft.clone().into_entry();
    let id = entry.id;
    session.open.vault.upsert(entry);
    session.selected = Some(id);
    session.editing = false;
    session.dirty = true;
    if let Err(e) = session.open.save() {
        *action = Action::Status(e.to_string(), true);
    } else {
        session.dirty = false;
        *action = Action::Status("Entry saved".into(), false);
    }
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn format_unix(ts: u64) -> String {
    if ts == 0 {
        return "—".into();
    }
    let days = (ts / 86_400) as i32;
    let rem = ts % 86_400;
    let hour = rem / 3600;
    let min = (rem % 3600) / 60;
    let (y, m, d) = civil_from_days(days);
    format!("{y:04}-{m:02}-{d:02} {hour:02}:{min:02} UTC")
}

fn civil_from_days(z: i32) -> (i32, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u32;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe as i32 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    (y, m, d)
}
