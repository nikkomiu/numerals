//! Sheet music for Numerals songs.
//!
//! [`pdf`] lays the song out as a printable score; [`musicxml`] writes the same parts as
//! MusicXML for notation programs. Parts are chosen in [`Options`]: a melody staff, the piano as
//! a grand staff (chords in the right hand, the bass lane in the left), and guitar as staff,
//! tab, or both, using the same playable shapes as the fretboard.

mod engrave;
mod musicxml;
mod pdf;
mod piece;

pub use engrave::Paper;
pub use piece::{Piece, piece};

/// How the guitar part is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GuitarMode {
    #[default]
    Off,
    Staff,
    Tab,
    StaffAndTab,
}

/// What to print.
#[derive(Debug, Clone, PartialEq)]
pub struct Options {
    pub title: String,
    pub melody: bool,
    /// Treble and bass staves: chords and the bass lane.
    pub piano: bool,
    pub guitar: GuitarMode,
    /// Chord symbols above the music.
    pub symbols: bool,
    /// Roman numerals below it.
    pub numerals: bool,
    /// The song's author, arranger, subtitle, genre and copyright.
    pub details: bool,
    /// Every section, or only the open one.
    pub all_sections: bool,
    pub paper: Paper,
    /// The lanes' octave settings, so the notes match what plays.
    pub chord_octave: i8,
    pub bass_octave: i8,
    pub melody_octave: i8,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            title: String::new(),
            melody: true,
            piano: true,
            guitar: GuitarMode::Off,
            symbols: true,
            numerals: true,
            details: true,
            all_sections: true,
            paper: Paper::Letter,
            chord_octave: 0,
            bass_octave: 0,
            melody_octave: 0,
        }
    }
}

/// A laid-out score: its pages, ready to write as a PDF or to draw as a preview.
pub struct Layout {
    pages: Vec<pdf::Page>,
    title: String,
    info: numerals_model::SongInfo,
}

pub use pdf::Raster;

impl Layout {
    /// The number of pages.
    pub fn pages(&self) -> usize {
        self.pages.len()
    }

    /// A page's size in points.
    pub fn page_size(&self, i: usize) -> Option<(f32, f32)> {
        self.pages.get(i).map(pdf::Page::sheet)
    }

    /// Draw page `i` at `scale` pixels per point (1 is 72 dpi).
    pub fn render(&self, i: usize, scale: f32) -> Option<Raster> {
        self.pages.get(i).map(|p| p.render(scale))
    }

    /// The whole score as a PDF file.
    pub fn pdf(&self) -> Vec<u8> {
        pdf::write(&self.pages, &self.title, &self.info)
    }
}

/// Lay the score out in pages.
pub fn layout(song: &numerals_model::Song, opts: &Options) -> Layout {
    let p = piece(song, opts);
    Layout {
        pages: engrave::engrave(&p, opts),
        title: opts.title.clone(),
        info: p.info,
    }
}

/// The score as a PDF file.
pub fn pdf(song: &numerals_model::Song, opts: &Options) -> Vec<u8> {
    layout(song, opts).pdf()
}

/// The score as a MusicXML (partwise, uncompressed) document.
pub fn musicxml(song: &numerals_model::Song, opts: &Options) -> String {
    musicxml::write(&piece(song, opts))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_holds_its_bars_however_full() {
        use numerals_model::{MelodyNote, Song};
        for beats in numerals_model::METERS {
            let mut song = Song::default();
            let sec = &mut song.sections[0];
            sec.beats_per_bar = beats;
            sec.bars = 8;
            // Sixteenths all the way through: the fullest a bar gets.
            let step = numerals_model::TICKS_PER_QUARTER / 4;
            sec.melody = (0..sec.len_ticks() / step)
                .map(|i| MelodyNote {
                    start_tick: i * step,
                    length_ticks: step,
                    step: 0,
                    alter: 0,
                    velocity: 80,
                })
                .collect();
            let opts = Options::default();
            let piece = piece(&song, &opts);
            let pages = engrave::engrave(&piece, &opts);
            let lines = 8_usize.div_ceil(engrave::bars_per_line(beats));
            assert_eq!(
                pages.iter().map(|p| p.systems).sum::<usize>(),
                lines,
                "{beats} beats"
            );
            let (w, h) = opts.paper.size();
            let sheet = pages[0].sheet();
            assert!((sheet.0 - w).abs() < 0.1 && (sheet.1 - h).abs() < 0.1);
        }
    }

    #[test]
    fn exports_carry_the_song_details() {
        let mut song = numerals_model::Song::default();
        song.info.author = "Ada & Co".into();
        song.info.copyright = "© 2026".into();
        song.info.subtitle = "A tune.".into();
        let mut opts = Options {
            title: "Lift".into(),
            ..Options::default()
        };
        let xml = musicxml(&song, &opts);
        assert!(xml.contains("<creator type=\"composer\">Ada &amp; Co</creator>"));
        assert!(xml.contains("<rights>© 2026</rights>"));
        assert!(xml.contains("A tune."));
        let file = pdf(&song, &opts);
        assert!(file.windows(8).any(|w| w == b"/Author "));
        opts.details = false;
        assert!(!musicxml(&song, &opts).contains("Ada"));
    }

    #[test]
    fn renders_a_preview_with_ink_on_it() {
        let song = numerals_model::Song::default();
        let l = layout(&song, &Options::default());
        assert!(l.pages() >= 1);
        let (w, h) = l.page_size(0).unwrap();
        let r = l.render(0, 0.5).unwrap();
        assert_eq!(
            (r.width, r.height),
            ((w * 0.5).ceil() as usize, (h * 0.5).ceil() as usize)
        );
        assert!(
            r.rgba.as_chunks::<4>().0.iter().any(|p| p[0] < 128),
            "no dark pixels"
        );
        assert!(
            r.rgba.as_chunks::<4>().0.iter().all(|p| p[3] == 255),
            "the paper is opaque"
        );
    }
}
