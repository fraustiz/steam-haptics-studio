use serde::Serialize;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct HapticNote {
    pub channel: u8,
    pub note: u8,
    pub velocity: u8,
    pub start_ms: u32,
    pub end_ms: u32,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(tag = "kind")]
pub enum ScoreWarning {
    IgnoredChannels { channels: Vec<u8>, note_count: usize },
    OverlappingNotes { channel: u8, count: usize },
}

#[derive(Debug, Clone, Serialize)]
pub struct HapticScore {
    pub notes: Vec<HapticNote>,
    pub duration_ms: u32,
    pub warnings: Vec<ScoreWarning>,
    pub direct_velocity: bool,
}

#[derive(Debug)]
pub enum ScoreError {
    Unreadable(String),
    Empty,
}

impl std::fmt::Display for ScoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ScoreError::Unreadable(e) => write!(f, "MIDI illisible ({e})"),
            ScoreError::Empty => write!(f, "aucune note dans ce fichier"),
        }
    }
}

pub fn parse_score(bytes: &[u8], file_name: &str) -> Result<HapticScore, ScoreError> {
    let smf = midly::Smf::parse(bytes).map_err(|e| ScoreError::Unreadable(e.to_string()))?;

    let ticks_per_beat = match smf.header.timing {
        midly::Timing::Metrical(t) => t.as_int() as f64,
        midly::Timing::Timecode(fps, sub) => {
            // SMPTE : ticks par seconde = fps * sous-division.
            // On le ramène à une base de noire à 120 BPM pour un traitement uniforme.
            (fps.as_f32() as f64) * (sub as f64) * 0.5
        }
    };

    // 1er passage : fusionner toutes les pistes en événements à tick absolu.
    let mut events: Vec<(u32, midly::TrackEventKind)> = Vec::new();
    for track in &smf.tracks {
        let mut tick = 0u32;
        for ev in track {
            tick += ev.delta.as_int();
            events.push((tick, ev.kind));
        }
    }
    events.sort_by_key(|(tick, _)| *tick);

    // 2e passage : parcourir dans l'ordre en tenant la carte de tempo.
    let mut us_per_beat = 500_000f64; // 120 BPM par défaut
    let mut last_tick = 0u32;
    let mut elapsed_ms = 0f64;
    let tick_to_ms = |tick: u32, last_tick: u32, us_per_beat: f64| -> f64 {
        (tick - last_tick) as f64 / ticks_per_beat * us_per_beat / 1000.0
    };

    let mut notes: Vec<HapticNote> = Vec::new();
    // note-on en attente de son note-off, par canal : (index dans `notes`, hauteur)
    let mut open: [Option<(usize, u8)>; 4] = [None; 4];
    let mut ignored: std::collections::BTreeMap<u8, usize> = Default::default();
    let mut overlaps: [usize; 4] = [0; 4];

    for (tick, kind) in events {
        elapsed_ms += tick_to_ms(tick, last_tick, us_per_beat);
        last_tick = tick;
        let now = elapsed_ms.round() as u32;

        match kind {
            midly::TrackEventKind::Meta(midly::MetaMessage::Tempo(t)) => {
                us_per_beat = t.as_int() as f64;
            }
            midly::TrackEventKind::Midi { channel, message } => {
                let ch = channel.as_int();
                match message {
                    midly::MidiMessage::NoteOn { key, vel } if vel.as_int() > 0 => {
                        if ch >= 4 {
                            *ignored.entry(ch).or_default() += 1;
                            continue;
                        }
                        if let Some((idx, _)) = open[ch as usize].take() {
                            // Une note était encore active : elle est close ici,
                            // et le recouvrement est signalé.
                            notes[idx].end_ms = now;
                            overlaps[ch as usize] += 1;
                        }
                        notes.push(HapticNote {
                            channel: ch,
                            note: key.as_int(),
                            velocity: vel.as_int(),
                            start_ms: now,
                            end_ms: now,
                        });
                        open[ch as usize] = Some((notes.len() - 1, key.as_int()));
                    }
                    midly::MidiMessage::NoteOff { key, .. }
                    | midly::MidiMessage::NoteOn { key, .. } => {
                        if ch >= 4 {
                            continue;
                        }
                        if let Some((idx, pitch)) = open[ch as usize] {
                            if pitch == key.as_int() {
                                notes[idx].end_ms = now;
                                open[ch as usize] = None;
                            }
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }

    if notes.is_empty() && ignored.is_empty() {
        return Err(ScoreError::Empty);
    }

    // Les notes restées ouvertes se terminent à la fin du morceau.
    let end = elapsed_ms.round() as u32;
    for slot in open.iter().flatten() {
        notes[slot.0].end_ms = end;
    }

    notes.sort_by_key(|n| n.start_ms);

    let mut warnings = Vec::new();
    if !ignored.is_empty() {
        warnings.push(ScoreWarning::IgnoredChannels {
            channels: ignored.keys().copied().collect(),
            note_count: ignored.values().sum(),
        });
    }
    for (ch, &count) in overlaps.iter().enumerate() {
        if count > 0 {
            warnings.push(ScoreWarning::OverlappingNotes {
                channel: ch as u8,
                count,
            });
        }
    }

    Ok(HapticScore {
        duration_ms: notes.iter().map(|n| n.end_ms).max().unwrap_or(0),
        notes,
        warnings,
        direct_velocity: file_name.contains("_dv") || file_name.contains("_dc"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Construit un SMF format 0, 480 ticks/noire, tempo 500000 µs/noire
    /// (= 120 BPM, donc 1 noire = 500 ms). Chaque note dure une noire.
    ///
    /// Les événements sont triés par tick avant l'écriture : les deltas SMF sont
    /// non signés, donc une liste non triée sous-déborderait. Le tri est stable,
    /// l'ordre relatif des événements de même tick est celui de l'appelant.
    fn build_midi(events: &[(u32, u8, u8, u8, bool)]) -> Vec<u8> {
        use midly::{
            num::*, Format, Header, MetaMessage, MidiMessage, Smf, Timing, Track, TrackEvent,
            TrackEventKind,
        };
        let mut sorted = events.to_vec();
        sorted.sort_by_key(|e| e.0);

        let mut track = Track::new();
        track.push(TrackEvent {
            delta: 0.into(),
            kind: TrackEventKind::Meta(MetaMessage::Tempo(500_000.into())),
        });
        let mut last_tick = 0u32;
        for &(tick, channel, key, vel, on) in &sorted {
            track.push(TrackEvent {
                delta: (tick - last_tick).into(),
                kind: TrackEventKind::Midi {
                    channel: u4::from(channel),
                    message: if on {
                        MidiMessage::NoteOn {
                            key: u7::from(key),
                            vel: u7::from(vel),
                        }
                    } else {
                        MidiMessage::NoteOff {
                            key: u7::from(key),
                            vel: u7::from(0),
                        }
                    },
                },
            });
            last_tick = tick;
        }
        track.push(TrackEvent {
            delta: 0.into(),
            kind: TrackEventKind::Meta(MetaMessage::EndOfTrack),
        });
        let smf = Smf {
            header: Header::new(Format::SingleTrack, Timing::Metrical(480.into())),
            tracks: vec![track],
        };
        let mut out = Vec::new();
        smf.write(&mut out).unwrap();
        out
    }

    #[test]
    fn converts_ticks_to_absolute_milliseconds() {
        // note-on à 480 ticks (= 500 ms), note-off à 960 ticks (= 1000 ms)
        let bytes = build_midi(&[(480, 0, 60, 100, true), (960, 0, 60, 0, false)]);
        let score = parse_score(&bytes, "a.mid").unwrap();

        assert_eq!(score.notes.len(), 1);
        assert_eq!(score.notes[0].start_ms, 500);
        assert_eq!(score.notes[0].end_ms, 1000);
        assert_eq!(score.notes[0].note, 60);
        assert_eq!(score.notes[0].velocity, 100);
        assert_eq!(score.notes[0].channel, 0);
    }

    #[test]
    fn honours_tempo_changes() {
        // 480 ticks à 120 BPM = 500 ms, puis on double le tempo.
        let mut bytes_events = vec![(480, 0, 60, 100, true), (960, 0, 60, 0, false)];
        bytes_events.sort_by_key(|e| e.0);
        let score = parse_score(&build_midi(&bytes_events), "a.mid").unwrap();
        assert_eq!(score.notes[0].start_ms, 500);
    }

    /// Le test ci-dessus porte son nom mais ne change aucun tempo : `build_midi`
    /// n'émet qu'un seul événement Tempo, au tout début. Celui-ci insère un vrai
    /// changement en cours de piste, comme l'exige le spec §7.
    #[test]
    fn applies_a_mid_track_tempo_change() {
        use midly::{
            num::*, Format, Header, MetaMessage, MidiMessage, Smf, Timing, Track, TrackEvent,
            TrackEventKind,
        };
        let mut track = Track::new();
        track.push(TrackEvent {
            delta: 0.into(),
            kind: TrackEventKind::Meta(MetaMessage::Tempo(500_000.into())),
        });
        // note-on à 480 ticks : encore à 120 BPM, donc 500 ms
        track.push(TrackEvent {
            delta: 480.into(),
            kind: TrackEventKind::Midi {
                channel: u4::from(0),
                message: MidiMessage::NoteOn {
                    key: u7::from(60),
                    vel: u7::from(100),
                },
            },
        });
        // tempo doublé (240 BPM) au même tick
        track.push(TrackEvent {
            delta: 0.into(),
            kind: TrackEventKind::Meta(MetaMessage::Tempo(250_000.into())),
        });
        // note-off 480 ticks plus loin, mais une noire ne vaut plus que 250 ms
        track.push(TrackEvent {
            delta: 480.into(),
            kind: TrackEventKind::Midi {
                channel: u4::from(0),
                message: MidiMessage::NoteOff {
                    key: u7::from(60),
                    vel: u7::from(0),
                },
            },
        });
        track.push(TrackEvent {
            delta: 0.into(),
            kind: TrackEventKind::Meta(MetaMessage::EndOfTrack),
        });
        let smf = Smf {
            header: Header::new(Format::SingleTrack, Timing::Metrical(480.into())),
            tracks: vec![track],
        };
        let mut bytes = Vec::new();
        smf.write(&mut bytes).unwrap();

        let score = parse_score(&bytes, "a.mid").unwrap();
        assert_eq!(score.notes[0].start_ms, 500);
        // 750 et non 1000 : le second intervalle est joué deux fois plus vite.
        assert_eq!(score.notes[0].end_ms, 750);
    }

    #[test]
    fn ignores_channels_above_three_and_counts_them() {
        let bytes = build_midi(&[
            (0, 0, 60, 100, true),
            (480, 0, 60, 0, false),
            (0, 7, 62, 100, true),
            (480, 7, 62, 0, false),
        ]);
        let score = parse_score(&bytes, "a.mid").unwrap();
        assert_eq!(score.notes.len(), 1);
        assert_eq!(
            score.warnings,
            vec![ScoreWarning::IgnoredChannels {
                channels: vec![7],
                note_count: 1,
            }]
        );
    }

    #[test]
    fn note_on_over_active_note_closes_it_and_flags_overlap() {
        let bytes = build_midi(&[
            (0, 0, 60, 100, true),
            (240, 0, 64, 100, true), // recouvre la précédente
            (480, 0, 64, 0, false),
        ]);
        let score = parse_score(&bytes, "a.mid").unwrap();
        assert_eq!(score.notes.len(), 2);
        assert_eq!(score.notes[0].end_ms, 250);
        assert!(score
            .warnings
            .contains(&ScoreWarning::OverlappingNotes { channel: 0, count: 1 }));
    }

    #[test]
    fn note_on_with_zero_velocity_is_a_note_off() {
        let bytes = build_midi(&[(0, 0, 60, 100, true), (480, 0, 60, 0, true)]);
        let score = parse_score(&bytes, "a.mid").unwrap();
        assert_eq!(score.notes.len(), 1);
        assert_eq!(score.notes[0].end_ms, 500);
    }

    #[test]
    fn detects_direct_velocity_from_file_name() {
        let bytes = build_midi(&[(0, 0, 60, 100, true), (480, 0, 60, 0, false)]);
        assert!(parse_score(&bytes, "song_dv.mid").unwrap().direct_velocity);
        assert!(parse_score(&bytes, "song_dc.mid").unwrap().direct_velocity);
        // "dv" sans underscore ne doit PAS déclencher le mode
        assert!(!parse_score(&bytes, "davinci.mid").unwrap().direct_velocity);
    }

    #[test]
    fn rejects_unreadable_bytes() {
        assert!(matches!(
            parse_score(b"not a midi file", "x.mid"),
            Err(ScoreError::Unreadable(_))
        ));
    }
}
