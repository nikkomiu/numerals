//! Versioned JSON state. Every blob starts with `schema_version`. Older versions run through the
//! migration chain; newer versions fail without touching the caller's song.

use crate::song::{Lane, LaneConfig, Song};
use serde_json::Value;
use thiserror::Error;

/// The schema version this build writes.
pub const SCHEMA_VERSION: u32 = 2;

/// A migration from version `from` to `from + 1`, applied to the raw JSON.
pub struct Migration {
    pub from: u32,
    pub apply: fn(&mut Value) -> Result<(), StateError>,
}

/// Migrations shipped with this build, oldest first.
pub const MIGRATIONS: &[Migration] = &[Migration {
    from: 1,
    apply: v1_to_v2,
}];

/// Version 2 adds a melody to each section, a third (melody) output lane, and input echo.
fn v1_to_v2(v: &mut Value) -> Result<(), StateError> {
    let fail = |reason: &str| StateError::MigrationFailed {
        from: 1,
        reason: reason.into(),
    };
    let obj = v.as_object_mut().ok_or_else(|| fail("not an object"))?;
    if let Some(sections) = obj.get_mut("sections").and_then(Value::as_array_mut) {
        for s in sections {
            if let Some(s) = s.as_object_mut() {
                s.entry("melody")
                    .or_insert_with(|| Value::Array(Vec::new()));
            }
        }
    }
    let lanes = obj
        .get_mut("lanes")
        .and_then(Value::as_array_mut)
        .ok_or_else(|| fail("no lanes"))?;
    if lanes.len() == 2 {
        lanes.push(
            serde_json::to_value(LaneConfig::default_for(Lane::Melody))
                .map_err(|e| fail(&e.to_string()))?,
        );
    }
    obj.entry("echo_input").or_insert(Value::Bool(true));
    Ok(())
}

#[derive(Debug, Error)]
pub enum StateError {
    #[error("state is not valid JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("state has no schema_version")]
    MissingVersion,
    #[error(
        "state was saved by a newer version of Numerals (schema {found}, this build reads up to {supported})"
    )]
    NewerVersion { found: u32, supported: u32 },
    #[error("no migration from schema {0}")]
    NoMigration(u32),
    #[error("migration from schema {from} failed: {reason}")]
    MigrationFailed { from: u32, reason: String },
}

/// Serialize a song.
pub fn to_json(song: &Song) -> String {
    let mut song = song.clone();
    song.schema_version = SCHEMA_VERSION;
    serde_json::to_string(&song).expect("song serializes")
}

/// Load a song, migrating older versions.
pub fn from_json(text: &str) -> Result<Song, StateError> {
    from_json_with(text, SCHEMA_VERSION, MIGRATIONS)
}

