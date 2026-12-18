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
            (_, _, true) if enabled => purple(6),
            (true, true, _) => purple(5),
            (true, false, _) => with_alpha(primary(), 150),
            (false, true, _) => surface_3(),
            _ => Color32::TRANSPARENT,
        };
        p.rect_filled(rect, CornerRadius::same(RADIUS), bg);
        let fg = if !enabled {
            text_faint()
        } else if on {
            Color32::WHITE
        } else if hovered {
            text()
        } else {
            text_muted()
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
    pill_sense(ui, selected, text, Sense::click())
}

/// A pill that senses `sense` (to drag it, say).
pub fn pill_sense(ui: &mut Ui, selected: bool, text: impl Into<String>, sense: Sense) -> Response {
    let text: String = text.into();
    let font = FontId::proportional(13.0);
    let galley = ui
        .painter()
        .layout_no_wrap(text, font, super::theme::text());
    let size = vec2(galley.size().x + 22.0, 26.0);
    let (rect, r) = ui.allocate_exact_size(size, sense);
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let (bg, fg, stroke) = if selected {
            (primary(), Color32::WHITE, Stroke::NONE)
        } else if r.hovered() {
            (
                surface_3(),
                super::theme::text(),
                Stroke::new(1.0, border()),
            )
        } else {
            (
                Color32::TRANSPARENT,
                text_muted(),
                Stroke::new(1.0, border()),
            )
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
                .layout_no_wrap(t.to_string(), font.clone(), text())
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
        surface_2(),
        Stroke::new(1.0, border()),
        StrokeKind::Inside,
    );
    let mut x = rect.min.x;
    for (i, ((v, t), w)) in options.iter().zip(&widths).enumerate() {
        let r = egui::Rect::from_min_size(egui::pos2(x, rect.min.y), vec2(*w, rect.height()));
        let resp = ui.interact(r, ui.scope_id().with(("seg", i, t)), Sense::click());
        let on = *value == *v;
        if on {
            p.rect_filled(r.shrink(2.0), CornerRadius::same(RADIUS - 2), primary());
        } else if resp.hovered() {
            p.rect_filled(r.shrink(2.0), CornerRadius::same(RADIUS - 2), surface_3());
        }
        p.text(
            r.center(),
            Align2::CENTER_CENTER,
            *t,
            font.clone(),
            if on { Color32::WHITE } else { text_muted() },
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
    let galley = ui.painter().layout_no_wrap(label.to_string(), font, text());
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
        let bg = mix(surface_3(), primary(), how_on);
        p.rect(
            t,
            CornerRadius::same(8),
            bg,
            Stroke::new(1.0, mix(border(), primary_hover(), how_on)),
            StrokeKind::Inside,
        );
        let cx = t.min.x + 8.0 + (t.width() - 16.0) * how_on;
        p.circle_filled(
            egui::pos2(cx, t.center().y),
            5.5,
            if *on { Color32::WHITE } else { text_muted() },
        );
        p.galley_with_override_text_color(
            egui::pos2(t.max.x + 8.0, rect.center().y - galley.size().y / 2.0),
            galley,
            if r.hovered() {
                text()
            } else {
                theme::mix(text(), text_muted(), 0.3)
            },
        );
    }
    r
}

/// A filled button in the primary color.
pub fn primary_button(ui: &mut Ui, text: &str) -> Response {
    ui.add(
        egui::Button::new(RichText::new(text).color(Color32::WHITE).strong())
            .fill(primary())
            .stroke(Stroke::new(1.0, primary_hover()))
            .corner_radius(CornerRadius::same(RADIUS)),
    )
}

/// A filled button for an action that throws something away.
pub fn danger_button(ui: &mut Ui, text: &str) -> Response {
    ui.add(
        egui::Button::new(RichText::new(text).color(Color32::WHITE).strong())
            .fill(danger())
            .stroke(Stroke::new(1.0, danger_bright()))
            .corner_radius(CornerRadius::same(RADIUS)),
    )
}

/// A filled button in a plain colour, for the way out.
pub fn neutral_button(ui: &mut Ui, text: &str) -> Response {
    ui.add(
        egui::Button::new(RichText::new(text).color(super::theme::text()))
            .fill(surface_3())
            .stroke(Stroke::new(1.0, border()))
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
                .color(text_faint())
                .strong(),
        )
        .wrap_mode(egui::TextWrapMode::Extend),
    )
}

