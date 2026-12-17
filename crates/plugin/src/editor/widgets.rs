//! Custom controls drawn with the painter: icon buttons, pills, segmented controls, switches,
//! chord chips, and cards.

use super::icons::{self, Icon};
use super::theme::{self, *};
use egui::{
    Align2, Color32, CornerRadius, FontId, Response, RichText, Sense, Stroke, StrokeKind, Ui, Vec2,
    WidgetText, vec2,
};

/// A square button showing an icon, with a tooltip.
pub fn icon_button(ui: &mut Ui, icon: Icon, tip: &str) -> Response {
    icon_button_ex(ui, icon, tip, false, true)
}

/// An icon button that shows an on state, for panel and mode toggles.
pub fn icon_toggle(ui: &mut Ui, on: &mut bool, icon: Icon, tip: &str) -> Response {
    let mut r = icon_button_ex(ui, icon, tip, *on, true);
    if r.clicked() {
        *on = !*on;
        r.mark_changed();
    }
    r
}

pub fn icon_button_ex(ui: &mut Ui, icon: Icon, tip: &str, on: bool, enabled: bool) -> Response {
    let size = Vec2::splat(28.0);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, r) = ui.allocate_exact_size(size, sense);
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let hovered = enabled && r.hovered();
        let bg = match (on, hovered, r.is_pointer_button_down_on()) {
            (_, _, true) if enabled => PURPLE[6],
            (true, true, _) => PURPLE[5],
            (true, false, _) => with_alpha(PRIMARY, 150),
            (false, true, _) => SURFACE_3,
            _ => Color32::TRANSPARENT,
        };
        p.rect_filled(rect, CornerRadius::same(RADIUS), bg);
        let fg = if !enabled {
            TEXT_FAINT
        } else if on {
            Color32::WHITE
        } else if hovered {
            TEXT
        } else {
            TEXT_MUTED
        };
        icons::paint(p, rect.shrink(6.0), icon, fg);
    }
    if tip.is_empty() {
        r
    } else {
        r.on_hover_text(tip)
    }
}

/// A rounded tab or chip. Returns the response; the caller decides what selection means.
pub fn pill(ui: &mut Ui, selected: bool, text: impl Into<String>) -> Response {
    let text: String = text.into();
    let font = FontId::proportional(13.0);
    let galley = ui.painter().layout_no_wrap(text, font, TEXT);
    let size = vec2(galley.size().x + 22.0, 26.0);
    let (rect, r) = ui.allocate_exact_size(size, Sense::click());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let (bg, fg, stroke) = if selected {
            (PRIMARY, Color32::WHITE, Stroke::NONE)
        } else if r.hovered() {
            (SURFACE_3, TEXT, Stroke::new(1.0, BORDER))
        } else {
            (Color32::TRANSPARENT, TEXT_MUTED, Stroke::new(1.0, BORDER))
        };
        p.rect(rect, CornerRadius::same(13), bg, stroke, StrokeKind::Inside);
        p.galley_with_override_text_color(rect.center() - galley.size() / 2.0, galley, fg);
    }
    r
}

/// A row of joined buttons, one of which is selected.
pub fn segmented<T: PartialEq + Copy>(ui: &mut Ui, value: &mut T, options: &[(T, &str)]) -> bool {
    let mut changed = false;
    let font = FontId::proportional(12.5);
    let widths: Vec<f32> = options
        .iter()
        .map(|(_, t)| {
            ui.painter()
                .layout_no_wrap(t.to_string(), font.clone(), TEXT)
                .size()
                .x
                + 18.0
        })
        .collect();
    let total: f32 = widths.iter().sum();
    let (rect, _) = ui.allocate_exact_size(vec2(total, 26.0), Sense::hover());
    let p = ui.painter().clone();
    p.rect(
        rect,
        CornerRadius::same(RADIUS),
        SURFACE_2,
        Stroke::new(1.0, BORDER),
        StrokeKind::Inside,
    );
    let mut x = rect.min.x;
    for (i, ((v, t), w)) in options.iter().zip(&widths).enumerate() {
        let r = egui::Rect::from_min_size(egui::pos2(x, rect.min.y), vec2(*w, rect.height()));
        let resp = ui.interact(r, ui.scope_id().with(("seg", i, t)), Sense::click());
        let on = *value == *v;
        if on {
            p.rect_filled(r.shrink(2.0), CornerRadius::same(RADIUS - 2), PRIMARY);
        } else if resp.hovered() {
            p.rect_filled(r.shrink(2.0), CornerRadius::same(RADIUS - 2), SURFACE_3);
        }
        p.text(
            r.center(),
            Align2::CENTER_CENTER,
            *t,
            font.clone(),
            if on { Color32::WHITE } else { TEXT_MUTED },
        );
        if resp.clicked() && !on {
            *value = *v;
            changed = true;
        }
        x += w;
    }
    changed
}

