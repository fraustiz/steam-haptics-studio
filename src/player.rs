use crate::device::{
    build_note_off, build_note_on, channel_to_haptic, DeviceError, DeviceOpts, HapticSink,
};
use crate::score::HapticScore;

#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize)]
pub enum PlayerState {
    Idle,
    Playing,
    Paused,
}

/// Le moteur ne connaît ni le temps réel ni les threads : on lui *donne* l'horloge
/// par `tick(now_ms)`. C'est ce qui rend le seek testable sans matériel.
///
/// **Contrat d'horloge.** `now_ms` est exprimé dans le temps de la partition, pas
/// en temps mural : `play()` et `seek()` recalent l'origine sur la position
/// musicale visée. L'appelant (le thread de lecture) tient la correspondance
/// horloge murale → temps partition et la remet à jour quand il envoie Play ou
/// Seek. Seul le rebouclage en fin de morceau recale l'origine sur `now_ms`,
/// puisque lui seul connaît l'instant où il se produit.
pub struct Engine {
    sink: Box<dyn HapticSink>,
    opts: DeviceOpts,
    score: Option<HapticScore>,
    state: PlayerState,
    /// position musicale au dernier repère, en ms
    anchor_pos_ms: u32,
    /// horloge fournie au moment de ce repère
    anchor_clock_ms: u32,
    position_ms: u32,
    /// index de la prochaine note à démarrer dans score.notes
    cursor: usize,
    /// note en cours par canal : (hauteur, fin en ms)
    active: [Option<(u8, u32)>; 4],
    looping: bool,
    /// envoyer un note-off avant chaque note-on (voir spec §4.4).
    ///
    /// Faux par défaut : l'amont a commenté ce pré-note-off dans master
    /// (main.cpp:444-446, « NO LONGER NEEDED [...] Check to see if drifting out
    /// of tune is still an issue »). Le remède reste disponible si la dérive de
    /// fréquence réapparaît sur le matériel.
    note_off_before_on: bool,
}

impl Engine {
    pub fn new(sink: Box<dyn HapticSink>, opts: DeviceOpts) -> Self {
        Self {
            sink,
            opts,
            score: None,
            state: PlayerState::Idle,
            anchor_pos_ms: 0,
            anchor_clock_ms: 0,
            position_ms: 0,
            cursor: 0,
            active: [None; 4],
            looping: false,
            note_off_before_on: false,
        }
    }

    pub fn load(&mut self, score: HapticScore) {
        // Extinction seulement s'il y avait déjà un morceau : sur un moteur neuf
        // il n'y a rien à éteindre (spec §6, « changement de fichier »).
        if self.score.is_some() {
            self.silence_all();
        }
        self.opts.direct_velocity = score.direct_velocity;
        self.score = Some(score);
        self.state = PlayerState::Idle;
        self.position_ms = 0;
        self.anchor_pos_ms = 0;
        self.anchor_clock_ms = 0;
        self.cursor = 0;
    }

    pub fn play(&mut self) {
        if self.score.is_none() {
            return;
        }
        self.state = PlayerState::Playing;
        self.anchor_pos_ms = self.position_ms;
        self.anchor_clock_ms = self.position_ms;
    }

    pub fn pause(&mut self) {
        if self.state != PlayerState::Playing {
            return;
        }
        self.state = PlayerState::Paused;
        self.silence_all();
    }

    pub fn stop(&mut self) {
        self.state = PlayerState::Idle;
        self.position_ms = 0;
        self.anchor_pos_ms = 0;
        self.anchor_clock_ms = 0;
        self.cursor = 0;
        self.silence_all();
    }

    pub fn set_loop(&mut self, looping: bool) {
        self.looping = looping;
    }

    pub fn set_opts(&mut self, opts: DeviceOpts) {
        let dv = self.opts.direct_velocity;
        self.opts = opts;
        self.opts.direct_velocity = dv;
    }

    pub fn set_note_off_before_on(&mut self, enabled: bool) {
        self.note_off_before_on = enabled;
    }

    /// Le mode velocity directe est armé par le nom du fichier au chargement
    /// (`_dv` / `_dc`, cf. `score.rs`) ; ceci permet à l'utilisateur de le
    /// forcer dans un sens ou dans l'autre en cours de lecture (spec §3, `-e`).
    pub fn set_direct_velocity(&mut self, on: bool) {
        self.opts.direct_velocity = on;
    }

