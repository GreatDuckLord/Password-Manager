use eframe::egui::{self, Color32, CornerRadius, Margin, Stroke, Style, Visuals};

pub const BG: Color32 = Color32::from_rgb(16, 14, 24);
pub const NAV: Color32 = Color32::from_rgb(22, 20, 34);
pub const LIST: Color32 = Color32::from_rgb(28, 26, 44);
pub const PANEL: Color32 = Color32::from_rgb(20, 18, 32);
pub const CARD: Color32 = Color32::from_rgb(36, 34, 54);
pub const CARD_STROKE: Color32 = Color32::from_rgb(58, 54, 82);
pub const ACCENT: Color32 = Color32::from_rgb(167, 139, 250);
pub const ACCENT_DEEP: Color32 = Color32::from_rgb(124, 92, 232);
pub const TEXT: Color32 = Color32::from_rgb(236, 234, 246);
pub const MUTED: Color32 = Color32::from_rgb(154, 150, 176);
pub const DANGER: Color32 = Color32::from_rgb(242, 122, 132);
pub const OK: Color32 = Color32::from_rgb(146, 214, 168);
pub const WARN: Color32 = Color32::from_rgb(232, 186, 96);
pub const ROW_HOVER: Color32 = Color32::from_rgb(46, 42, 70);
pub const ROW_SELECTED: Color32 = Color32::from_rgb(74, 58, 122);

pub fn apply(ctx: &egui::Context) {
    let mut visuals = Visuals::dark();
    visuals.dark_mode = true;
    visuals.panel_fill = BG;
    visuals.window_fill = CARD;
    visuals.extreme_bg_color = Color32::from_rgb(14, 12, 22);
    visuals.faint_bg_color = Color32::from_rgb(32, 30, 48);
    visuals.override_text_color = Some(TEXT);
    visuals.hyperlink_color = ACCENT;
    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(167, 139, 250, 70);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, MUTED);
    visuals.widgets.inactive.bg_fill = Color32::from_rgb(42, 40, 62);
    visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(42, 40, 62);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(8);
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(58, 52, 88);
    visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(58, 52, 88);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, TEXT);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(8);
    visuals.widgets.active.bg_fill = ACCENT_DEEP;
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    visuals.widgets.active.corner_radius = CornerRadius::same(8);
    visuals.widgets.open.bg_fill = CARD;
    visuals.widgets.open.corner_radius = CornerRadius::same(8);
    ctx.set_visuals(visuals);

    let mut style = Style {
        visuals: ctx.style().visuals.clone(),
        ..(*ctx.style()).clone()
    };
    style.spacing.item_spacing = egui::vec2(10.0, 8.0);
    style.spacing.button_padding = egui::vec2(12.0, 7.0);
    style.spacing.window_margin = Margin::same(0);
    style.spacing.indent = 12.0;
    ctx.set_style(style);
}

pub fn nav_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(NAV)
        .inner_margin(Margin::symmetric(14, 16))
        .stroke(Stroke::NONE)
}

pub fn list_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(LIST)
        .inner_margin(Margin::symmetric(12, 12))
}

pub fn detail_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(PANEL)
        .inner_margin(Margin::symmetric(22, 18))
}

pub fn card() -> egui::Frame {
    egui::Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1.0_f32, CARD_STROKE))
        .corner_radius(12)
        .inner_margin(Margin::symmetric(16, 14))
}

pub fn lock_card() -> egui::Frame {
    egui::Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1.0_f32, CARD_STROKE))
        .corner_radius(16)
        .inner_margin(Margin::symmetric(28, 24))
        .shadow(egui::Shadow {
            offset: [0, 12],
            blur: 28,
            spread: 0,
            color: Color32::from_black_alpha(90),
        })
}

pub fn accent_button(label: &str) -> egui::Button<'static> {
    egui::Button::new(egui::RichText::new(label.to_owned()).strong().color(Color32::WHITE))
        .fill(ACCENT_DEEP)
        .corner_radius(10)
        .min_size(egui::vec2(0.0, 36.0))
}

pub fn ghost_button(label: &str) -> egui::Button<'static> {
    egui::Button::new(egui::RichText::new(label.to_owned()).color(TEXT))
        .fill(Color32::from_rgb(46, 42, 66))
        .corner_radius(10)
        .min_size(egui::vec2(0.0, 32.0))
}

pub fn danger_button(label: &str) -> egui::Button<'static> {
    egui::Button::new(egui::RichText::new(label.to_owned()).color(Color32::WHITE))
        .fill(Color32::from_rgb(160, 56, 72))
        .corner_radius(10)
}

pub fn muted(text: impl Into<String>) -> egui::RichText {
    egui::RichText::new(text.into()).color(MUTED).size(13.0)
}

pub fn heading(text: impl Into<String>) -> egui::RichText {
    egui::RichText::new(text.into())
        .color(TEXT)
        .size(22.0)
        .strong()
}

pub fn section_label(text: impl Into<String>) -> egui::RichText {
    egui::RichText::new(text.into())
        .color(MUTED)
        .size(12.0)
        .strong()
}

pub fn avatar_color(seed: &str) -> Color32 {
    let hash = seed.bytes().fold(0u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
    let palette = [
        Color32::from_rgb(92, 78, 168),
        Color32::from_rgb(70, 110, 186),
        Color32::from_rgb(186, 82, 110),
        Color32::from_rgb(56, 140, 122),
        Color32::from_rgb(176, 120, 64),
        Color32::from_rgb(120, 88, 176),
    ];
    palette[(hash as usize) % palette.len()]
}