/// A bordered surface for grouping controls.
pub fn card<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::new()
        .fill(surface_2())
        .stroke(Stroke::new(1.0, border()))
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
        .layout_no_wrap(numeral.to_string(), FontId::proportional(big), text())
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
        Stroke::new(1.0, border()),
    );
}

/// A window button for the standalone app's own frame: flat, wide, and red on hover for close.
pub fn window_button(ui: &mut Ui, icon: Icon, tip: &str) -> Response {
    let (rect, r) = ui.allocate_exact_size(Vec2::new(38.0, 28.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let close = icon == Icon::WinClose;
        let bg = match (r.hovered(), r.is_pointer_button_down_on()) {
            (_, true) if close => danger().gamma_multiply(0.8),
            (true, _) if close => danger(),
            (_, true) => surface_3(),
            (true, _) => surface_2(),
            _ => Color32::TRANSPARENT,
        };
        p.rect_filled(rect, CornerRadius::same(RADIUS), bg);
        let fg = if close && r.hovered() {
            Color32::WHITE
        } else {
            text_muted()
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

/// Drag or click on `track` to set a `0.0..=1.0` value; double-click resets to `reset`.
fn slider_input(r: &mut Response, track: egui::Rect, value: &mut f32, reset: f32) {
    if r.double_clicked() {
        *value = reset;
        r.mark_changed();
    } else if (r.dragged() || r.clicked())
        && let Some(p) = r.interact_pointer_pos()
    {
        let v = ((p.x - track.min.x) / track.width()).clamp(0.0, 1.0);
        if v != *value {
            *value = v;
            r.mark_changed();
        }
    }
}

/// The track and handle of a slider: a thin groove filled in `color` up to `value`, and a round
/// handle. With `ticks`, small marks along the groove show the stops.
fn slider_paint(
    ui: &Ui,
    r: &Response,
    track: egui::Rect,
    value: f32,
    color: Color32,
    ticks: usize,
) {
    let p = ui.painter();
    let v = value.clamp(0.0, 1.0);
    p.rect_filled(track, 2.0, surface_3());
    for i in 0..ticks {
        let x = track.min.x + track.width() * i as f32 / (ticks - 1).max(1) as f32;
        p.line_segment(
            [
                egui::pos2(x, track.max.y + 2.0),
                egui::pos2(x, track.max.y + 4.5),
            ],
            Stroke::new(1.0, text_faint()),
        );
    }
    let x = track.min.x + track.width() * v;
    p.rect_filled(
        egui::Rect::from_min_max(track.min, egui::pos2(x, track.max.y)),
        2.0,
        color,
    );
    let active = r.hovered() || r.dragged();
    p.circle(
        egui::pos2(x, track.center().y),
        if active { 6.5 } else { 5.5 },
        if active {
            super::theme::text()
        } else {
            theme::mix(super::theme::text(), color, 0.25)
        },
        Stroke::new(1.0, with_alpha(Color32::BLACK, 60)),
    );
}

/// A horizontal level slider: a thin track filled in `color` up to `value` (`0.0..=1.0`), a
/// round handle, and `text` (the value) at its right. Every slider in the outputs and mixer
/// panels is this one at the same width, so they line up. Drag or click to set; double-click
/// resets to `reset`.
pub fn level_slider(
    ui: &mut Ui,
    value: &mut f32,
    width: f32,
    color: Color32,
    text: &str,
    reset: f32,
) -> Response {
    const TEXT_W: f32 = 44.0;
    let (rect, mut r) = ui.allocate_exact_size(vec2(width + TEXT_W, 22.0), Sense::click_and_drag());
    let track = egui::Rect::from_min_max(
        egui::pos2(rect.min.x + 7.0, rect.center().y - 2.0),
        egui::pos2(rect.min.x + width - 7.0, rect.center().y + 2.0),
    );
    slider_input(&mut r, track, value, reset);
    if ui.is_rect_visible(rect) {
        slider_paint(ui, &r, track, *value, color, 0);
        ui.painter().text(
            egui::pos2(rect.max.x, rect.center().y),
            Align2::RIGHT_CENTER,
            text,
            FontId::monospace(11.5),
            text_muted(),
        );
    }
    r.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A slider over a range, in the same style as [`level_slider`], with no value text of its
/// own (put it in a label beside it). `stops` makes it step through that many evenly spaced
/// values, marked by ticks.
pub fn range_slider(
    ui: &mut Ui,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    width: f32,
    color: Color32,
    default: f32,
    stops: Option<usize>,
) -> Response {
    let (lo, hi) = (*range.start(), *range.end());
    let span = (hi - lo).max(f32::EPSILON);
    let (rect, mut r) = ui.allocate_exact_size(vec2(width, 22.0), Sense::click_and_drag());
    let track = egui::Rect::from_min_max(
        egui::pos2(rect.min.x + 7.0, rect.center().y - 2.0),
        egui::pos2(rect.max.x - 7.0, rect.center().y + 2.0),
    );
    let mut n = ((*value - lo) / span).clamp(0.0, 1.0);
    slider_input(
        &mut r,
        track,
        &mut n,
        ((default - lo) / span).clamp(0.0, 1.0),
    );
    if let Some(k) = stops.filter(|k| *k > 1) {
        n = (n * (k - 1) as f32).round() / (k - 1) as f32;
    }
    if r.changed() {
        *value = lo + n * span;
    }
    if ui.is_rect_visible(rect) {
        slider_paint(ui, &r, track, n, color, stops.unwrap_or(0));
    }
    r.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A rotary knob over a range. Drag up or right to turn it up (hold Shift for fine control);
/// double-click resets to `default`. With `bipolar`, the arc is drawn out from the middle, for a
/// pan or a centred offset. Returns the response; `changed()` says the value moved.
pub fn knob(
    ui: &mut Ui,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    default: f32,
    size: f32,
    color: Color32,
    bipolar: bool,
) -> Response {
    let (lo, hi) = (*range.start(), *range.end());
    let span = (hi - lo).max(f32::EPSILON);
    let (rect, mut r) = ui.allocate_exact_size(Vec2::splat(size), Sense::click_and_drag());
    if r.double_clicked() {
        *value = default;
        r.mark_changed();
    } else if r.dragged() {
        let fine = ui.input(|i| i.modifiers.shift);
        let d = r.drag_delta();
        let turn = (d.x - d.y) / if fine { 700.0 } else { 160.0 };
        let v = (*value + turn * span).clamp(lo, hi);
        if v != *value {
            *value = v;
            r.mark_changed();
        }
    }
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let t = ((*value - lo) / span).clamp(0.0, 1.0);
        let c = rect.center();
        let rad = size / 2.0 - 1.5;
        // Angles run from straight up, clockwise: the dial sweeps 270 degrees from the bottom
        // left to the bottom right.
        let at = |a: f32, r: f32| c + vec2(a.sin(), -a.cos()) * r;
        let sweep = |from: f32, to: f32, radius: f32, stroke: Stroke| {
            let (a, b) = if from <= to { (from, to) } else { (to, from) };
            let n = (((b - a) / 0.12).ceil() as usize).max(1);
            let pts: Vec<_> = (0..=n)
                .map(|i| at(a + (b - a) * i as f32 / n as f32, radius))
                .collect();
            p.add(egui::epaint::PathShape::line(pts, stroke));
        };
        const START: f32 = -135.0_f32 * std::f32::consts::PI / 180.0;
        const SWEEP: f32 = 270.0_f32 * std::f32::consts::PI / 180.0;
        let hot = r.hovered() || r.dragged();
        let ring = rad - 1.5;
        sweep(START, START + SWEEP, ring, Stroke::new(3.0, surface_3()));
        let angle = START + SWEEP * t;
        let from = if bipolar { START + SWEEP * 0.5 } else { START };
        if (angle - from).abs() > 0.01 {
            sweep(from, angle, ring, Stroke::new(3.0, color));
        }
        p.circle(
            c,
            rad - 5.0,
            if hot { surface_3() } else { surface_2() },
            Stroke::new(1.0, border()),
        );
        p.line_segment(
            [at(angle, rad - 12.0), at(angle, rad - 6.5)],
            Stroke::new(
                2.0,
                if hot {
                    super::theme::text()
                } else {
                    text_muted()
                },
            ),
        );
    }
    r.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A knob with its value under it and its name under that, as one cell of a grid of knobs.
#[allow(clippy::too_many_arguments)]
pub fn knob_cell(
    ui: &mut Ui,
    name: &str,
    value: &mut f32,
    range: std::ops::RangeInclusive<f32>,
    default: f32,
    color: Color32,
    bipolar: bool,
    readout: &str,
    tip: &str,
) -> Response {
    const W: f32 = 78.0;
    ui.allocate_ui_with_layout(
        vec2(W, 84.0),
        egui::Layout::top_down(egui::Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            let r = knob(ui, value, range, default, 40.0, color, bipolar).on_hover_text(tip);
            ui.label(
                RichText::new(readout)
                    .monospace()
                    .size(11.5)
                    .color(text_muted()),
            );
            ui.add(
                egui::Label::new(RichText::new(name).size(12.0).color(super::theme::text()))
                    .truncate(),
            );
            r
        },
    )
    .inner
}

/// A − value + stepper for small whole numbers, as wide as a [`level_slider`] so the two line
/// up in a panel.
pub fn stepper(
    ui: &mut Ui,
    value: &mut i32,
    range: std::ops::RangeInclusive<i32>,
    width: f32,
    text: &str,
) -> Response {
    const TEXT_W: f32 = 44.0;
    let (rect, mut r) = ui.allocate_exact_size(vec2(width + TEXT_W, 22.0), Sense::hover());
    let button = |ui: &mut Ui, at: egui::Rect, icon: Icon, enabled: bool| -> bool {
        let b = ui.interact(
            at,
            egui::Id::unique(("stepper", rect.min.x as i32, rect.min.y as i32, icon as u8)),
            if enabled {
                Sense::click()
            } else {
                Sense::hover()
            },
        );
        let p = ui.painter();
        if enabled && b.hovered() {
            p.rect_filled(at, 5.0, surface_3());
        }
        icons::paint(
            p,
            at.shrink(5.0),
            icon,
            if enabled { text_muted() } else { text_faint() },
        );
        enabled && b.clicked()
    };
    let p = ui.painter();
    let body = egui::Rect::from_min_size(rect.min, vec2(width, rect.height()));
    p.rect(
        body,
        6.0,
        surface_2(),
        Stroke::new(1.0, border()),
        StrokeKind::Inside,
    );
    p.text(
        body.center(),
        Align2::CENTER_CENTER,
        text,
        FontId::proportional(12.5),
        super::theme::text(),
    );
    let minus = egui::Rect::from_min_size(body.min, Vec2::splat(body.height()));
    let plus = egui::Rect::from_min_size(
        egui::pos2(body.max.x - body.height(), body.min.y),
        Vec2::splat(body.height()),
    );
    if button(ui, minus, Icon::Minus, *value > *range.start()) {
        *value -= 1;
        r.mark_changed();
    }
    if button(ui, plus, Icon::Plus, *value < *range.end()) {
        *value += 1;
        r.mark_changed();
    }
    r
}

/// The slot height of a bar cell; the cell itself fills the bar from top to bottom.
pub const BAR_CELL_H: f32 = 30.0;

/// A cell of the app bar's tempo, key and meter group: it fills the bar's full height (`full`),
/// with square corners and a border line on each side, so neighbouring cells (added with no
/// spacing) read as one control split into parts. Returns the cell's response; it is painted
/// as hovered or pressed.
pub fn bar_cell(ui: &mut Ui, w: f32, full: egui::Rangef, sense: Sense, active: bool) -> Response {
    let (slot, r) = ui.allocate_exact_size(vec2(w, BAR_CELL_H), Sense::hover());
    let rect = egui::Rect::from_x_y_ranges(slot.x_range(), full);
    let r = ui.interact(rect, r.id.with("cell"), sense);
    let p = ui.painter();
    let fill = if active {
        bg()
    } else if r.is_pointer_button_down_on() || r.dragged() {
        surface_3()
    } else if r.hovered() && sense != Sense::hover() {
        mix(surface_2(), surface_3(), 0.6)
    } else {
        surface_2()
    };
    p.rect_filled(rect, CornerRadius::ZERO, fill);
    let line = Stroke::new(1.0, border());
    p.vline(rect.left() + 0.5, full, line);
    p.vline(rect.right() - 0.5, full, line);
    if active {
        p.hline(
            rect.x_range().shrink(1.0),
            rect.bottom() - 1.0,
            Stroke::new(2.0, purple(4)),
        );
    }
    r
}

/// Green for Play, used by the transport.
pub const PLAY_GREEN: Color32 = Color32::from_rgb(0x2F, 0xBF, 0x71);

/// A transport button: the icon in its own colour, on a tint of it while `on`.
pub fn transport_button(ui: &mut Ui, icon: Icon, color: Color32, on: bool, tip: &str) -> Response {
    let (rect, r) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let bg = match (on, r.hovered(), r.is_pointer_button_down_on()) {
            (_, _, true) => with_alpha(color, 90),
            (true, _, _) => with_alpha(color, 60),
            (false, true, _) => surface_3(),
            _ => Color32::TRANSPARENT,
        };
        p.rect_filled(rect, CornerRadius::same(RADIUS), bg);
        icons::paint(p, rect.shrink(6.0), icon, color);
    }
    r.on_hover_text(tip)
}

/// The record arm button: a red dot, ringed and lit while armed. `pulse` (0-1) brightens the
/// ring while a take is being recorded. `dimmed` greys it, so the stop button beside it reads
/// clearly.
pub fn record_button(ui: &mut Ui, armed: bool, pulse: f32, dimmed: bool) -> Response {
    let (rect, r) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        let bg = match (armed, r.hovered(), r.is_pointer_button_down_on()) {
            (_, _, true) => with_alpha(danger(), 110),
            (true, _, _) => with_alpha(danger(), (55.0 + 60.0 * pulse) as u8),
            (false, true, _) if !dimmed => surface_3(),
            _ => Color32::TRANSPARENT,
        };
        p.rect_filled(rect, CornerRadius::same(RADIUS), bg);
        let dot = if dimmed {
            text_faint()
        } else if armed || r.hovered() {
            Color32::from_rgb(0xFF, 0x4D, 0x5E)
        } else {
            mix(danger(), text_muted(), 0.25)
        };
        p.circle_filled(rect.center(), 5.5, dot);
        if armed {
            p.circle_stroke(rect.center(), 8.5, Stroke::new(1.2, with_alpha(dot, 160)));
        }
    }
    r
}

/// A bar cell with a name over a smaller line of detail, and a chevron: the app bar's dropdowns.
/// Lit while its popup is open.
pub fn two_line_cell(
    ui: &mut Ui,
    w: f32,
    full: egui::Rangef,
    title: &str,
    detail: &str,
) -> Response {
    let r = bar_cell(ui, w, full, Sense::click(), false);
    let open = egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&r));
    let rect = r.rect;
    if open {
        let p = ui.painter();
        p.rect_filled(rect.shrink2(vec2(1.0, 0.0)), CornerRadius::ZERO, bg());
        p.hline(
            rect.x_range().shrink(1.0),
            rect.bottom() - 1.0,
            Stroke::new(2.0, purple(4)),
        );
    }
    let clip = egui::Rect::from_min_max(rect.min, egui::pos2(rect.right() - 26.0, rect.bottom()));
    let p = ui.painter().with_clip_rect(clip);
    let x = rect.left() + 12.0;
    p.text(
        egui::pos2(x, rect.center().y - 8.0),
        Align2::LEFT_CENTER,
        title,
        FontId::proportional(14.5),
        text(),
    );
    p.text(
        egui::pos2(x, rect.center().y + 9.0),
        Align2::LEFT_CENTER,
        detail,
        FontId::proportional(11.0),
        text_muted(),
    );
    icons::paint(
        ui.painter(),
        egui::Rect::from_center_size(rect.right_center() - vec2(14.0, 0.0), Vec2::splat(12.0)),
        Icon::Chevron,
        text_muted(),
    );
    r
}

/// A popup under `r` in frosted glass, as the inspector is: its own fill is dropped, and the
/// backdrop blur and a tint are painted under its contents once its size is known.
pub fn frosted_popup(
    r: &Response,
    blur: &super::blur::Blur,
    width: f32,
    add: impl FnOnce(&mut Ui),
) {
    let frame = egui::Frame::popup(&r.ctx.global_style()).fill(Color32::TRANSPARENT);
    let margin = frame.inner_margin;
    let radius = frame.corner_radius;
    egui::Popup::from_toggle_button_response(r)
        .align(egui::RectAlign::BOTTOM)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .gap(6.0)
        .frame(frame)
        .show(|ui| {
            let painter = ui.painter().clone();
            let (blur_slot, tint_slot) = (
                painter.add(egui::Shape::Noop),
                painter.add(egui::Shape::Noop),
            );
            ui.set_width(width);
            add(ui);
            let area = ui.min_rect().expand2(vec2(
                f32::from(margin.left + margin.right) / 2.0,
                f32::from(margin.top + margin.bottom) / 2.0,
            ));
            let works = blur.works();
            if works {
                painter.set(blur_slot, blur.shape(area, 1.0));
            }
            painter.set(
                tint_slot,
                egui::Shape::rect_filled(
                    area,
                    radius,
                    with_alpha(bg(), if works { inspector_alpha() } else { 250 }),
                ),
            );
        });
}

/// A darker well for a group of controls inside a popup.
pub fn well<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::new()
        .fill(surface_2())
        .stroke(Stroke::new(1.0, mix(border(), text_muted(), 0.25)))
        .corner_radius(8)
        .inner_margin(egui::Margin::symmetric(8, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

/// Pills in centred rows that wrap to the width available. Returns the one newly chosen.
pub fn pill_rows<T: Copy + PartialEq>(
    ui: &mut Ui,
    items: &[(T, String)],
    selected: T,
) -> Option<T> {
    let gap = 4.0;
    let width = ui.available_width();
    let font = FontId::proportional(13.0);
    let mut rows: Vec<(Vec<usize>, f32)> = vec![(Vec::new(), 0.0)];
    for (i, (_, label)) in items.iter().enumerate() {
        let w = ui
            .painter()
            .layout_no_wrap(label.clone(), font.clone(), text())
            .size()
            .x
            + 22.0;
        let (row, rw) = rows.last_mut().unwrap();
        let next = if row.is_empty() { w } else { *rw + gap + w };
        if next > width && !row.is_empty() {
            rows.push((vec![i], w));
        } else {
            row.push(i);
            *rw = next;
        }
    }
    let mut picked = None;
    for (row, rw) in rows {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = vec2(gap, 6.0);
            ui.add_space(((width - rw) / 2.0).max(0.0));
            for i in row {
                let (value, label) = &items[i];
                if pill(ui, *value == selected, label.as_str()).clicked() && *value != selected {
                    picked = Some(*value);
                }
            }
        });
    }
    picked
}

/// A number with a minus and a plus beside it. Drag or type in the number. Returns whether it
/// changed.
pub fn number_stepper(
    ui: &mut Ui,
    value: &mut f64,
    range: std::ops::RangeInclusive<f64>,
    step: f64,
    decimals: usize,
    suffix: &str,
) -> bool {
    let mut changed = false;
    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        if icon_button(ui, Icon::Minus, "Less").clicked() {
            *value = (*value - step).max(*range.start());
            changed = true;
        }
        let r = ui.add(
            egui::DragValue::new(value)
                .range(range.clone())
                .speed(step * 0.5)
                .max_decimals(decimals)
                .suffix(suffix),
        );
        changed |= r.changed();
        if icon_button(ui, Icon::Plus, "More").clicked() {
            *value = (*value + step).min(*range.end());
            changed = true;
        }
    });
    changed
}
