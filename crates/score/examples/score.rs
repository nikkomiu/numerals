//! Render a song file as PDF and MusicXML: `cargo run -p numerals-score --example score -- in.numerals out`
//! writes `out.pdf` and `out.musicxml`.

use numerals_score::{GuitarMode, Options};

fn main() {
    let mut args = std::env::args().skip(1);
    let (Some(input), Some(out)) = (args.next(), args.next()) else {
        eprintln!("usage: score <song.numerals> <output without extension>");
        std::process::exit(2);
    };
    let text = std::fs::read_to_string(&input).expect("read the song");
    let song = numerals_model::from_json(&text).expect("a Numerals song");
    let opts = Options {
        title: "Numerals".into(),
        guitar: GuitarMode::StaffAndTab,
        ..Options::default()
    };
    let layout = numerals_score::layout(&song, &opts);
    std::fs::write(format!("{out}.pdf"), layout.pdf()).expect("write");
    // One page (the first, or `PAGE`, counted from 0) as the preview draws it, as a PPM image.
    let t = std::time::Instant::now();
    let page: usize = std::env::var("PAGE")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(0);
    if let Some(r) = layout.render(page, 2.0) {
        eprintln!(
            "rendered page {} at {}x{} in {:?}",
            page + 1,
            r.width,
            r.height,
            t.elapsed()
        );
        let mut ppm = format!("P6\n{} {}\n255\n", r.width, r.height).into_bytes();
        for px in r.rgba.as_chunks::<4>().0 {
            ppm.extend_from_slice(&px[..3]);
        }
        std::fs::write(format!("{out}-page{}.ppm", page + 1), ppm).expect("write");
    }
    std::fs::write(
        format!("{out}.musicxml"),
        numerals_score::musicxml(&song, &opts),
    )
    .expect("write");
}
