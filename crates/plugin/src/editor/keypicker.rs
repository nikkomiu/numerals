//! The key picker: one button that opens a circle of fifths. Major keys sit on the outer ring,
//! their relative minors on the inner ring, and the other modes are pills underneath.

use super::theme::*;
use super::widgets::{caption, pill};
use egui::epaint::Mesh;
use egui::{Align2, Color32, FontId, Pos2, Sense, Stroke, Vec2, vec2};
use numerals_theory::{Key, Mode};
use std::f32::consts::{PI, TAU};

const SIZE: f32 = 290.0;
const R_OUT: f32 = 140.0;
const R_MID: f32 = 100.0;
const R_IN: f32 = 64.0;

/// Pitch class of the major key at position `i` (0 = C at the top, clockwise in fifths).
fn major_at(i: usize) -> u8 {
    (i * 7 % 12) as u8
}

/// Pitch class of the relative minor at position `i`.
fn minor_at(i: usize) -> u8 {
    ((i * 7 + 9) % 12) as u8
}

/// Position on the circle of a key, and whether it is on the inner (minor) ring.
fn position(key: &Key) -> (usize, bool) {
    let t = key.tonic as usize;
    if key.mode.has_major_third() {
        (t * 7 % 12, false)
    } else {
        ((t + 3) * 7 % 12, true)
    }
}

/// How far the tonic sits above the tonic of the major scale with the same notes.
fn parent_offset(mode: Mode) -> u8 {
    match mode {
        Mode::Major => 0,
        Mode::Dorian => 2,
        Mode::Phrygian | Mode::PhrygianDominant => 4,
        Mode::Lydian => 5,
        Mode::Mixolydian => 7,
        Mode::Minor | Mode::HarmonicMinor => 9,
        Mode::Locrian => 11,
    }
}

/// The key signature, such as "3 sharps" or "no sharps or flats". Harmonic minor and phrygian
/// dominant use the signature of their natural-minor parent.
pub fn signature(key: &Key) -> String {
    let parent = (key.tonic + 12 - parent_offset(key.mode)) % 12;
    let i = parent as usize * 7 % 12;
    let flats = Key::new(parent, Mode::Major).tonic_name().contains('♭') || parent == 5;
    match (i, flats) {
        (0, _) => "No sharps or flats".into(),
        (i, false) => format!("{i} sharp{}", if i == 1 { "" } else { "s" }),
        (i, true) => {
            let n = 12 - i;
            format!("{n} flat{}", if n == 1 { "" } else { "s" })
        }
    }
}

/// The picker button and its popup. Returns the new key when one is chosen.
pub fn key_picker(
    ui: &mut egui::Ui,
    full: egui::Rangef,
    key: Key,
    blur: &super::blur::Blur,
) -> Option<Key> {
    let r = super::widgets::bar_cell(ui, 150.0, full, egui::Sense::click(), false)
        .on_hover_text("Key: pick on the circle of fifths");
    ui.painter().text(
        r.rect.left_center() + vec2(12.0, 0.0),
        egui::Align2::LEFT_CENTER,
        format!("{}  {}", key.tonic_name(), key.mode.name()),
        egui::FontId::proportional(14.0),
        text(),
    );
    // A chevron at the right of the cell.
    let c = r.rect.right_center() - vec2(14.0, 0.0);
    super::icons::paint(
        ui.painter(),
        egui::Rect::from_center_size(c, Vec2::splat(12.0)),
        super::icons::Icon::Chevron,
        text_muted(),
    );
    let mut picked = None;
    // Frosted glass, as the inspector is: the popup's own fill is dropped, and the backdrop
    // blur and a tint are painted under its contents once its size is known.
    let frame = egui::Frame::popup(&ui.ctx().global_style()).fill(Color32::TRANSPARENT);
    let margin = frame.inner_margin;
    let radius = frame.corner_radius;
    egui::Popup::from_toggle_button_response(&r)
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
            ui.set_width(SIZE + 8.0);
            ui.vertical_centered(|ui| {
                if let Some(k) = circle(ui, key) {
                    picked = Some(k);
                }
            });
            ui.add_space(8.0);
            // The modes, in a darker well, each row centred.
            egui::Frame::new()
                .fill(bg())
                .stroke(egui::Stroke::new(1.0, border()))
                .corner_radius(8)
                .inner_margin(egui::Margin::symmetric(8, 10))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.vertical_centered(|ui| caption(ui, "Mode"));
                    ui.add_space(2.0);
                    let gap = 4.0;
                    let width = ui.available_width();
                    let font = egui::FontId::proportional(13.0);
                    let pill_w = |ui: &egui::Ui, m: Mode| {
                        ui.painter()
                            .layout_no_wrap(m.name().into(), font.clone(), text())
                            .size()
                            .x
                            + 22.0
                    };
                    let mut rows: Vec<(Vec<Mode>, f32)> = vec![(Vec::new(), 0.0)];
                    for m in Mode::ALL {
                        let w = pill_w(ui, m);
                        let (row, rw) = rows.last_mut().unwrap();
                        let next = if row.is_empty() { w } else { *rw + gap + w };
                        if next > width && !row.is_empty() {
                            rows.push((vec![m], w));
                        } else {
                            row.push(m);
                            *rw = next;
                        }
                    }
                    for (row, rw) in rows {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing = vec2(gap, 6.0);
                            ui.add_space(((width - rw) / 2.0).max(0.0));
                            for m in row {
                                if pill(ui, key.mode == m, m.name()).clicked() && m != key.mode {
                                    picked = Some(Key::new(key.tonic, m));
                                }
                            }
                        });
                    }
                });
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
    picked
}

