//! Thread de lecture et état partagé avec l'interface.
//!
//! Le moteur (`player::Engine`) raisonne en temps de partition ; ce thread tient
//! la correspondance horloge murale → temps de partition et la recale quand il
//! reçoit `Play`, `Seek` ou `Load`.

use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::device::{open_device, DeviceOpts, DeviceError, HapticSink, REPORT_LEN};
use crate::player::{Engine, PlayerState};
use crate::score::{HapticNote, HapticScore};

pub enum Cmd {
    Load(HapticScore),
    Play,
    Pause,
    Stop,
    Seek(u32),
    SetLoop(bool),
    SetOpts(DeviceOpts),
    SetNoteOffBeforeOn(bool),
    SetDirectVelocity(bool),
    SetInterval(u32),
    TestScale,
    Reopen,
}

#[derive(Debug, Clone, Copy)]
pub struct Status {
    pub position_ms: u32,
    pub state: PlayerState,
    pub connected: bool,
    /// état réel dans le moteur : armé par le nom du fichier, puis modifiable
    pub direct_velocity: bool,
}

impl Default for Status {
    fn default() -> Self {
        Self {
            position_ms: 0,
            state: PlayerState::Idle,
            connected: false,
            direct_velocity: false,
        }
    }
}

/// Correspondance horloge murale → temps de partition.
///
/// `Engine::tick` attend une horloge exprimée dans le temps du morceau, alors
/// que le thread dispose d'un chronomètre monotone qui court depuis son
/// démarrage. `rebase` recale l'origine : après un `rebase(wall, ms)`,
/// `score_now(wall)` vaut `ms`, et la lecture repart de là.
#[derive(Debug, Default, Clone, Copy)]
pub struct ClockMap {
    offset_ms: u32,
}

impl ClockMap {
    pub fn score_now(&self, wall_ms: u32) -> u32 {
        wall_ms.saturating_sub(self.offset_ms)
    }

    pub fn rebase(&mut self, wall_ms: u32, score_ms: u32) {
        self.offset_ms = wall_ms.saturating_sub(score_ms);
    }
}

/// Sink de repli quand aucun contrôleur n'est branché : l'app reste
/// entièrement utilisable, seul le retour haptique manque (spec §6).
struct NullSink;
impl HapticSink for NullSink {
    fn write(&mut self, _r: &[u8; REPORT_LEN]) -> Result<(), DeviceError> {
        Ok(())
    }
}

pub struct PlayerHandle {
    tx: Sender<Cmd>,
    status: Arc<Mutex<Status>>,
}

impl PlayerHandle {
    pub fn send(&self, cmd: Cmd) {
        let _ = self.tx.send(cmd);
    }

    pub fn status(&self) -> Status {
        *self.status.lock().unwrap()
    }