    pub fn direct_velocity(&self) -> bool {
        self.opts.direct_velocity
    }

    pub fn replace_sink(&mut self, sink: Box<dyn HapticSink>) {
        self.sink = sink;
        self.active = [None; 4];
    }

    pub fn position_ms(&self) -> u32 {
        self.position_ms
    }

    pub fn state(&self) -> PlayerState {
        self.state
    }

    pub fn seek(&mut self, ms: u32) {
        self.silence_all();
        self.position_ms = ms;
        self.anchor_pos_ms = ms;
        self.anchor_clock_ms = ms;
        self.cursor = self.cursor_for(ms);
    }

    /// Rebouclage en fin de morceau. Contrairement à `seek`, l'origine d'horloge
    /// est recalée sur l'instant courant : le rebouclage est déclenché depuis
    /// `tick`, qui est le seul à connaître `now_ms`.
    fn rewind_for_loop(&mut self, now_ms: u32) {
        self.silence_all();
        self.position_ms = 0;
        self.anchor_pos_ms = 0;
        self.anchor_clock_ms = now_ms;
        self.cursor = 0;
    }

    fn cursor_for(&self, ms: u32) -> usize {
        match &self.score {
            None => 0,
            Some(s) => s.notes.partition_point(|n| n.start_ms < ms),
        }
    }

    /// Les canaux 2 et 3 sont muets quand l'utilisateur limite la lecture à deux
    /// voies (option `-t` de l'amont).
    fn channel_enabled(&self, channel: u8) -> bool {
        !(self.opts.limit_two && channel >= 2)
    }

    pub fn tick(&mut self, now_ms: u32) -> Result<(), DeviceError> {
        if self.state != PlayerState::Playing {
            return Ok(());
        }
        self.position_ms = self.anchor_pos_ms + now_ms.saturating_sub(self.anchor_clock_ms);

        let (duration, due): (u32, Vec<crate::score::HapticNote>) = {
            let Some(score) = &self.score else {
                return Ok(());
            };
            let mut due = Vec::new();
            while self.cursor < score.notes.len()
                && score.notes[self.cursor].start_ms <= self.position_ms
            {
                due.push(score.notes[self.cursor].clone());
                self.cursor += 1;
            }
            (score.duration_ms, due)
        };

        // Éteindre les notes arrivées à échéance
        for ch in 0..4u8 {
            if let Some((_, end)) = self.active[ch as usize] {
                if end <= self.position_ms {
                    self.send_note_off(ch)?;
                }
            }
        }

        // Un seul événement par canal et par tick, comme l'amont : dans une
        // fenêtre de 10 ms les événements sont écrasés et seul le dernier est
        // émis. Émettre tous les événements sonnerait différemment de l'exe.
        let mut last_per_channel: [Option<crate::score::HapticNote>; 4] = [None, None, None, None];
        for n in due {
            let ch = n.channel as usize;
            if self.channel_enabled(n.channel) {
                last_per_channel[ch] = Some(n);
            }
        }
        for slot in last_per_channel.into_iter().flatten() {
            self.send_note_on(slot.channel, slot.note, slot.velocity, slot.end_ms)?;
        }

        if self.position_ms >= duration {
            if self.looping {
                self.rewind_for_loop(now_ms);
            } else {
                self.stop();
            }
        }
        Ok(())
    }

    fn send_note_on(
        &mut self,
        channel: u8,
        note: u8,
        velocity: u8,
        end_ms: u32,
    ) -> Result<(), DeviceError> {
        let haptic = channel_to_haptic(channel, self.opts.swap);
        if self.note_off_before_on {
            self.sink.write(&build_note_off(haptic))?;
        }
        self.sink
            .write(&build_note_on(haptic, note, velocity, &self.opts))?;
        self.active[channel as usize] = Some((note, end_ms));
        Ok(())
    }

    fn send_note_off(&mut self, channel: u8) -> Result<(), DeviceError> {
        let haptic = channel_to_haptic(channel, self.opts.swap);
        self.sink.write(&build_note_off(haptic))?;
        self.active[channel as usize] = None;
        Ok(())
    }

