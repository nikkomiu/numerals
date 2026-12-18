//! Small vector icons drawn with the painter, so the UI needs no icon font.

use egui::epaint::PathShape;
use egui::{Color32, Painter, Pos2, Rect, Stroke, Vec2, pos2, vec2};
use std::f32::consts::PI;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Chevron,
    Loop,
    Once,
    WinMinimize,
    WinMaximize,
    WinClose,
    Play,
    Stop,
    Plus,
    Minus,
    /// An arrow up and an arrow down: move earlier and later.
    Up,
    Down,
    /// A pencil: rename.
    Edit,
    /// A bin: remove.
    Trash,
    Link,
    SidebarRight,
    /// A circled "i": the chord inspector.
    Inspector,
    /// A painter's palette: the chord palette.
    Palette,
    Keys,
    Grid,
    Outputs,
    /// A speaker: the preview sound.
    Speaker,
    /// A 5-pin DIN socket: MIDI out.
    Midi,
    /// An acoustic guitar.
    Guitar,
    /// Piano keys beside notes on a grid: the melody lane.
    PianoRoll,
    /// Stacked notes: a chord.
    Chord,
    /// A note: the song.
    Song,
    /// Faders.
    Mixer,
    /// Three lines: the menu.
    Menu,
    /// A printer with a page coming out.
    Print,
    /// An arrow leaving a doorway: sign out.
    SignOut,
    /// A head and shoulders: the account.
    Account,
}