/// Load a song with an explicit target version and migration chain. Exposed for tests.
pub fn from_json_with(
    text: &str,
    target: u32,
    migrations: &[Migration],
) -> Result<Song, StateError> {
    let mut value: Value = serde_json::from_str(text)?;
    let version = value
        .get("schema_version")
        .and_then(Value::as_u64)
        .ok_or(StateError::MissingVersion)? as u32;
    if version > target {
        return Err(StateError::NewerVersion {
            found: version,
            supported: target,
        });
    }
    let mut v = version;
    while v < target {
        let m = migrations
            .iter()
            .find(|m| m.from == v)
            .ok_or(StateError::NoMigration(v))?;
        (m.apply)(&mut value)?;
        v += 1;
        value["schema_version"] = Value::from(v);
    }
    let mut song: Song = serde_json::from_value(value)?;
    song.schema_version = target;
    song.sanitize();
    Ok(song)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::song::{ChordEvent, Content, PlayMode, TICKS_PER_QUARTER};
    use numerals_theory::{Chord, ChordSize, Key, Mode};

    fn sample() -> Song {
        let mut song = Song {
            linked: false,
            unlinked_tempo_bpm: 96.0,
            ..Song::default()
        };
        let id = song.add_section();
        let s = song.sections.iter_mut().find(|s| s.id == id).unwrap();
        s.key = Key::new(9, Mode::Minor);
        s.play_mode = PlayMode::Once;
        let mut c = Chord::diatonic(5);
        c.size = ChordSize::Seventh;
        c.borrowed_from = Some(Mode::HarmonicMinor);
        s.chords.push(ChordEvent {
            start_tick: 0,
            length_ticks: 4 * TICKS_PER_QUARTER,
            content: Content::Chord(c),
        });
        s.chords.push(ChordEvent {
            start_tick: 4 * TICKS_PER_QUARTER,
            length_ticks: 960,
            content: Content::Rest,
        });
        song.lanes[1].midi_out = true;
        song.lanes[1].channel = 9;
        song
    }

    #[test]
    fn round_trip_unchanged() {
        let song = sample();
        let text = to_json(&song);
        assert!(text.starts_with("{\"schema_version\":2"));
        let back = from_json(&text).unwrap();
        assert_eq!(back, song);
    }

    #[test]
    fn newer_version_fails_safely() {
        let text = to_json(&sample()).replacen("\"schema_version\":2", "\"schema_version\":99", 1);
        assert!(matches!(
            from_json(&text),
            Err(StateError::NewerVersion { found: 99, .. })
        ));
    }

    /// Songs saved before the on-screen piano had its own output get the default one.
    #[test]
    fn a_song_without_a_piano_output_gets_the_default() {
        let mut old: Value = serde_json::from_str(&to_json(&sample())).unwrap();
        let obj = old.as_object_mut().unwrap();
        obj.remove("piano").unwrap();
        obj.remove("piano_route").unwrap();
        let song = from_json(&old.to_string()).unwrap();
        assert_eq!(song.piano, LaneConfig::default_for(Lane::Piano));
        assert_eq!(song.piano_lane(), Lane::Piano);
    }

    #[test]
    fn missing_version_fails() {
        assert!(matches!(from_json("{}"), Err(StateError::MissingVersion)));
    }

    #[test]
    fn garbage_fails() {
        assert!(matches!(from_json("not json"), Err(StateError::Json(_))));
    }

    /// An old-version blob migrates through the chain. The test chain renames a field the way a
    /// real schema change would.
    #[test]
    fn old_version_migrates() {
        fn v2_to_v3(v: &mut Value) -> Result<(), StateError> {
            let obj = v.as_object_mut().ok_or(StateError::MigrationFailed {
                from: 2,
                reason: "not an object".into(),
            })?;
            if let Some(t) = obj.remove("tempo") {
                obj.insert("unlinked_tempo_bpm".into(), t);
            }
            Ok(())
        }
        let chain = [Migration {
            from: 2,
            apply: v2_to_v3,
        }];
        let mut old: Value = serde_json::from_str(&to_json(&sample())).unwrap();
        let obj = old.as_object_mut().unwrap();
        let t = obj.remove("unlinked_tempo_bpm").unwrap();
        obj.insert("tempo".into(), t);
        let song = from_json_with(&old.to_string(), 3, &chain).unwrap();
        assert_eq!(song.schema_version, 3);
        assert_eq!(song.unlinked_tempo_bpm, 96.0);

        // Without the migration the same blob cannot reach version 3.
        assert!(matches!(
            from_json_with(&old.to_string(), 3, &[]),
            Err(StateError::NoMigration(2))
        ));
    }

    /// A blob saved by version 1 (two lanes, no melody) loads with an empty melody and a default
    /// melody lane.
    #[test]
    fn version_1_blob_migrates() {
        let v1 = r#"{"schema_version":1,"sections":[{"id":1,"name":"A","key":{"tonic":0,"mode":"Major"},"beats_per_bar":4,"bars":4,"host_start":{"bar":1,"beat":1},"play_mode":"Loop","chords":[{"start_tick":0,"length_ticks":3840,"content":{"Chord":{"degree":1}}}]}],"active_section":1,"unlinked_tempo_bpm":120.0,"linked":true,"lanes":[{"lane":"Chords","midi_out":true,"channel":1,"audio_preview":true},{"lane":"Bass","midi_out":false,"channel":2,"audio_preview":false}],"next_section_id":2}"#;
        let song = from_json(v1).unwrap();
        assert_eq!(song.schema_version, 2);
        assert_eq!(song.sections[0].chords.len(), 1);
        assert!(song.sections[0].melody.is_empty());
        assert_eq!(song.lanes[2], LaneConfig::default_for(Lane::Melody));
        assert!(song.echo_input);
    }

    #[test]
    fn melody_round_trips_and_repairs() {
        use crate::song::MelodyNote;
        let mut song = sample();
        let n = |start_tick, length_ticks, step| MelodyNote {
            start_tick,
            length_ticks,
            step,
            alter: 0,
            velocity: 100,
        };
        let s = song.active_mut();
        s.add_note(n(960, 480, 4));
        s.add_note(n(0, 480, 2));
        s.add_note(n(0, 960, 0));
        assert_eq!(
            s.melody.iter().map(|n| n.step).collect::<Vec<_>>(),
            [0, 2, 4]
        );
        // Same pitch overlapping: the older note is cut short.
        s.add_note(n(240, 480, 0));
        assert_eq!(s.melody[0].length_ticks, 240);
        let back = from_json(&to_json(&song)).unwrap();
        assert_eq!(back, song);
    }

    #[test]
    fn sanitize_repairs_overlaps_and_ranges() {
        let mut song = sample();
        song.unlinked_tempo_bpm = 1000.0;
        song.lanes[0].channel = 0;
        let s = song.active_mut();
        s.chords.push(ChordEvent {
            start_tick: 480,
            length_ticks: 960,
            content: Content::Rest,
        });
        let text = to_json(&song);
        let back = from_json(&text).unwrap();
        assert_eq!(back.unlinked_tempo_bpm, 300.0);
        assert_eq!(back.lanes[0].channel, 1);
        let s = back.active();
        for w in s.chords.windows(2) {
            assert!(w[0].end_tick() <= w[1].start_tick);
        }
    }
}