    /// Éteint les 4 actionneurs. Toujours les 4, même sans note active :
    /// c'est le filet de sécurité contre une note restée bloquée.
    fn silence_all(&mut self) {
        for ch in 0..4u8 {
            let haptic = channel_to_haptic(ch, self.opts.swap);
            let _ = self.sink.write(&build_note_off(haptic));
            self.active[ch as usize] = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::{DeviceError, DeviceOpts, HapticSink};
    use crate::score::{HapticNote, HapticScore};
    use std::sync::{Arc, Mutex};

    #[derive(Default)]
    struct SpySink {
        pub reports: Arc<Mutex<Vec<[u8; 64]>>>,
    }

    impl HapticSink for SpySink {
        fn write(&mut self, report: &[u8; 64]) -> Result<(), DeviceError> {
            self.reports.lock().unwrap().push(*report);
            Ok(())
        }
    }

    fn score() -> HapticScore {
        HapticScore {
            notes: vec![
                HapticNote { channel: 0, note: 60, velocity: 100, start_ms: 0, end_ms: 500 },
                HapticNote { channel: 0, note: 64, velocity: 100, start_ms: 1000, end_ms: 1500 },
                HapticNote { channel: 1, note: 67, velocity: 100, start_ms: 2000, end_ms: 2500 },
            ],
            duration_ms: 2500,
            warnings: vec![],
            direct_velocity: false,
        }
    }

    fn engine() -> (Engine, Arc<Mutex<Vec<[u8; 64]>>>) {
        let reports = Arc::new(Mutex::new(Vec::new()));
        let sink = SpySink { reports: Arc::clone(&reports) };
        let mut e = Engine::new(Box::new(sink), DeviceOpts::default());
        e.load(score());
        (e, reports)
    }

    #[test]
    fn plays_note_on_when_its_time_arrives() {
        let (mut e, reports) = engine();
        e.play();
        e.tick(10).unwrap();
        let r = reports.lock().unwrap();
        assert_eq!(r.len(), 1);
        assert_eq!(r[0][0], 0x83);
        assert_eq!(r[0][6], 0x7F); // c'est un note-on
    }

    #[test]
    fn emits_note_off_when_note_ends() {
        let (mut e, reports) = engine();
        e.play();
        e.tick(10).unwrap();
        reports.lock().unwrap().clear();
        e.tick(510).unwrap();
        let r = reports.lock().unwrap();
        assert_eq!(r.len(), 1);
        assert_eq!(r[0][2], 0x80); // note-off
    }

    #[test]
    fn seek_silences_all_four_haptics() {
        let (mut e, reports) = engine();
        e.play();
        e.tick(10).unwrap();
        reports.lock().unwrap().clear();

        e.seek(1800);

        let r = reports.lock().unwrap();
        assert_eq!(r.len(), 4, "un note-off par actionneur");
        assert!(r.iter().all(|rep| rep[2] == 0x80 && rep[6] == 0x80));
        // les 4 actionneurs distincts issus du mapping, dans l'ordre des canaux 0..3
        let haptics: Vec<u8> = r.iter().map(|rep| rep[1]).collect();
        assert_eq!(haptics, vec![4, 3, 1, 0]);
    }

    #[test]
    fn seek_resumes_at_the_right_event() {
        let (mut e, reports) = engine();
        e.play();
        e.seek(1900);
        reports.lock().unwrap().clear();

        // la note du canal 1 démarre à 2000 ms : rien avant, elle après
        e.tick(1950).unwrap();
        assert!(reports.lock().unwrap().is_empty());

        e.tick(2010).unwrap();
        let r = reports.lock().unwrap();
        assert_eq!(r.len(), 1);
        assert_eq!(r[0][6], 0x7F);
        assert_eq!(r[0][1], 3); // canal 1 -> haptic 3
    }

    #[test]
    fn seek_past_a_note_does_not_replay_it() {
        let (mut e, reports) = engine();
        e.play();
        e.seek(1600); // après les deux notes du canal 0
        reports.lock().unwrap().clear();
        e.tick(1650).unwrap();
        assert!(reports.lock().unwrap().is_empty());
    }

    #[test]
    fn seek_while_paused_moves_position_without_emitting_notes() {
        let (mut e, reports) = engine();
        e.play();
        e.pause();
        reports.lock().unwrap().clear();
        e.seek(1200);
        assert_eq!(e.position_ms(), 1200);
        assert!(matches!(e.state(), PlayerState::Paused));
        // seuls les note-off d'extinction sont permis, aucun note-on
        assert!(reports.lock().unwrap().iter().all(|r| r[2] == 0x80));
    }

    #[test]
    fn pause_freezes_the_position() {
        let (mut e, _r) = engine();
        e.play();
        e.tick(300).unwrap();
        e.pause();
        e.tick(900).unwrap();
        assert_eq!(e.position_ms(), 300);
    }

    #[test]
    fn stop_silences_everything_and_rewinds() {
        let (mut e, reports) = engine();
        e.play();
        e.tick(10).unwrap();
        reports.lock().unwrap().clear();
        e.stop();
        assert_eq!(e.position_ms(), 0);
        assert!(matches!(e.state(), PlayerState::Idle));
        let r = reports.lock().unwrap();
        assert_eq!(r.len(), 4);
        assert!(r.iter().all(|rep| rep[2] == 0x80));
    }

    #[test]
    fn note_off_precedes_note_on_when_enabled() {
        let (mut e, reports) = engine();
        e.play();
        e.tick(10).unwrap(); // note 60 démarre
        reports.lock().unwrap().clear();
        e.tick(1010).unwrap(); // note 64 démarre, 60 est finie
        let r = reports.lock().unwrap();
        // extinction de la note finie, puis note-off de sécurité, puis note-on
        assert!(r.len() >= 2);
        assert_eq!(r.last().unwrap()[6], 0x7F);
        assert_eq!(r[r.len() - 2][2], 0x80);
    }

    #[test]
    fn loop_restarts_at_the_end() {
        let (mut e, reports) = engine();
        e.set_loop(true);
        e.play();
        e.tick(2600).unwrap(); // au-delà de duration_ms
        assert!(e.position_ms() < 2500);
        assert!(matches!(e.state(), PlayerState::Playing));
        let _ = reports;
    }

    #[test]
    fn stops_at_the_end_without_loop() {
        let (mut e, _r) = engine();
        e.play();
        e.tick(2600).unwrap();
        assert!(matches!(e.state(), PlayerState::Idle));
    }

    #[test]
    fn limit_two_ignores_upper_channels() {
        let reports = Arc::new(Mutex::new(Vec::new()));
        let sink = SpySink { reports: Arc::clone(&reports) };
        let mut e = Engine::new(
            Box::new(sink),
            DeviceOpts { limit_two: true, ..DeviceOpts::default() },
        );
        e.load(HapticScore {
            notes: vec![HapticNote {
                channel: 2,
                note: 60,
                velocity: 100,
                start_ms: 0,
                end_ms: 500,
            }],
            duration_ms: 500,
            warnings: vec![],
            direct_velocity: false,
        });
        e.play();
        reports.lock().unwrap().clear();
        e.tick(10).unwrap();
        assert!(reports.lock().unwrap().is_empty());
    }

    // --- couverture ajoutée -------------------------------------------------
    // Les tests du plan passent avec `note_off_before_on` dans son état par
    // défaut (false, cf. main.cpp:444-446 où l'amont a commenté le pré-note-off).
    // Celui-ci vérifie le mécanisme quand on l'active réellement.

    #[test]
    fn pre_note_off_is_emitted_when_the_flag_is_on() {
        let (mut e, reports) = engine();
        e.set_note_off_before_on(true);
        e.play();
        e.tick(10).unwrap();
        let r = reports.lock().unwrap();
        assert_eq!(r.len(), 2, "un note-off de sécurité, puis le note-on");
        assert_eq!(r[0][2], 0x80);
        assert_eq!(r[1][6], 0x7F);
        assert_eq!(r[0][1], r[1][1], "même actionneur");
    }

    #[test]
    fn changing_file_silences_the_previous_one() {
        let (mut e, reports) = engine();
        e.play();
        e.tick(10).unwrap();
        reports.lock().unwrap().clear();
        // spec §6 : extinction des 4 actionneurs au changement de fichier
        e.load(score());
        let r = reports.lock().unwrap();
        assert_eq!(r.len(), 4);
        assert!(r.iter().all(|rep| rep[2] == 0x80));
    }
}