    pub fn spawn() -> Self {
        let (tx, rx) = channel::<Cmd>();
        let status = Arc::new(Mutex::new(Status::default()));
        let thread_status = Arc::clone(&status);

        std::thread::spawn(move || {
            let mut connected = false;
            let sink: Box<dyn HapticSink> = match open_device() {
                Ok(s) => {
                    connected = true;
                    Box::new(s)
                }
                Err(_) => Box::new(NullSink),
            };

            let mut engine = Engine::new(sink, DeviceOpts::default());
            let start = Instant::now();
            let mut interval = Duration::from_millis(10);
            let mut clock = ClockMap::default();
            let wall = |start: &Instant| start.elapsed().as_millis() as u32;

            loop {
                while let Ok(cmd) = rx.try_recv() {
                    let now = wall(&start);
                    match cmd {
                        Cmd::Load(s) => {
                            engine.load(s);
                            clock.rebase(now, 0);
                        }
                        Cmd::Play => {
                            // recale l'origine pour que le temps de partition
                            // reparte exactement de la position courante
                            clock.rebase(now, engine.position_ms());
                            engine.play();
                        }
                        Cmd::Pause => engine.pause(),
                        Cmd::Stop => engine.stop(),
                        Cmd::Seek(ms) => {
                            clock.rebase(now, ms);
                            engine.seek(ms);
                        }
                        Cmd::SetLoop(l) => engine.set_loop(l),
                        Cmd::SetOpts(o) => engine.set_opts(o),
                        Cmd::SetNoteOffBeforeOn(v) => engine.set_note_off_before_on(v),
                        Cmd::SetDirectVelocity(v) => engine.set_direct_velocity(v),
                        Cmd::SetInterval(ms) => {
                            interval = Duration::from_millis(ms.clamp(1, 1000) as u64);
                        }
                        Cmd::TestScale => {
                            engine.load(test_scale_score());
                            clock.rebase(now, 0);
                            engine.play();
                        }
                        Cmd::Reopen => {
                            if let Ok(s) = open_device() {
                                engine.replace_sink(Box::new(s));
                                connected = true;
                            }
                        }
                    }
                }

                let score_now = clock.score_now(wall(&start));
                if engine.tick(score_now).is_err() {
                    // Contrôleur débranché en lecture : on met en pause et on le
                    // dit. On ne reproduit pas l'insistance de l'amont (spec §6).
                    engine.pause();
                    engine.replace_sink(Box::new(NullSink));
                    connected = false;
                }

                if let Ok(mut s) = thread_status.lock() {
                    s.position_ms = engine.position_ms();
                    s.state = engine.state();
                    s.connected = connected;
                    s.direct_velocity = engine.direct_velocity();
                }

                std::thread::sleep(interval);
            }
        });

        Self { tx, status }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::DeviceError;
    use crate::score::HapticScore;

    struct Silent;
    impl HapticSink for Silent {
        fn write(&mut self, _r: &[u8; REPORT_LEN]) -> Result<(), DeviceError> {
            Ok(())
        }
    }

    fn demo_score() -> HapticScore {
        HapticScore {
            notes: vec![
                HapticNote { channel: 0, note: 60, velocity: 100, start_ms: 0, end_ms: 500 },
                HapticNote { channel: 1, note: 67, velocity: 100, start_ms: 2000, end_ms: 2500 },
            ],
            duration_ms: 2500,
            warnings: vec![],
            direct_velocity: false,
        }
    }

    #[test]
    fn rebase_maps_the_wall_clock_onto_the_score() {
        let mut c = ClockMap::default();
        // à 45 s d'horloge murale, on se place à 1,9 s dans le morceau
        c.rebase(45_000, 1_900);
        assert_eq!(c.score_now(45_000), 1_900);
        // 100 ms d'horloge murale plus tard, 100 ms de morceau en plus
        assert_eq!(c.score_now(45_100), 2_000);
    }

    #[test]
    fn score_time_never_goes_negative() {
        let mut c = ClockMap::default();
        c.rebase(1_000, 0);
        assert_eq!(c.score_now(500), 0);
    }

    /// Le cas qui a motivé la correction du plan : le moteur raisonne en temps
    /// de partition, le thread en temps mural. Un seek au bout de 45 s
    /// d'exécution doit reprendre la lecture au bon événement.
    #[test]
    fn seeking_late_in_wall_time_resumes_at_the_right_event() {
        let mut engine = Engine::new(Box::new(Silent), DeviceOpts::default());
        let mut clock = ClockMap::default();

        engine.load(demo_score());
        clock.rebase(0, 0);
        engine.play();

        // l'app tourne depuis 45 s quand l'utilisateur clique dans le piano roll
        let wall = 45_000;
        clock.rebase(wall, 1_900);
        engine.seek(1_900);

        engine.tick(clock.score_now(wall)).unwrap();
        assert_eq!(engine.position_ms(), 1_900);

        // 50 ms plus tard : toujours avant la note de 2000 ms
        engine.tick(clock.score_now(wall + 50)).unwrap();
        assert_eq!(engine.position_ms(), 1_950);
        assert_eq!(engine.state(), PlayerState::Playing);

        // 110 ms après le seek : la note a démarré, la lecture continue
        engine.tick(clock.score_now(wall + 110)).unwrap();
        assert_eq!(engine.position_ms(), 2_010);
        assert_eq!(engine.state(), PlayerState::Playing);
    }

    #[test]
    fn pausing_then_resuming_continues_where_it_stopped() {
        let mut engine = Engine::new(Box::new(Silent), DeviceOpts::default());
        let mut clock = ClockMap::default();

        engine.load(demo_score());
        clock.rebase(0, 0);
        engine.play();
        engine.tick(clock.score_now(300)).unwrap();
        assert_eq!(engine.position_ms(), 300);

        engine.pause();
        // 20 s d'horloge murale passent pendant la pause
        engine.tick(clock.score_now(20_000)).unwrap();
        assert_eq!(engine.position_ms(), 300, "la pause fige la position");

        // reprise : le thread recale l'origine sur la position courante
        clock.rebase(20_000, engine.position_ms());
        engine.play();
        engine.tick(clock.score_now(20_100)).unwrap();
        assert_eq!(engine.position_ms(), 400);
    }
}

/// Do majeur sur une octave, canal 0 — sert à vérifier à l'oreille
/// que les tables de fréquence ont été transcrites correctement.
fn test_scale_score() -> HapticScore {
    let degrees = [60u8, 62, 64, 65, 67, 69, 71, 72];
    let notes = degrees
        .iter()
        .enumerate()
        .map(|(i, &note)| HapticNote {
            channel: 0,
            note,
            velocity: 100,
            start_ms: i as u32 * 400,
            end_ms: i as u32 * 400 + 350,
        })
        .collect();
    HapticScore {
        notes,
        duration_ms: 8 * 400,
        warnings: vec![],
        direct_velocity: false,
    }
}
