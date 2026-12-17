//! A small PDF writer: pages of lines, filled shapes, text in the standard Helvetica fonts, and
//! music glyphs from Bravura drawn as outlines (so no font is embedded).
//!
//! Coordinates are in points from the page's top-left corner, y going down; the writer flips
//! them to PDF's bottom-left origin.
//!
//! Each page also keeps the same drawing as vector paths, so it can be rasterised for a preview
//! ([`Page::render`]). The preview draws text with Noto Sans at the Helvetica positions, so it
//! matches the PDF's layout exactly and its letter shapes closely.

use flate2::Compression;
use flate2::write::ZlibEncoder;
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::prelude::{LocationRef, Size};
use skrifa::{FontRef, MetadataProvider};
use std::collections::HashMap;
use std::fmt::Write as _;
use std::io::Write as _;
use vello_cpu::kurbo::{self, Affine, BezPath, Shape as _};

static BRAVURA: &[u8] = include_bytes!("../../plugin/assets/fonts/Bravura.otf");
static SANS: &[u8] = include_bytes!("../../plugin/assets/fonts/NotoSans-Regular.ttf");

/// Bravura's glyphs as PDF path operators in font units, cached by code point.
pub struct Glyphs {
    font: FontRef<'static>,
    upm: f32,
    paths: HashMap<char, Option<(String, f32)>>,
    /// The same glyphs as paths in font units (y up), for the preview.
    shapes: HashMap<char, Option<BezPath>>,
    sans: FontRef<'static>,
    sans_upm: f32,
    sans_shapes: HashMap<char, Option<BezPath>>,
}

/// Collects an outline as a kurbo path, in font units.
struct BezPen<'a>(&'a mut BezPath);

impl OutlinePen for BezPen<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.move_to((x as f64, y as f64));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.line_to((x as f64, y as f64));
    }
    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        self.0.quad_to((cx as f64, cy as f64), (x as f64, y as f64));
    }
    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        self.0.curve_to(
            (cx0 as f64, cy0 as f64),
            (cx1 as f64, cy1 as f64),
            (x as f64, y as f64),
        );
    }
    fn close(&mut self) {
        self.0.close_path();
    }
}

fn outline(font: &FontRef<'static>, c: char) -> Option<BezPath> {
    let gid = font.charmap().map(c)?;
    let outline = font.outline_glyphs().get(gid)?;
    let mut path = BezPath::new();
    outline
        .draw(
            DrawSettings::unhinted(Size::unscaled(), LocationRef::default()),
            &mut BezPen(&mut path),
        )
        .ok()?;
    Some(path)
}

struct Pen<'a>(&'a mut String);

impl OutlinePen for Pen<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        let _ = write!(self.0, "{} {} m ", x.round(), y.round());
    }
    fn line_to(&mut self, x: f32, y: f32) {
        let _ = write!(self.0, "{} {} l ", x.round(), y.round());
    }
    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        // As a cubic; the start point is not known here, so use the control point twice.
        let _ = write!(
            self.0,
            "{} {} {} {} {} {} c ",
            cx.round(),
            cy.round(),
            cx.round(),
            cy.round(),
            x.round(),
            y.round()
        );
    }
    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        let _ = write!(
            self.0,
            "{} {} {} {} {} {} c ",
            cx0.round(),
            cy0.round(),
            cx1.round(),
            cy1.round(),
            x.round(),
            y.round()
        );
    }
    fn close(&mut self) {
        self.0.push_str("h ");
    }
}

impl Default for Glyphs {
    fn default() -> Self {
        let font = FontRef::new(BRAVURA).expect("Bravura is a valid font");
        let upm = font
            .metrics(Size::unscaled(), LocationRef::default())
            .units_per_em as f32;
        let sans = FontRef::new(SANS).expect("Noto Sans is a valid font");
        let sans_upm = sans
            .metrics(Size::unscaled(), LocationRef::default())
            .units_per_em as f32;
        Glyphs {
            font,
            upm,
            paths: HashMap::new(),
            shapes: HashMap::new(),
            sans,
            sans_upm,
            sans_shapes: HashMap::new(),
        }
    }
}

