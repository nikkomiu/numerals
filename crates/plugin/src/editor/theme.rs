//! The look, as a [`Theme`]: an accent scale, dark surfaces, the seven chord colours and the
//! melody rows' colours, with global saturation and brightness, glass opacity, grid shading and
//! animation speed. Presets are in [`Theme::PRESETS`]; the user's own is saved with the layout.
//!
//! Colours are read through functions (`text()`, `purple(4)`, `degree_color(1)`) from the
//! palette set by [`set_theme`], so a change shows on the next frame.

use egui::epaint::Shadow;
use egui::style::{Selection, WidgetVisuals, Widgets};
use egui::{Color32, CornerRadius, FontFamily, FontId, Margin, Stroke, TextStyle, Visuals};

pub use crate::look::{Rgb, Theme};

/// The colours in use, with saturation and brightness applied.
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    purple: [Color32; 9],
    bg: Color32,
    surface: Color32,
    surface_2: Color32,
    surface_3: Color32,
    border: Color32,
    text: Color32,
    text_muted: Color32,
    text_faint: Color32,
    success: Color32,
    danger: Color32,
    danger_bright: Color32,
    warning: Color32,
    cursor: Color32,
    playhead: Color32,
    hover_palette: Color32,
    hover_main: Color32,
    chords: [Color32; 7],
    melody: [Color32; 7],
    lanes: [Color32; 10],
    overlay_opacity: f32,
    shading: f32,
    animation: f32,
    dark_piano: bool,
}