fn wedge(mesh: &mut Mesh, c: Pos2, r0: f32, r1: f32, a0: f32, a1: f32, color: Color32) {
    const STEPS: usize = 8;
    let at = |r: f32, a: f32| c + vec2(a.cos(), a.sin()) * r;
    for k in 0..STEPS {
        let t0 = a0 + (a1 - a0) * k as f32 / STEPS as f32;
        let t1 = a0 + (a1 - a0) * (k + 1) as f32 / STEPS as f32;
        let base = mesh.vertices.len() as u32;
        mesh.colored_vertex(at(r1, t0), color);
        mesh.colored_vertex(at(r1, t1), color);
        mesh.colored_vertex(at(r0, t1), color);
        mesh.colored_vertex(at(r0, t0), color);
        mesh.add_triangle(base, base + 1, base + 2);
        mesh.add_triangle(base, base + 2, base + 3);
    }
}

/// The circle itself. Returns a key when a segment is clicked.
fn circle(ui: &mut egui::Ui, key: Key) -> Option<Key> {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(SIZE), Sense::click());
    let c = rect.center();
    let p = ui.painter_at(rect);
    let (sel_i, sel_inner) = position(&key);

    // Which segment is under the pointer: (index, inner ring).
    let hit = |pos: Pos2| -> Option<(usize, bool)> {
        let d = pos - c;
        let r = d.length();
        if !(R_IN..=R_OUT).contains(&r) {
            return None;
        }
        // Angle measured clockwise from the top.
        let a = (d.y.atan2(d.x) + PI / 2.0).rem_euclid(TAU);
        let i = ((a / (TAU / 12.0)) + 0.5).floor() as usize % 12;
        Some((i, r < R_MID))
    };
    let hovered = resp.hover_pos().and_then(hit);

    let mut mesh = Mesh::default();
    let gap = 0.012;
    for i in 0..12 {
        let mid = -PI / 2.0 + i as f32 * TAU / 12.0;
        let (a0, a1) = (mid - TAU / 24.0 + gap, mid + TAU / 24.0 - gap);
        for inner in [false, true] {
            let selected = i == sel_i && inner == sel_inner;
            let relative = i == sel_i && inner != sel_inner;
            let fill = if selected {
                primary()
            } else if hovered == Some((i, inner)) {
                purple(6)
            } else if relative {
                purple(7)
            } else if inner {
                bg()
            } else {
                surface_3()
            };
            let (r0, r1) = if inner {
                (R_IN, R_MID - 2.0)
            } else {
                (R_MID, R_OUT)
            };
            wedge(&mut mesh, c, r0, r1, a0, a1, fill);
        }
    }
    p.add(mesh);

    for i in 0..12 {
        let mid = -PI / 2.0 + i as f32 * TAU / 12.0;
        let dir = vec2(mid.cos(), mid.sin());
        let major = Key::new(major_at(i), Mode::Major).tonic_name();
        let minor = format!("{}m", Key::new(minor_at(i), Mode::Minor).tonic_name());
        let on = |inner: bool| i == sel_i && inner == sel_inner;
        p.text(
            c + dir * (R_MID + R_OUT) / 2.0,
            Align2::CENTER_CENTER,
            major,
            FontId::proportional(15.0),
            if on(false) { Color32::WHITE } else { text() },
        );
        p.text(
            c + dir * (R_IN + R_MID) / 2.0,
            Align2::CENTER_CENTER,
            minor,
            FontId::proportional(12.0),
            if on(true) {
                Color32::WHITE
            } else {
                text_muted()
            },
        );
    }

    // The middle: the key, its mode, and its signature.
    p.circle_filled(c, R_IN - 6.0, surface());
    p.circle_stroke(c, R_IN - 6.0, Stroke::new(1.0, border()));
    p.text(
        c - vec2(0.0, 12.0),
        Align2::CENTER_CENTER,
        key.tonic_name(),
        FontId::proportional(24.0),
        text(),
    );
    p.text(
        c + vec2(0.0, 10.0),
        Align2::CENTER_CENTER,
        key.mode.name(),
        FontId::proportional(11.0),
        purple(2),
    );
    p.text(
        c + vec2(0.0, 25.0),
        Align2::CENTER_CENTER,
        signature(&key),
        FontId::proportional(9.5),
        text_faint(),
    );

    if let Some((i, inner)) = hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        if resp.clicked() {
            return Some(if inner {
                Key::new(minor_at(i), Mode::Minor)
            } else {
                Key::new(major_at(i), Mode::Major)
            });
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn circle_positions() {
        assert_eq!(major_at(1), 7); // G
        assert_eq!(minor_at(0), 9); // A minor
        assert_eq!(position(&Key::new(4, Mode::Major)), (4, false)); // E: four steps
        assert_eq!(position(&Key::new(1, Mode::Minor)), (4, true)); // C# minor, relative of E
        assert_eq!(position(&Key::new(2, Mode::Dorian)), (11, true)); // D dorian sits on D minor, beside F
    }

    #[test]
    fn signatures() {
        assert_eq!(signature(&Key::new(0, Mode::Major)), "No sharps or flats");
        assert_eq!(signature(&Key::new(4, Mode::Major)), "4 sharps");
        assert_eq!(signature(&Key::new(5, Mode::Major)), "1 flat");
        assert_eq!(signature(&Key::new(3, Mode::Major)), "3 flats");
        assert_eq!(signature(&Key::new(2, Mode::Dorian)), "No sharps or flats");
        assert_eq!(signature(&Key::new(9, Mode::Minor)), "No sharps or flats");
        assert_eq!(
            signature(&Key::new(7, Mode::Mixolydian)),
            "No sharps or flats"
        );
    }
}