impl Glyphs {
    /// The glyph's path and advance width, both in font units.
    fn get(&mut self, c: char) -> Option<&(String, f32)> {
        let font = &self.font;
        self.paths
            .entry(c)
            .or_insert_with(|| {
                let gid = font.charmap().map(c)?;
                let outline = font.outline_glyphs().get(gid)?;
                let mut s = String::new();
                outline
                    .draw(
                        DrawSettings::unhinted(Size::unscaled(), LocationRef::default()),
                        &mut Pen(&mut s),
                    )
                    .ok()?;
                let adv = font
                    .glyph_metrics(Size::unscaled(), LocationRef::default())
                    .advance_width(gid)
                    .unwrap_or(0.0);
                Some((s, adv))
            })
            .as_ref()
    }

    /// A music glyph's path in font units.
    fn shape(&mut self, c: char) -> Option<&BezPath> {
        let font = &self.font;
        self.shapes
            .entry(c)
            .or_insert_with(|| outline(font, c))
            .as_ref()
    }

    /// A text character's path in Noto Sans units.
    fn sans_shape(&mut self, c: char) -> Option<&BezPath> {
        let font = &self.sans;
        self.sans_shapes
            .entry(c)
            .or_insert_with(|| outline(font, c))
            .as_ref()
    }

    /// A glyph's width at a font size.
    pub fn width(&mut self, c: char, size: f32) -> f32 {
        let upm = self.upm;
        self.get(c).map_or(0.0, |(_, a)| a * size / upm)
    }
}

/// Approximate Helvetica widths (per 1000) for printable ASCII.
fn helvetica_width(c: char, bold: bool) -> f32 {
    let w = match c {
        ' ' | '!' | ',' | '.' | '/' | ':' | ';' | 'I' | 'f' | 't' => 278.0,
        'i' | 'j' | 'l' => 222.0,
        '(' | ')' | '-' | 'r' | '[' | ']' => 333.0,
        '0'..='9'
        | '#'
        | '$'
        | '?'
        | 'L'
        | 'a'
        | 'b'
        | 'd'
        | 'e'
        | 'g'
        | 'h'
        | 'n'
        | 'o'
        | 'p'
        | 'q'
        | 'u' => 556.0,
        'c' | 'k' | 's' | 'v' | 'x' | 'y' | 'z' | 'J' => 500.0,
        '+' | '=' | '<' | '>' => 584.0,
        'm' | 'M' => 833.0,
        'w' | 'C' | 'D' | 'H' | 'N' | 'R' | 'U' => 722.0,
        'G' | 'O' | 'Q' => 778.0,
        'W' => 944.0,
        'F' | 'T' | 'Z' => 611.0,
        '\u{b0}' => 400.0,
        _ => 667.0,
    };
    if bold { w * 1.06 } else { w }
}

/// Characters outside Helvetica's set, drawn with Bravura's chord-symbol glyphs instead.
fn symbol_glyph(c: char) -> Option<char> {
    Some(match c {
        '\u{266d}' => '\u{ED60}',             // ♭ csymAccidentalFlat
        '\u{266f}' => '\u{ED62}',             // ♯ csymAccidentalSharp
        '\u{266e}' => '\u{ED61}',             // ♮
        '\u{1d12b}' => '\u{ED64}',            // 𝄫
        '\u{1d12a}' => '\u{ED63}',            // 𝄪
        '\u{394}' | '\u{25b3}' => '\u{E873}', // Δ csymMajorSeventh
        '\u{f8}' => '\u{E871}',               // ø csymHalfDiminished
        '\u{b0}' => '\u{E870}',               // ° csymDiminished
        _ => return None,
    })
}

/// One mark on a page, for the preview: in points, y down.
enum Item {
    /// Filled, in a grey level (0 black, 1 white).
    Fill(BezPath, f32),
    /// Stroked at a width.
    Stroke(BezPath, f32),
}