/// Saturation and brightness, in HSV.
fn adjust(c: Color32, sat: f32, bri: f32) -> Color32 {
    if (sat - 1.0).abs() < 1e-3 && (bri - 1.0).abs() < 1e-3 {
        return c;
    }
    let [r, g, b] = [c.r(), c.g(), c.b()].map(|x| x as f32 / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let h = if d == 0.0 {
        0.0
    } else if max == r {
        ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        (b - r) / d + 2.0
    } else {
        (r - g) / d + 4.0
    };
    let s = if max == 0.0 { 0.0 } else { d / max };
    let (s, v) = ((s * sat).clamp(0.0, 1.0), (max * bri).clamp(0.0, 1.0));
    let c2 = v * s;
    let x = c2 * (1.0 - (h.rem_euclid(2.0) - 1.0).abs());
    let (r, g, b) = match h as u32 {
        0 => (c2, x, 0.0),
        1 => (x, c2, 0.0),
        2 => (0.0, c2, x),
        3 => (0.0, x, c2),
        4 => (x, 0.0, c2),
        _ => (c2, 0.0, x),
    };
    let m = v - c2;
    let u = |x: f32| ((x + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgba_unmultiplied(u(r), u(g), u(b), c.a())
}

impl Palette {
    pub fn from_theme(t: &Theme) -> Self {
        let (sat, bri) = (t.saturation.clamp(0.0, 2.0), t.brightness.clamp(0.5, 1.5));
        let a = |c: Rgb| adjust(c.0, sat, bri);
        let accent = a(t.accent);
        // Light to dark, the accent in the middle, like the original purple scale.
        let purple = [0.8, 0.6, 0.4, 0.2, 0.0, -0.2, -0.4, -0.6, -0.8].map(|k: f32| {
            if k >= 0.0 {
                mix(accent, Color32::WHITE, k)
            } else {
                mix(accent, Color32::BLACK, -k)
            }
        });
        let chords = t.chords.map(a);
        let melody = t.melody.map(|m| m.map(a)).unwrap_or(chords);
        let lanes = [
            chords[0],
            chords[1],
            chords[2],
            chords[3],
            a(Rgb::new(0x20, 0xC9, 0x97)),
            a(Rgb::new(0x0D, 0xCA, 0xF0)),
            chords[4],
            chords[5],
            a(Rgb::new(0x9B, 0x6B, 0xFF)),
            chords[6],
        ];
        let danger = a(t.danger);
        Palette {
            purple,
            bg: a(t.background),
            surface: a(t.surface),
            surface_2: a(t.surface_2),
            surface_3: a(t.surface_3),
            border: a(t.border),
            text: a(t.text),
            text_muted: a(t.text_muted),
            text_faint: a(t.text_faint),
            success: a(t.success),
            danger,
            danger_bright: mix(danger, Color32::WHITE, 0.25),
            warning: a(t.warning),
            cursor: a(t.cursor),
            playhead: a(t.playhead),
            hover_palette: a(t.hover_palette),
            hover_main: a(t.hover_main),
            chords,
            melody,
            lanes,
            overlay_opacity: t.overlay_opacity.clamp(0.3, 1.0),
            shading: t.shading.clamp(0.0, 2.0),
            animation: t.animation.clamp(0.0, 2.0),
            dark_piano: t.dark_piano(),
        }
    }
}

thread_local! {
    static PALETTE: std::cell::Cell<Palette> =
        std::cell::Cell::new(Palette::from_theme(&Theme::numerals()));
}

/// Use a theme from now on (on this thread, the UI thread).
pub fn set_theme(t: &Theme) {
    PALETTE.with(|p| p.set(Palette::from_theme(t)));
}

fn pal() -> Palette {
    PALETTE.with(|p| p.get())
}

/// The accent scale, light (0) to dark (8). `purple(4)` is the primary colour.
pub fn purple(i: usize) -> Color32 {
    pal().purple[i.min(8)]
}
pub fn primary() -> Color32 {
    purple(4)
}
pub fn primary_hover() -> Color32 {
    purple(3)
}
/// Surfaces, darkest first.
pub fn bg() -> Color32 {
    pal().bg
}
pub fn surface() -> Color32 {
    pal().surface
}
pub fn surface_2() -> Color32 {
    pal().surface_2
}
pub fn surface_3() -> Color32 {
    pal().surface_3
}
pub fn border() -> Color32 {
    pal().border
}
pub fn text() -> Color32 {
    pal().text
}
pub fn text_muted() -> Color32 {
    pal().text_muted
}
pub fn text_faint() -> Color32 {
    pal().text_faint
}
pub fn success() -> Color32 {
    pal().success
}
pub fn danger() -> Color32 {
    pal().danger
}
/// The brighter red of Stop and Record.
pub fn danger_bright() -> Color32 {
    pal().danger_bright
}
pub fn warning() -> Color32 {
    pal().warning
}
/// The cursor.
pub fn cursor() -> Color32 {
    pal().cursor
}
/// The playhead.
pub fn playhead() -> Color32 {
    pal().playhead
}
/// The ring colour of a palette hover.
pub fn hover_palette() -> Color32 {
    pal().hover_palette
}
/// The ring colour of a hover in the main area (chord staff and melody grid).
pub fn hover_main() -> Color32 {
    pal().hover_main
}
/// Colours a lane can be given (the chord colours, then a few more).
pub fn lane_colors() -> [Color32; 10] {
    pal().lanes
}
/// The inspector's fill: more solid than other glass, so what is behind it shows less.
pub fn inspector_alpha() -> u8 {
    ((1.0 - (1.0 - pal().overlay_opacity) * 0.5) * 255.0).round() as u8
}
/// Whether the piano is drawn with dark keys.
pub fn dark_piano() -> bool {
    pal().dark_piano
}
/// Scale a shading alpha by the theme's shading strength.
pub fn shade(alpha: u8) -> u8 {
    (alpha as f32 * pal().shading).round().clamp(0.0, 255.0) as u8
}
/// Scale an animation time by the theme's speed; 0 when animations are off.
pub fn anim(seconds: f32) -> f32 {
    let speed = pal().animation;
    // Twice as fast as first drawn: the interface should answer quickly.
    if speed < 0.05 {
        0.0
    } else {
        seconds / (speed * 2.0)
    }
}

/// A lane's colour: the one picked for it, or the lane's own.
pub fn lane_color(cfg: &numerals_model::LaneConfig) -> Color32 {
    if let Some(c) = cfg
        .color
        .and_then(|i| lane_colors().get(i as usize).copied())
    {
        return c;
    }
    match cfg.lane {
        numerals_model::Lane::Chords => purple(3),
        numerals_model::Lane::Bass => degree_color(5),
        numerals_model::Lane::Melody => degree_color(2),
        numerals_model::Lane::Piano => degree_color(4),
    }
}

/// A chord colour, by scale degree 1-7.
pub fn degree_color(degree: u8) -> Color32 {
    pal().chords[(degree.clamp(1, 7) - 1) as usize]
}

/// A melody row colour, by scale degree 1-7.
pub fn melody_color(degree: u8) -> Color32 {
    pal().melody[(degree.clamp(1, 7) - 1) as usize]
}

/// Text color that reads on a degree color.
pub fn degree_text(degree: u8) -> Color32 {
    on_color(degree_color(degree))
}

/// Dark or white text, whichever reads on `c`.
pub fn on_color(c: Color32) -> Color32 {
    let l = 0.299 * c.r() as f32 + 0.587 * c.g() as f32 + 0.114 * c.b() as f32;
    if l > 170.0 {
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

/// Set the stroke egui draws a panel's resize line with (it uses the hovered and active
/// widgets' text colour, which is far too bright for a divider).
pub fn splitter_style(style: &mut egui::Style) {
    let w = &mut style.visuals.widgets;
    w.hovered.fg_stroke = Stroke::new(2.0, purple(5));
    w.active.fg_stroke = Stroke::new(2.0, purple(4));
}

/// Install the theme and text sizes.
pub fn apply(ctx: &egui::Context) {
    let mut v = Visuals::dark();
    v.dark_mode = true;
    v.override_text_color = None;
    v.panel_fill = surface();
    // Menus and popups are glass too, a little more solid than the inspector.
    let solid = 1.0 - (1.0 - pal().overlay_opacity) * 0.35;
    v.window_fill = with_alpha(surface_2(), (solid * 255.0).round() as u8);
    v.extreme_bg_color = bg();
    v.faint_bg_color = surface_2();
    v.code_bg_color = surface_3();
    v.window_stroke = Stroke::new(1.0, border());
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
    v.hyperlink_color = purple(2);
    v.selection = Selection {
        bg_fill: primary(),
        // Selected text is white on the highlight, in dropdowns and text fields alike. (egui also
        // outlines the text field being edited in this colour.)
        stroke: Stroke::new(1.0, Color32::WHITE),
    };
    v.widgets = Widgets {
        noninteractive: widget(surface(), border(), text_muted()),
        inactive: widget(surface_2(), surface_3(), text()),
        hovered: widget(surface_3(), purple(5), text()),
        active: widget(purple(6), purple(4), Color32::WHITE),
        open: widget(surface_3(), purple(5), text()),
    };
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, border());
    v.text_cursor.stroke = Stroke::new(2.0, purple(2));
    v.error_fg_color = Color32::from_rgb(0xF1, 0x8B, 0x95);
    v.warn_fg_color = warning();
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
        style.animation_time = anim(1.0 / 12.0);
        // Labels are not text to select; only text fields are.
        style.interaction.selectable_labels = false;
    });
}