/// An on/off switch with a label.
pub fn switch(ui: &mut Ui, on: &mut bool, label: &str) -> Response {
    let font = FontId::proportional(13.0);
    let galley = ui.painter().layout_no_wrap(label.to_string(), font, TEXT);
    let track = vec2(30.0, 16.0);
    let size = vec2(track.x + 8.0 + galley.size().x, 22.0);
    let (rect, mut r) = ui.allocate_exact_size(size, Sense::click());
    if r.clicked() {
        *on = !*on;
        r.mark_changed();
    }
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let how_on = ui.ctx().animate_bool(r.id, *on);
        let t = egui::Rect::from_min_size(
            egui::pos2(rect.min.x, rect.center().y - track.y / 2.0),
            track,
        );
        let bg = mix(SURFACE_3, PRIMARY, how_on);
        p.rect(
            t,
            CornerRadius::same(8),
            bg,
            Stroke::new(1.0, mix(BORDER, PRIMARY_HOVER, how_on)),
            StrokeKind::Inside,
        );
        let cx = t.min.x + 8.0 + (t.width() - 16.0) * how_on;
        p.circle_filled(
            egui::pos2(cx, t.center().y),
            5.5,
            if *on { Color32::WHITE } else { TEXT_MUTED },
        );
        p.galley_with_override_text_color(
            egui::pos2(t.max.x + 8.0, rect.center().y - galley.size().y / 2.0),
            galley,
            if r.hovered() {
                TEXT
            } else {
                theme::mix(TEXT, TEXT_MUTED, 0.3)
            },
        );
    }
    r
}

/// A filled button in the primary color.
pub fn primary_button(ui: &mut Ui, text: &str) -> Response {
    ui.add(
        egui::Button::new(RichText::new(text).color(Color32::WHITE).strong())
            .fill(PRIMARY)
            .stroke(Stroke::new(1.0, PRIMARY_HOVER))
            .corner_radius(CornerRadius::same(RADIUS)),
    )
}

/// A quiet button with no fill until hovered.
pub fn ghost_button(ui: &mut Ui, text: impl Into<WidgetText>) -> Response {
    ui.add(egui::Button::new(text).frame_when_inactive(false))
}

/// A small upper-case label used to title groups of controls.
pub fn caption(ui: &mut Ui, text: &str) -> Response {
    ui.add(
        egui::Label::new(
            RichText::new(text.to_uppercase())
                .size(10.5)
                .color(TEXT_FAINT)
                .strong(),
        )
        .wrap_mode(egui::TextWrapMode::Extend),
    )
}

/// A bordered surface for grouping controls.
pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::new()
        .fill(SURFACE_2)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| ui.vertical(add).inner)
        .inner
}

