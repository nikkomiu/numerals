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
    Link,
    SidebarRight,
    PanelBottom,
    Keys,
    Grid,
    Outputs,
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
        Icon::SidebarRight | Icon::PanelBottom => {
            let r = Rect::from_center_size(o, vec2(14.0 * u, 12.0 * u));
            p.rect_stroke(r, 2.0 * u, st, egui::StrokeKind::Middle);
            match icon {
                Icon::SidebarRight => {
                    let x = r.max.x - 5.0 * u;
                    line(pos2(x, r.min.y), pos2(x, r.max.y));
                    p.rect_filled(
                        Rect::from_min_max(pos2(x, r.min.y), r.max).shrink(1.5 * u),
                        1.0,
                        c,
                    );
                }
                _ => {
                    let y = r.max.y - 4.5 * u;
                    line(pos2(r.min.x, y), pos2(r.max.x, y));
                    p.rect_filled(
                        Rect::from_min_max(pos2(r.min.x, y), r.max).shrink(1.5 * u),
                        1.0,
                        c,
                    );
                }
            }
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
    use super::theme::{PURPLE, degree_color};
    p.rect_filled(rect, rect.height() * 0.28, PURPLE[4]);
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
