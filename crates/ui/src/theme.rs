//! Colours and sizes: dark, as a control room needs, with buttons big enough to hit
//! without looking.

use eframe::egui::{self, Color32, CornerRadius, FontId, Stroke, TextStyle, Vec2};

pub const BG: Color32 = Color32::from_rgb(10, 15, 23);
pub const CARD: Color32 = Color32::from_rgb(18, 27, 40);
pub const LINE: Color32 = Color32::from_rgb(38, 53, 74);
pub const KEY: Color32 = Color32::from_rgb(33, 47, 67);
pub const TEXT: Color32 = Color32::from_rgb(230, 237, 245);
pub const MUTED: Color32 = Color32::from_rgb(152, 168, 189);
pub const ACCENT: Color32 = Color32::from_rgb(76, 171, 223);
pub const RED: Color32 = Color32::from_rgb(205, 35, 35);
pub const BLUE: Color32 = Color32::from_rgb(30, 92, 128);
pub const WARN: Color32 = Color32::from_rgb(255, 181, 71);
pub const ERROR: Color32 = Color32::from_rgb(255, 120, 105);

pub fn apply(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    ctx.style_mut_of(egui::Theme::Dark, |s| {
        for (style, size) in [(TextStyle::Small, 12.0), (TextStyle::Body, 15.0), (TextStyle::Button, 15.0), (TextStyle::Heading, 20.0)] {
            s.text_styles.insert(style, FontId::proportional(size));
        }
        s.spacing.item_spacing = Vec2::splat(8.0);
        s.spacing.button_padding = Vec2::new(12.0, 6.0);
        s.spacing.interact_size = Vec2::new(40.0, 32.0);
        let v = &mut s.visuals;
        v.panel_fill = BG;
        v.window_fill = CARD;
        v.extreme_bg_color = BG;
        v.weak_text_color = Some(MUTED);
        v.selection.bg_fill = BLUE;
        v.selection.stroke = Stroke::new(1.0, Color32::WHITE);
        let w = &mut v.widgets;
        w.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
        w.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
        for (look, edge) in [(&mut w.inactive, LINE), (&mut w.hovered, ACCENT), (&mut w.active, ACCENT), (&mut w.open, ACCENT)] {
            look.bg_fill = KEY;
            look.weak_bg_fill = KEY;
            look.bg_stroke = Stroke::new(1.0, edge);
            look.fg_stroke = Stroke::new(1.5, TEXT);
            look.expansion = 0.0;
            look.corner_radius = CornerRadius::same(6);
        }
    });
}