/// Paint `icon` centered in `rect` with color `c`.
pub fn paint(p: &Painter, rect: Rect, icon: Icon, c: Color32) {
    let s = rect.width().min(rect.height());
    let o = rect.center();
    let u = s / 16.0; // one unit on a 16x16 grid centered at `o`
    let at = |x: f32, y: f32| o + vec2(x * u, y * u);
    let st = Stroke::new(1.6 * u.max(0.8), c);
    let line = |a: Pos2, b: Pos2| p.line_segment([a, b], st);
    let poly = |pts: Vec<Pos2>, closed: bool| {
        p.add(if closed {
            PathShape::closed_line(pts, st)
        } else {
            PathShape::line(pts, st)
        });
    };
    let fill_poly = |pts: Vec<Pos2>| {
        p.add(PathShape::convex_polygon(pts, c, Stroke::NONE));
    };

    match icon {
        Icon::Play => fill_poly(vec![at(-4.0, -6.0), at(6.0, 0.0), at(-4.0, 6.0)]),
        Icon::Stop => {
            p.rect_filled(Rect::from_center_size(o, Vec2::splat(10.0 * u)), 2.0 * u, c);
        }
        Icon::Plus => {
            line(at(-5.5, 0.0), at(5.5, 0.0));
            line(at(0.0, -5.5), at(0.0, 5.5));
        }
        Icon::Minus => {
            line(at(-5.5, 0.0), at(5.5, 0.0));
        }
        Icon::Up => {
            line(at(0.0, 5.5), at(0.0, -5.0));
            poly(vec![at(-4.0, -1.0), at(0.0, -5.5), at(4.0, -1.0)], false);
        }
        Icon::Down => {
            line(at(0.0, -5.5), at(0.0, 5.0));
            poly(vec![at(-4.0, 1.0), at(0.0, 5.5), at(4.0, 1.0)], false);
        }
        Icon::Edit => {
            poly(
                vec![
                    at(3.5, -6.0),
                    at(6.0, -3.5),
                    at(-3.0, 5.5),
                    at(-6.5, 6.5),
                    at(-5.5, 3.0),
                ],
                true,
            );
            line(at(1.0, -3.5), at(3.5, -1.0));
        }
        Icon::Trash => {
            line(at(-6.0, -3.5), at(6.0, -3.5));
            poly(
                vec![at(-2.0, -3.5), at(-2.0, -6.0), at(2.0, -6.0), at(2.0, -3.5)],
                false,
            );
            poly(
                vec![at(-4.5, -3.5), at(-3.8, 6.0), at(3.8, 6.0), at(4.5, -3.5)],
                false,
            );
            line(at(-1.4, -0.5), at(-1.4, 3.5));
            line(at(1.4, -0.5), at(1.4, 3.5));
        }
        Icon::Link => {
            let r = 3.2;
            p.add(egui::Shape::rect_stroke(
                Rect::from_center_size(at(-2.6, 0.0), vec2(8.0 * u, 2.0 * r * u)),
                r * u,
                st,
                egui::StrokeKind::Middle,
            ));
            p.add(egui::Shape::rect_stroke(
                Rect::from_center_size(at(2.6, 0.0), vec2(8.0 * u, 2.0 * r * u)),
                r * u,
                st,
                egui::StrokeKind::Middle,
            ));
        }
        Icon::SidebarRight => {
            let r = Rect::from_center_size(o, vec2(14.0 * u, 12.0 * u));
            p.rect_stroke(r, 2.0 * u, st, egui::StrokeKind::Middle);
            let x = r.max.x - 5.0 * u;
            line(pos2(x, r.min.y), pos2(x, r.max.y));
            p.rect_filled(
                Rect::from_min_max(pos2(x, r.min.y), r.max).shrink(1.5 * u),
                1.0,
                c,
            );
        }
        Icon::WinMinimize => {
            line(at(-5.0, 0.0), at(5.0, 0.0));
        }
        Icon::WinMaximize => {
            p.rect_stroke(
                Rect::from_center_size(o, Vec2::splat(10.0 * u)),
                1.0 * u,
                st,
                egui::StrokeKind::Middle,
            );
        }
        Icon::WinClose => {
            line(at(-5.0, -5.0), at(5.0, 5.0));
            line(at(-5.0, 5.0), at(5.0, -5.0));
        }
        Icon::Loop => {
            // Two arcs chasing each other round, with arrowheads.
            let arc = |a0: f32, a1: f32| -> Vec<Pos2> {
                (0..=12)
                    .map(|i| {
                        let a = a0 + (a1 - a0) * i as f32 / 12.0;
                        at(5.5 * a.cos(), 5.5 * a.sin())
                    })
                    .collect()
            };
            poly(arc(PI * 1.15, PI * 1.95), false);
            poly(arc(PI * 0.15, PI * 0.95), false);
            let head = |a: f32, dir: f32| {
                let p0 = at(5.5 * a.cos(), 5.5 * a.sin());
                let t = vec2(-a.sin(), a.cos()) * dir;
                let n = vec2(a.cos(), a.sin());
                fill_poly(vec![
                    p0 + (t * 2.6) * u,
                    p0 + (-t * 0.6 + n * 2.2) * u,
                    p0 + (-t * 0.6 - n * 2.2) * u,
                ]);
            };
            head(PI * 1.95, 1.0);
            head(PI * 0.95, 1.0);
        }
        Icon::Once => {
            // An arrow running into a bar line.
            line(at(-6.0, 0.0), at(3.0, 0.0));
            fill_poly(vec![at(4.0, 0.0), at(0.5, -3.5), at(0.5, 3.5)]);
            line(at(6.0, -5.5), at(6.0, 5.5));
        }
        Icon::Chevron => {
            let pts = vec![at(-4.0, -2.0), at(0.0, 2.5), at(4.0, -2.0)];
            p.add(PathShape::line(pts, st));
        }
        Icon::Keys => {
            let r = Rect::from_center_size(o, vec2(14.0 * u, 11.0 * u));
            p.rect_stroke(r, 1.5 * u, st, egui::StrokeKind::Middle);
            for i in 1..4 {
                let x = r.min.x + r.width() * i as f32 / 4.0;
                line(pos2(x, r.center().y), pos2(x, r.max.y));
            }
            for i in [1.0, 2.0, 3.0] {
                let x = r.min.x + r.width() * i / 4.0;
                p.rect_filled(
                    Rect::from_center_size(pos2(x, r.min.y + 2.8 * u), vec2(2.4 * u, 5.5 * u)),
                    0.5,
                    c,
                );
            }
        }
        Icon::Guitar => {
            // An acoustic guitar on the diagonal: a figure-eight body, a neck and a head.
            p.circle_filled(at(-2.6, 2.8), 4.4 * u, c);
            p.circle_filled(at(-0.4, 0.6), 3.0 * u, c);
            line(at(0.8, -0.6), at(6.0, -5.8));
            p.rect_filled(
                Rect::from_center_size(at(6.6, -6.6), vec2(3.0 * u, 3.0 * u)),
                0.8 * u,
                c,
            );
        }
        Icon::PianoRoll => {
            // Piano keys down the left (white keys with black ones across them), and notes
            // lying across a grid beside them.
            for y in [-6.0, -2.0, 2.0, 6.0] {
                line(at(-7.0, y), at(-2.0, y));
            }
            line(at(-7.0, -6.0), at(-7.0, 6.0));
            for y in [-4.0, 0.0, 4.0] {
                p.rect_filled(
                    Rect::from_min_max(at(-7.0, y - 1.0), at(-4.0, y + 1.0)),
                    0.0,
                    c,
                );
            }
            for (x0, x1, y) in [(-0.5, 4.0, -4.0), (1.5, 7.0, 0.0), (-0.5, 3.0, 4.0)] {
                p.rect_filled(
                    Rect::from_min_max(at(x0, y - 1.3), at(x1, y + 1.3)),
                    0.8 * u,
                    c,
                );
            }
        }
        Icon::Chord => {
            // Three notes stacked, the way a chord is spelled.
            for (i, y) in [-4.5, 0.0, 4.5].into_iter().enumerate() {
                let shift = if i == 1 { 1.8 } else { 0.0 };
                p.rect_filled(
                    Rect::from_min_max(at(-5.5 + shift, y - 1.6), at(5.5 + shift, y + 1.6)),
                    1.2 * u,
                    c,
                );
            }
        }
        Icon::Song => {
            // An eighth note.
            p.circle_filled(at(-2.6, 4.2), 2.6 * u, c);
            line(at(-0.2, 3.8), at(-0.2, -6.5));
            poly(vec![at(-0.2, -6.5), at(5.5, -4.2), at(5.0, -1.0)], false);
        }
        Icon::SignOut => {
            // The doorway, open on the right, and the arrow going out through it.
            poly(
                vec![at(-1.0, -6.5), at(-6.5, -6.5), at(-6.5, 6.5), at(-1.0, 6.5)],
                false,
            );
            line(at(-2.5, 0.0), at(6.5, 0.0));
            poly(vec![at(3.5, -3.2), at(6.5, 0.0), at(3.5, 3.2)], false);
        }
        Icon::Account => {
            p.circle_stroke(at(0.0, -2.8), 3.2 * u, st);
            poly(
                vec![at(-6.0, 6.5), at(-5.0, 2.5), at(5.0, 2.5), at(6.0, 6.5)],
                false,
            );
        }
        Icon::Menu => {
            for y in [-4.5, 0.0, 4.5] {
                line(at(-6.0, y), at(6.0, y));
            }
        }
        Icon::Mixer => {
            // Three faders at different levels.
            for (x, k) in [(-5.0, -2.0), (0.0, 2.5), (5.0, -0.5)] {
                line(at(x, -6.5), at(x, 6.5));
                p.rect_filled(
                    Rect::from_center_size(at(x, k), vec2(5.0 * u, 3.0 * u)),
                    1.0 * u,
                    c,
                );
            }
        }
        Icon::Grid => {
            for (i, y) in [-4.5, 0.0, 4.5].into_iter().enumerate() {
                let (x0, x1) = [(-6.5, -1.0), (-2.5, 3.5), (1.5, 6.5)][i];
                p.rect_filled(
                    Rect::from_min_max(at(x0, y - 1.5), at(x1, y + 1.5)),
                    1.0 * u,
                    c,
                );
            }
        }
        Icon::Speaker => {
            fill_poly(vec![
                at(-6.5, -2.5),
                at(-3.5, -2.5),
                at(0.5, -6.0),
                at(0.5, 6.0),
                at(-3.5, 2.5),
                at(-6.5, 2.5),
            ]);
            for r in [3.5f32, 6.5] {
                let pts: Vec<Pos2> = (0..=8)
                    .map(|i| {
                        let a = -PI / 4.0 + PI / 2.0 * i as f32 / 8.0;
                        at(1.0 + r * a.cos(), r * a.sin())
                    })
                    .collect();
                p.add(PathShape::line(pts, st));
            }
        }
        Icon::Midi => {
            p.circle_stroke(o, 6.5 * u, st);
            for a in [0.0f32, 45.0, 90.0, 135.0, 180.0] {
                let a = (180.0 + a).to_radians();
                p.circle_filled(at(3.8 * a.cos(), 3.8 * a.sin() + 0.8), 1.0 * u, c);
            }
            line(at(-1.2, 5.3), at(1.2, 5.3));
        }
        Icon::Inspector => {
            p.circle_stroke(o, 6.5 * u, st);
            p.circle_filled(at(0.0, -3.2), 1.1 * u, c);
            line(at(0.0, -0.8), at(0.0, 3.8));
        }
        Icon::Palette => {
            // A round palette with a bite out of its lower right for the thumb, and three dabs.
            let pts: Vec<Pos2> = (0..40)
                .map(|i| {
                    let a = i as f32 / 40.0 * 2.0 * PI;
                    let bite = (a - PI / 4.0).cos().max(0.0).powf(8.0);
                    let r = 6.8 - 3.2 * bite;
                    at(r * a.cos(), r * a.sin() * 0.88)
                })
                .collect();
            poly(pts, true);
            for (x, y) in [(-3.0, -2.2), (0.6, -3.6), (-3.6, 1.6)] {
                p.circle_filled(at(x, y), 1.2 * u, c);
            }
        }
        Icon::Print => {
            // The paper going in, the body, and the printed page coming out.
            poly(
                vec![at(-4.0, -3.0), at(-4.0, -7.0), at(4.0, -7.0), at(4.0, -3.0)],
                false,
            );
            poly(
                vec![
                    at(-4.0, 3.0),
                    at(-7.0, 3.0),
                    at(-7.0, -3.0),
                    at(7.0, -3.0),
                    at(7.0, 3.0),
                    at(4.0, 3.0),
                ],
                false,
            );
            poly(
                vec![at(-4.0, 1.0), at(4.0, 1.0), at(4.0, 7.0), at(-4.0, 7.0)],
                true,
            );
            line(at(-2.0, 3.5), at(2.0, 3.5));
            line(at(-2.0, 5.0), at(1.0, 5.0));
            p.circle_filled(at(5.0, -1.0), 0.8 * u, c);
        }
        Icon::Outputs => {
            for (i, h) in [3.0, 6.0, 9.0, 5.0, 2.0].into_iter().enumerate() {
                let x = -6.0 + i as f32 * 3.0;
                line(at(x, -h / 2.0 - 1.0), at(x, h / 2.0 + 1.0));
            }
        }
    }
}

/// The app mark: a rounded square in the primary color with a stack of three thirds.
pub fn logo(p: &Painter, rect: Rect) {
    use super::theme::{degree_color, purple};
    p.rect_filled(rect, rect.height() * 0.28, purple(4));
    let inner = rect.shrink(rect.height() * 0.22);
    let h = inner.height() / 5.0;
    for (i, d) in [5u8, 3, 1].into_iter().enumerate() {
        let y = inner.min.y + h * (i as f32 * 2.0);
        let x0 = inner.min.x + inner.width() * 0.12 * i as f32;
        p.rect_filled(
            Rect::from_min_max(
                pos2(x0, y),
                pos2(inner.max.x - inner.width() * 0.12 * (2 - i) as f32, y + h),
            ),
            h * 0.5,
            if i == 2 {
                Color32::WHITE
            } else {
                super::theme::mix(degree_color(d), Color32::WHITE, 0.35)
            },
        );
    }
}
