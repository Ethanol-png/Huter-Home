//! Hüter's colours and sizes for egui. The values are the Night theme in
//! `web/design-system/tokens.json`.

use std::sync::Arc;

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontId, Margin, Stroke, TextStyle, Vec2,
};

const BACKGROUND: Color32 = Color32::from_rgb(0x0B, 0x0B, 0x0C);
const PANEL: Color32 = Color32::from_rgb(0x16, 0x16, 0x19);
const CARD: Color32 = Color32::from_rgb(0x1A, 0x1A, 0x1E);
const RAISED: Color32 = Color32::from_rgb(0x1E, 0x1E, 0x22);
const BORDER: Color32 = Color32::from_rgb(0x2B, 0x2B, 0x30);
const BORDER_STRONG: Color32 = Color32::from_rgb(0x77, 0x77, 0x7F);
const TEXT: Color32 = Color32::WHITE;
/// Quieter text.
pub const TEXT_2: Color32 = Color32::from_rgb(0xC9, 0xC9, 0xCC);
/// Yellow, for the main button and the focus ring.
pub const ACCENT: Color32 = Color32::from_rgb(0xFF, 0xD4, 0x00);
const ON_ACCENT: Color32 = Color32::from_rgb(0x0B, 0x0B, 0x0C);
/// Text that says something went wrong.
pub const DANGER_TEXT: Color32 = Color32::from_rgb(0xFF, 0x8A, 0x84);

/// The app's own font, from `web/design-system`. Letters it doesn't have, such
/// as those in the names of files, come from the fonts of the PC.
fn fonts() -> FontDefinitions {
    let mut fonts = FontDefinitions::empty();
    let inter = FontData::from_static(include_bytes!("../fonts/inter-latin.ttf"));
    fonts.font_data.insert("Inter".into(), Arc::new(inter));
    for family in fonts.families.values_mut() {
        family.push("Inter".into());
    }
    fonts
}

/// Applies the look to every window.
pub fn apply(ctx: &egui::Context) {
    ctx.set_fonts(fonts());
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|style| {
        style.text_styles = [
            (TextStyle::Heading, FontId::proportional(24.0)),
            (TextStyle::Body, FontId::proportional(16.0)),
            (TextStyle::Button, FontId::proportional(16.0)),
            (TextStyle::Small, FontId::proportional(14.0)),
            (TextStyle::Monospace, FontId::monospace(16.0)),
        ]
        .into();
        style.spacing.item_spacing = Vec2::new(12.0, 10.0);
        style.spacing.button_padding = Vec2::new(16.0, 9.0);
        style.spacing.interact_size.y = 36.0;

        let visuals = &mut style.visuals;
        visuals.panel_fill = BACKGROUND;
        visuals.window_fill = CARD;
        visuals.extreme_bg_color = PANEL;
        visuals.faint_bg_color = PANEL;
        visuals.selection.bg_fill = Color32::from_rgb(0x2A, 0x62, 0xF0);
        visuals.selection.stroke = Stroke::new(2.0, ACCENT);
        let widgets = &mut visuals.widgets;
        for (widget, fill, border) in [
            (&mut widgets.noninteractive, CARD, BORDER),
            (&mut widgets.inactive, PANEL, BORDER_STRONG),
            (&mut widgets.hovered, RAISED, BORDER_STRONG),
            (&mut widgets.active, RAISED, ACCENT),
            (&mut widgets.open, RAISED, BORDER_STRONG),
        ] {
            widget.bg_fill = fill;
            widget.weak_bg_fill = fill;
            widget.bg_stroke = Stroke::new(1.5, border);
            widget.fg_stroke = Stroke::new(1.5, TEXT);
            widget.corner_radius = CornerRadius::same(10);
            widget.expansion = 0.0;
        }
    });
}

/// The yellow button for the next step.
pub fn main_button(text: &str) -> egui::Button<'_> {
    egui::Button::new(egui::RichText::new(text).color(ON_ACCENT).strong())
        .fill(ACCENT)
        .stroke(Stroke::NONE)
}

/// A rounded card around `contents`.
pub fn card<R>(ui: &mut egui::Ui, contents: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::Frame::new()
        .fill(CARD)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(Margin::same(24))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            contents(ui)
        })
        .inner
}