/// One page being drawn.
pub struct Page {
    pub w: f32,
    pub h: f32,
    /// What the content, laid out on a `w` by `h` sheet, is scaled by to print.
    pub zoom: f32,
    /// How many lines of music are on the page.
    #[cfg(test)]
    pub systems: usize,
    ops: String,
    items: Vec<Item>,
}

/// A page drawn as pixels: premultiplied RGBA, row by row.
pub struct Raster {
    pub width: usize,
    pub height: usize,
    pub rgba: Vec<u8>,
}

impl Page {
    pub fn new(w: f32, h: f32) -> Self {
        Page {
            w,
            h,
            zoom: 1.0,
            #[cfg(test)]
            systems: 0,
            ops: String::new(),
            items: Vec::new(),
        }
    }

    /// The size of the printed sheet, in points.
    pub fn sheet(&self) -> (f32, f32) {
        (self.w * self.zoom, self.h * self.zoom)
    }

    /// Draw the page at `scale` pixels per point, on white.
    pub fn render(&self, scale: f32) -> Raster {
        use vello_cpu::color::{OpaqueColor, Srgb};
        let (w, h) = self.sheet();
        let width = (w * scale).ceil().clamp(1.0, 8192.0) as u16;
        let height = (h * scale).ceil().clamp(1.0, 8192.0) as u16;
        let mut ctx = vello_cpu::RenderContext::new(width, height);
        ctx.set_paint(OpaqueColor::<Srgb>::WHITE);
        ctx.fill_rect(&kurbo::Rect::new(0.0, 0.0, width as f64, height as f64));
        ctx.set_transform(Affine::scale((scale * self.zoom) as f64));
        for item in &self.items {
            match item {
                Item::Fill(path, grey) => {
                    ctx.set_paint(OpaqueColor::<Srgb>::new([*grey, *grey, *grey]));
                    ctx.fill_path(path);
                }
                Item::Stroke(path, w) => {
                    ctx.set_paint(OpaqueColor::<Srgb>::BLACK);
                    ctx.set_stroke(kurbo::Stroke::new(*w as f64));
                    ctx.stroke_path(path);
                }
            }
        }
        let mut pix = vello_cpu::Pixmap::new(width, height);
        ctx.render(&mut pix, &mut vello_cpu::Resources::new());
        Raster {
            width: width as usize,
            height: height as usize,
            rgba: pix.data_as_u8_slice().to_vec(),
        }
    }

    fn fill_rect_item(&mut self, x: f32, y: f32, w: f32, h: f32, grey: f32) {
        let r = kurbo::Rect::new(x as f64, y as f64, (x + w) as f64, (y + h) as f64);
        self.items.push(Item::Fill(r.to_path(0.1), grey));
    }

    fn y(&self, y: f32) -> f32 {
        self.h - y
    }

