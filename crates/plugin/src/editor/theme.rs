//! The look: a purple primary scale in the style of Bootstrap's color system, dark surfaces with
//! a slight purple tint, and the seven degree colors taken from the same family of hues.

use egui::epaint::Shadow;
use egui::style::{Selection, WidgetVisuals, Widgets};
use egui::{Color32, CornerRadius, FontFamily, FontId, Margin, Stroke, TextStyle, Visuals};

/// Purple scale, light to dark. `PURPLE[4]` (#6f42c1) is the primary color.
pub const PURPLE: [Color32; 9] = [
    Color32::from_rgb(0xE2, 0xD9, 0xF3), // 100
    Color32::from_rgb(0xC5, 0xB3, 0xE6), // 200
    Color32::from_rgb(0xA9, 0x8E, 0xDA), // 300
    Color32::from_rgb(0x8C, 0x68, 0xCD), // 400
    Color32::from_rgb(0x6F, 0x42, 0xC1), // 500
    Color32::from_rgb(0x59, 0x35, 0x9A), // 600
    Color32::from_rgb(0x43, 0x28, 0x74), // 700
    Color32::from_rgb(0x2C, 0x1A, 0x4D), // 800
    Color32::from_rgb(0x16, 0x0D, 0x27), // 900
];

pub const PRIMARY: Color32 = PURPLE[4];
pub const PRIMARY_HOVER: Color32 = PURPLE[3];

/// Surfaces, darkest first.
pub const BG: Color32 = Color32::from_rgb(0x0F, 0x0E, 0x14);
pub const SURFACE: Color32 = Color32::from_rgb(0x16, 0x14, 0x1D);
pub const SURFACE_2: Color32 = Color32::from_rgb(0x1E, 0x1B, 0x28);
pub const SURFACE_3: Color32 = Color32::from_rgb(0x28, 0x24, 0x36);
pub const BORDER: Color32 = Color32::from_rgb(0x32, 0x2D, 0x42);

pub const TEXT: Color32 = Color32::from_rgb(0xEC, 0xE9, 0xF4);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(0xA3, 0x9D, 0xB8);
pub const TEXT_FAINT: Color32 = Color32::from_rgb(0x6E, 0x68, 0x84);

pub const SUCCESS: Color32 = Color32::from_rgb(0x19, 0x87, 0x54);
pub const DANGER: Color32 = Color32::from_rgb(0xDC, 0x35, 0x45);
pub const WARNING: Color32 = Color32::from_rgb(0xFF, 0xC1, 0x07);
pub const INFO: Color32 = Color32::from_rgb(0x0D, 0xCA, 0xF0);

/// The cursor and the playhead.
pub const CURSOR: Color32 = INFO;
pub const PLAYHEAD: Color32 = WARNING;

/// Colors for scale degrees 1-7: red, orange, yellow, green, blue, indigo, pink.
pub const DEGREE_COLORS: [Color32; 7] = [
    Color32::from_rgb(0xDC, 0x35, 0x45),
    Color32::from_rgb(0xFD, 0x7E, 0x14),
    Color32::from_rgb(0xFF, 0xC1, 0x07),
    Color32::from_rgb(0x19, 0x87, 0x54),
    Color32::from_rgb(0x0D, 0x6E, 0xFD),
    Color32::from_rgb(0x66, 0x10, 0xF2),
    Color32::from_rgb(0xD6, 0x33, 0x84),
];

pub fn degree_color(degree: u8) -> Color32 {
    DEGREE_COLORS[(degree.clamp(1, 7) - 1) as usize]
}

/// Text color that reads on a degree color.
pub fn degree_text(degree: u8) -> Color32 {
    if degree == 3 {
        Color32::from_rgb(0x2B, 0x22, 0x00)
    } else {
        Color32::WHITE
    }
}

/// Mix two colors; `t` = 0 gives `a`, 1 gives `b`.
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgb(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()))
}

pub fn with_alpha(c: Color32, a: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}

/// Corner radius used for controls.
pub const RADIUS: u8 = 6;

fn widget(bg: Color32, stroke: Color32, fg: Color32) -> WidgetVisuals {
    WidgetVisuals {
        bg_fill: bg,
        weak_bg_fill: bg,
        bg_stroke: Stroke::new(1.0, stroke),
        corner_radius: CornerRadius::same(RADIUS),
        fg_stroke: Stroke::new(1.0, fg),
        expansion: 0.0,
    }
}

/// Install the theme and text sizes.
pub fn apply(ctx: &egui::Context) {
    let mut v = Visuals::dark();
    v.dark_mode = true;
    v.override_text_color = None;
    v.panel_fill = SURFACE;
    v.window_fill = SURFACE_2;
    v.extreme_bg_color = BG;
    v.faint_bg_color = SURFACE_2;
    v.code_bg_color = SURFACE_3;
    v.window_stroke = Stroke::new(1.0, BORDER);
    v.window_corner_radius = CornerRadius::same(10);
    v.menu_corner_radius = CornerRadius::same(8);
    v.window_shadow = Shadow {
        offset: [0, 6],
        blur: 18,
        spread: 0,
        color: Color32::from_black_alpha(110),
    };
    v.popup_shadow = Shadow {
        offset: [0, 4],
        blur: 12,
        spread: 0,
        color: Color32::from_black_alpha(100),
    };
    v.hyperlink_color = PURPLE[2];
    v.selection = Selection {
        bg_fill: PRIMARY,
        stroke: Stroke::new(1.0, PURPLE[0]),
    };
    v.widgets = Widgets {
        noninteractive: widget(SURFACE, BORDER, TEXT_MUTED),
        inactive: widget(SURFACE_2, SURFACE_3, TEXT),
        hovered: widget(SURFACE_3, PURPLE[5], TEXT),
        active: widget(PURPLE[6], PURPLE[4], Color32::WHITE),
        open: widget(SURFACE_3, PURPLE[5], TEXT),
    };
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
    v.text_cursor.stroke = Stroke::new(2.0, PURPLE[2]);
    v.error_fg_color = Color32::from_rgb(0xF1, 0x8B, 0x95);
    v.warn_fg_color = WARNING;
    ctx.set_visuals(v);

    ctx.all_styles_mut(|style| {
        use FontFamily::{Monospace, Proportional};
        style.text_styles = [
            (TextStyle::Heading, FontId::new(17.0, Proportional)),
            (TextStyle::Body, FontId::new(13.5, Proportional)),
            (TextStyle::Button, FontId::new(13.5, Proportional)),
            (TextStyle::Small, FontId::new(11.0, Proportional)),
            (TextStyle::Monospace, FontId::new(12.5, Monospace)),
        ]
        .into();
        let s = &mut style.spacing;
        s.item_spacing = egui::vec2(8.0, 6.0);
        s.button_padding = egui::vec2(10.0, 4.0);
        s.interact_size = egui::vec2(28.0, 26.0);
        s.menu_margin = Margin::same(6);
        s.window_margin = Margin::same(12);
        s.combo_width = 80.0;
        s.scroll.floating = true;
        s.scroll.bar_width = 8.0;
        style.interaction.tooltip_delay = 0.35;
    });
}