/// A chord button: the numeral large, the chord symbol small, in the degree's color. `size` is
/// the chip size; `selected` draws a ring.
pub fn chord_chip(
    ui: &mut Ui,
    numeral: &str,
    sym: &str,
    degree: u8,
    size: Vec2,
    selected: bool,
) -> Response {
    let big = (size.y * 0.42).clamp(13.0, 22.0);
    // Widen to fit long names such as IVadd9.
    let text_w = ui
        .painter()
        .layout_no_wrap(numeral.to_string(), FontId::proportional(big), TEXT)
        .size()
        .x;
    let size = vec2(size.x.max(text_w + 14.0), size.y);
    let (rect, r) = ui.allocate_exact_size(size, Sense::click());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let base = degree_color(degree);
        let hovered = r.hovered();
        let pressed = r.is_pointer_button_down_on();
        let fill = if pressed {
            mix(base, Color32::BLACK, 0.18)
        } else if hovered {
            mix(base, Color32::WHITE, 0.12)
        } else {
            base
        };
        let rect_draw = if hovered && !pressed {
            rect.translate(vec2(0.0, -1.0))
        } else {
            rect
        };
        // A soft drop shadow, then the body with a lighter top band for depth.
        p.rect_filled(
            rect.translate(vec2(0.0, 2.0)),
            CornerRadius::same(8),
            Color32::from_black_alpha(70),
        );
        p.rect_filled(rect_draw, CornerRadius::same(8), fill);
        let top = egui::Rect::from_min_max(
            rect_draw.min,
            egui::pos2(rect_draw.max.x, rect_draw.min.y + rect_draw.height() * 0.45),
        );
        p.rect_filled(
            top,
            CornerRadius {
                nw: 8,
                ne: 8,
                sw: 0,
                se: 0,
            },
            Color32::from_white_alpha(18),
        );
        if selected {
            p.rect_stroke(
                rect_draw.expand(2.0),
                CornerRadius::same(10),
                Stroke::new(2.0, Color32::WHITE),
                StrokeKind::Outside,
            );
        }
        let fg = degree_text(degree);
        if sym.is_empty() || size.y < 40.0 {
            p.text(
                rect_draw.center(),
                Align2::CENTER_CENTER,
                numeral,
                FontId::proportional(big),
                fg,
            );
        } else {
            p.text(
                rect_draw.center() - vec2(0.0, size.y * 0.12),
                Align2::CENTER_CENTER,
                numeral,
                FontId::proportional(big),
                fg,
            );
            p.text(
                egui::pos2(rect_draw.center().x, rect_draw.max.y - size.y * 0.2),
                Align2::CENTER_CENTER,
                sym,
                FontId::proportional(10.5),
                with_alpha(fg, 200),
            );
        }
    }
    r
}

/// A thin vertical divider for toolbars.
pub fn vsep(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(vec2(9.0, 20.0), Sense::hover());
    ui.painter().line_segment(
        [rect.center_top(), rect.center_bottom()],
        Stroke::new(1.0, BORDER),
    );
}

/// A window button for the standalone app's own frame: flat, wide, and red on hover for close.
pub fn window_button(ui: &mut Ui, icon: Icon, tip: &str) -> Response {
    let (rect, r) = ui.allocate_exact_size(Vec2::new(38.0, 28.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let close = icon == Icon::WinClose;
        let bg = match (r.hovered(), r.is_pointer_button_down_on()) {
            (_, true) if close => DANGER.gamma_multiply(0.8),
            (true, _) if close => DANGER,
            (_, true) => SURFACE_3,
            (true, _) => SURFACE_2,
            _ => Color32::TRANSPARENT,
        };
        p.rect_filled(rect, CornerRadius::same(RADIUS), bg);
        let fg = if close && r.hovered() {
            Color32::WHITE
        } else {
            TEXT_MUTED
        };
        icons::paint(
            p,
            egui::Rect::from_center_size(rect.center(), Vec2::splat(14.0)),
            icon,
            fg,
        );
    }
    r.on_hover_text(tip)
}

/// A segmented control of icons, each with a tooltip. Returns true when the value changed.
pub fn icon_segmented<T: PartialEq + Copy>(
    ui: &mut Ui,
    value: &mut T,
    options: &[(T, Icon, &str)],
) -> bool {
    let mut changed = false;
    let seg = vec2(32.0, 26.0);
    let (rect, _) =
        ui.allocate_exact_size(vec2(seg.x * options.len() as f32, seg.y), Sense::hover());
    let p = ui.painter().clone();
    p.rect(
        rect,
        CornerRadius::same(RADIUS),
        SURFACE_2,
        Stroke::new(1.0, BORDER),
        StrokeKind::Inside,
    );
    for (i, (v, icon, tip)) in options.iter().enumerate() {
        let r = egui::Rect::from_min_size(rect.min + vec2(seg.x * i as f32, 0.0), seg);
        let resp = ui
            .interact(r, ui.scope_id().with(("iseg", i)), Sense::click())
            .on_hover_text(*tip);
        let on = *value == *v;
        if on {
            p.rect_filled(r.shrink(2.0), CornerRadius::same(RADIUS - 2), PRIMARY);
        } else if resp.hovered() {
            p.rect_filled(r.shrink(2.0), CornerRadius::same(RADIUS - 2), SURFACE_3);
        }
        icons::paint(
            &p,
            egui::Rect::from_center_size(r.center(), Vec2::splat(15.0)),
            *icon,
            if on { Color32::WHITE } else { TEXT_MUTED },
        );
        if resp.clicked() && !on {
            *value = *v;
            changed = true;
        }
    }
    changed
}