    pub fn line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, width: f32) {
        let mut path = BezPath::new();
        path.move_to((x0 as f64, y0 as f64));
        path.line_to((x1 as f64, y1 as f64));
        self.items.push(Item::Stroke(path, width));
        let (y0, y1) = (self.y(y0), self.y(y1));
        let _ = writeln!(
            self.ops,
            "{width:.2} w {x0:.2} {y0:.2} m {x1:.2} {y1:.2} l S"
        );
    }

    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32) {
        self.fill_rect_item(x, y, w, h, 0.0);
        let y = self.y(y + h);
        let _ = writeln!(self.ops, "{x:.2} {y:.2} {w:.2} {h:.2} re f");
    }

    /// A white rectangle, to clear lines behind tab numbers.
    pub fn white_rect(&mut self, x: f32, y: f32, w: f32, h: f32) {
        self.fill_rect_item(x, y, w, h, 1.0);
        let y = self.y(y + h);
        let _ = writeln!(self.ops, "1 g {x:.2} {y:.2} {w:.2} {h:.2} re f 0 g");
    }

    /// A tie or slur: a filled crescent from (x0, y) to (x1, y), bulging by `bend` (negative
    /// is up).
    pub fn tie(&mut self, x0: f32, x1: f32, y: f32, bend: f32) {
        {
            // The same crescent, y down.
            let t = 0.6_f32.copysign(bend);
            let (cx0, cx1) = (x0 + (x1 - x0) * 0.25, x0 + (x1 - x0) * 0.75);
            let p = |x: f32, y: f32| (x as f64, y as f64);
            let mut path = BezPath::new();
            path.move_to(p(x0, y));
            path.curve_to(p(cx0, y + bend), p(cx1, y + bend), p(x1, y));
            path.curve_to(p(cx1, y + bend - t), p(cx0, y + bend - t), p(x0, y));
            path.close_path();
            self.items.push(Item::Fill(path, 0.0));
        }
        let yy = self.y(y);
        let b = -bend;
        let t = 0.6_f32.copysign(b);
        let (cx0, cx1) = (x0 + (x1 - x0) * 0.25, x0 + (x1 - x0) * 0.75);
        let _ = writeln!(
            self.ops,
            "{x0:.2} {yy:.2} m {cx0:.2} {:.2} {cx1:.2} {:.2} {x1:.2} {yy:.2} c {cx1:.2} {:.2} {cx0:.2} {:.2} {x0:.2} {yy:.2} c f",
            yy + b,
            yy + b,
            yy + b - t,
            yy + b - t
        );
    }

    /// A music glyph with its origin at (x, y), at `size` points per em.
    pub fn glyph(&mut self, g: &mut Glyphs, c: char, x: f32, y: f32, size: f32) {
        let upm = g.upm;
        if let Some(shape) = g.shape(c) {
            let s = (size / upm) as f64;
            let at = Affine::translate((x as f64, y as f64)) * Affine::scale_non_uniform(s, -s);
            self.items.push(Item::Fill(at * shape.clone(), 0.0));
        }
        let Some((path, _)) = g.get(c) else { return };
        let s = size / upm;
        let y = self.y(y);
        let _ = writeln!(self.ops, "q {s:.5} 0 0 {s:.5} {x:.2} {y:.2} cm {path}f Q");
    }

    /// Text with its left end at `x` and baseline at `y`. Returns its width.
    pub fn text(&mut self, g: &mut Glyphs, s: &str, x: f32, y: f32, size: f32, bold: bool) -> f32 {
        let mut at = x;
        let mut run = String::new();
        let font = if bold { "F2" } else { "F1" };
        let flush = |page: &mut Page, run: &mut String, at: f32| {
            if !run.is_empty() {
                let mut esc = String::new();
                for ch in run.chars() {
                    match ch {
                        '(' | ')' | '\\' => {
                            esc.push('\\');
                            esc.push(ch);
                        }
                        c if (c as u32) < 128 => esc.push(c),
                        c if (c as u32) < 256 => {
                            let _ = write!(esc, "\\{:03o}", c as u32);
                        }
                        _ => esc.push('?'),
                    }
                }
                let y = page.y(y);
                let _ = writeln!(
                    page.ops,
                    "BT /{font} {size:.2} Tf {at:.2} {y:.2} Td ({esc}) Tj ET"
                );
                run.clear();
            }
        };
        let mut run_start = x;
        for ch in s.chars() {
            if let Some(gl) = symbol_glyph(ch) {
                flush(self, &mut run, run_start);
                let gs = size * 1.0;
                // Chord-symbol glyphs sit on the baseline; raise the accidentals a little.
                let lift = if matches!(gl, '\u{ED60}'..='\u{ED64}') {
                    size * 0.12
                } else {
                    size * 0.05
                };
                self.glyph(g, gl, at, y - lift, gs);
                at += g.width(gl, gs) + size * 0.04;
                run_start = at;
            } else {
                if run.is_empty() {
                    run_start = at;
                }
                run.push(ch);
                let upm = g.sans_upm;
                if let Some(shape) = g.sans_shape(ch) {
                    let k = (size / upm) as f64;
                    let tf =
                        Affine::translate((at as f64, y as f64)) * Affine::scale_non_uniform(k, -k);
                    let path = tf * shape.clone();
                    if bold {
                        // No bold face is bundled: thicken the regular one.
                        self.items.push(Item::Stroke(path.clone(), size * 0.045));
                    }
                    self.items.push(Item::Fill(path, 0.0));
                }
                at += helvetica_width(ch, bold) * size / 1000.0;
            }
        }
        flush(self, &mut run, run_start);
        at - x
    }
}

