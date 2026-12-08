use eframe::egui::{self, Color32, RichText};

use super::theme;
use super::{Action, LockState};

pub fn show(ctx: &egui::Context, state: &mut LockState) -> Action {
    let mut action = Action::None;

    egui::CentralPanel::default()
        .frame(egui::Frame::new().fill(theme::BG).inner_margin(egui::Margin::ZERO))
        .show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space((ui.available_height() * 0.12).min(80.0));
                theme::lock_card().show(ui, |ui| {
                    ui.set_width(460.0);

                    ui.vertical_centered(|ui| {
                        ui.label(
                            RichText::new("Password Manager")
                                .size(26.0)
                                .strong()
                                .color(Color32::WHITE),
                        );
                        ui.add_space(4.0);
                        ui.label(theme::muted("Local encrypted vault · Argon2id · AES-256-GCM-SIV"));
                    });
                    ui.add_space(18.0);

                    ui.horizontal(|ui| {
                        pill_tab(ui, "Unlock", !state.creating, || state.creating = false);
                        pill_tab(ui, "Create new", state.creating, || state.creating = true);
                    });
                    ui.add_space(16.0);

                    field_label(ui, "VAULT FILE");
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::TextEdit::singleline(&mut state.path)
                                .desired_width(312.0)
                                .hint_text(r"C:\Users\...\Documents\vault.vault")
                                .margin(egui::Margin::symmetric(10, 8)),
                        );
                        if ui.add(theme::ghost_button("Browse…")).clicked() {
                            let dialog = rfd::FileDialog::new().add_filter("Vault", &["vault"]);
                            let picked = if state.creating {
                                dialog.save_file()
                            } else {
                                dialog.pick_file()
                            };
                            if let Some(path) = picked {
                                state.path = path.display().to_string();
                            }
                        }
                    });

                    ui.add_space(10.0);
                    field_label(ui, "MASTER PASSWORD");
                    ui.add(
                        egui::TextEdit::singleline(&mut state.password)
                            .password(true)
                            .desired_width(f32::INFINITY)
                            .hint_text("Enter master password")
                            .margin(egui::Margin::symmetric(10, 8)),
                    );

                    if state.creating {
                        ui.add_space(10.0);
                        field_label(ui, "CONFIRM PASSWORD");
                        ui.add(
                            egui::TextEdit::singleline(&mut state.confirm)
                                .password(true)
                                .desired_width(f32::INFINITY)
                                .hint_text("Re-enter master password")
                                .margin(egui::Margin::symmetric(10, 8)),
                        );
                    }

                    ui.add_space(20.0);
                    let label = if state.creating {
                        "Create vault"
                    } else {
                        "Unlock"
                    };
                    if ui
                        .add_sized([ui.available_width(), 40.0], theme::accent_button(label))
                        .clicked()
                    {
                        action = submit(state);
                    }
                });
            });
        });

    if action.is_none() && ctx.input(|i| i.key_pressed(egui::Key::Enter)) && !state.password.is_empty()
    {
        action = submit(state);
    }

    action
}

fn submit(state: &mut LockState) -> Action {
    if state.creating {
        Action::Create {
            path: state.path.clone(),
            password: std::mem::take(&mut state.password),
            confirm: std::mem::take(&mut state.confirm),
        }
    } else {
        Action::Unlock {
            path: state.path.clone(),
            password: std::mem::take(&mut state.password),
        }
    }
}

fn field_label(ui: &mut egui::Ui, text: &str) {
    ui.label(theme::section_label(text));
    ui.add_space(4.0);
}

fn pill_tab(ui: &mut egui::Ui, label: &str, selected: bool, on_click: impl FnOnce()) {
    let fill = if selected {
        theme::ACCENT_DEEP
    } else {
        Color32::from_rgb(42, 40, 62)
    };
    let text = if selected {
        Color32::WHITE
    } else {
        theme::MUTED
    };
    let btn = egui::Button::new(RichText::new(label).color(text).strong())
        .fill(fill)
        .corner_radius(20)
        .min_size(egui::vec2(128.0, 32.0));
    if ui.add(btn).clicked() {
        on_click();
    }
}