/// The width text would take.
pub fn text_width(g: &mut Glyphs, s: &str, size: f32, bold: bool) -> f32 {
    s.chars()
        .map(|ch| match symbol_glyph(ch) {
            Some(gl) => g.width(gl, size) + size * 0.04,
            None => helvetica_width(ch, bold) * size / 1000.0,
        })
        .sum()
}

/// Write pages as a PDF file.
pub fn write(pages: &[Page], title: &str, info: &numerals_model::SongInfo) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    let mut offsets: Vec<usize> = Vec::new();
    let obj = |out: &mut Vec<u8>, offsets: &mut Vec<usize>, body: &[u8]| {
        offsets.push(out.len());
        let n = offsets.len();
        let _ = writeln!(out, "{n} 0 obj");
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    };
    out.extend_from_slice(b"%PDF-1.4\n%\xe2\xe3\xcf\xd3\n");
    // 1 catalog, 2 pages, 3 and 4 fonts, 5 info, then a page and its content per page.
    let first_page = 6;
    let kids: Vec<String> = (0..pages.len())
        .map(|i| format!("{} 0 R", first_page + 2 * i))
        .collect();
    obj(&mut out, &mut offsets, b"<< /Type /Catalog /Pages 2 0 R >>");
    obj(
        &mut out,
        &mut offsets,
        format!(
            "<< /Type /Pages /Kids [{}] /Count {} >>",
            kids.join(" "),
            pages.len()
        )
        .as_bytes(),
    );
    obj(
        &mut out,
        &mut offsets,
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>",
    );
    obj(
        &mut out,
        &mut offsets,
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>",
    );
    // Document properties, as UTF-16 so any language reads back.
    let hex = |s: &str| {
        let units: String = s.encode_utf16().map(|u| format!("{u:04X}")).collect();
        format!("<FEFF{units}>")
    };
    let mut properties = format!("/Title {} /Producer (Numerals)", hex(title));
    for (key, value) in [
        ("Author", &info.author),
        ("Subject", &info.subtitle),
        ("Keywords", &info.genre),
    ] {
        if !value.trim().is_empty() {
            properties.push_str(&format!(" /{key} {}", hex(value.trim())));
        }
    }
    obj(
        &mut out,
        &mut offsets,
        format!("<< {properties} >>").as_bytes(),
    );
    for (i, p) in pages.iter().enumerate() {
        let content = first_page + 2 * i + 1;
        obj(
            &mut out,
            &mut offsets,
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {:.0} {:.0}] /Resources << /Font << /F1 3 0 R /F2 4 0 R >> >> /Contents {content} 0 R >>",
                p.sheet().0,
                p.sheet().1
            )
            .as_bytes(),
        );
        let mut z = ZlibEncoder::new(Vec::new(), Compression::default());
        let _ = writeln!(z, "{z0:.4} 0 0 {z0:.4} 0 0 cm", z0 = p.zoom);
        let _ = z.write_all(p.ops.as_bytes());
        let data = z.finish().unwrap_or_default();
        let mut body = format!(
            "<< /Length {} /Filter /FlateDecode >>\nstream\n",
            data.len()
        )
        .into_bytes();
        body.extend_from_slice(&data);
        body.extend_from_slice(b"\nendstream");
        obj(&mut out, &mut offsets, &body);
    }
    let xref = out.len();
    let _ = write!(out, "xref\n0 {}\n0000000000 65535 f \n", offsets.len() + 1);
    for o in &offsets {
        let _ = writeln!(out, "{o:010} 00000 n ");
    }
    let _ = write!(
        out,
        "trailer\n<< /Size {} /Root 1 0 R /Info 5 0 R >>\nstartxref\n{xref}\n%%EOF\n",
        offsets.len() + 1
    );
    out
}
