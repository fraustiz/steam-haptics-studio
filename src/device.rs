//! Port du chemin « Triton » (Steam Controller 2026) de SteamHapticsSinger.
//!
//! Les tables, le mapping canal→actionneur et l'arithmétique proviennent de
//! SteamHapticsSinger (BSD-3-Clause, CrazyCritic89, d'après SteamControllerSinger
//! de Pila). Voir LICENSE-UPSTREAM.
//!
//! Les renvois `reference/main.cpp:NNN` de ce fichier désignent le source amont,
//! qui n'est pas redistribué ici. Il se récupère ainsi :
//!
//! ```text
//! curl -O https://raw.githubusercontent.com/CrazyCritic89/SteamHapticsSinger/master/main.cpp
//! ```
//!
//! Les numéros de ligne correspondent à la version dont ce port a été tiré ; sur
//! une révision plus récente de l'amont, chercher les symboles (`midiFrequencyTr`,
//! `ControllerType::Triton`) plutôt que de se fier aux lignes.

/// reference/main.cpp:37 — actionneurs trackpad (haptic <= 2)
const MIDI_FREQUENCY_TR: [u16; 128] = [
    0, 9, 9, 10, 10, 11, 12, 12, 13, 14, 15, 15, 16, 17, 18, 19,
    21, 22, 23, 24, 26, 28, 29, 31, 33, 35, 37, 39, 41, 44, 46, 49,
    52, 55, 58, 62, 65, 69, 73, 78, 82, 87, 92, 98, 104, 110, 117, 123,
    131, 139, 147, 156, 165, 175, 185, 196, 208, 220, 233, 247, 261, 276, 293, 310,
    328, 349, 369, 391, 414, 439, 466, 493, 522, 552, 584, 621, 658, 696, 738, 781,
    828, 877, 929, 985, 1043, 1105, 1171, 1240, 1314, 1392, 1475, 1562, 1655, 1754, 1858, 1969,
    2085, 2209, 2340, 2480, 2627, 2784, 2949, 3124, 3311, 3507, 3716, 3938, 4173, 4422, 4686, 4965,
    5261, 5575, 5907, 6259, 6632, 7027, 7446, 7889, 8359, 8857, 9384, 9943, 10535, 11162, 11827, 12531,
];

/// reference/main.cpp:36 — actionneurs rumble (haptic > 2)
const MIDI_FREQUENCY_RB: [u16; 128] = [
    0, 10, 10, 11, 11, 12, 13, 13, 14, 15, 16, 16, 17, 18, 19, 20,
    22, 23, 24, 25, 27, 29, 30, 32, 34, 36, 38, 40, 42, 45, 47, 50,
    53, 56, 59, 63, 66, 70, 75, 80, 84, 89, 94, 100, 107, 113, 120, 126,
    134, 142, 151, 160, 169, 179, 189, 200, 213, 226, 239, 253, 267, 283, 300, 318,
    336, 357, 377, 399, 423, 449, 477, 505, 535, 566, 598, 636, 674, 713, 756, 800,
    848, 898, 951, 1008, 1068, 1131, 1199, 1270, 1345, 1425, 1510, 1600, 1693, 1792, 1897, 2008,
    2125, 2249, 2381, 2521, 2669, 2826, 2992, 3168, 3354, 3552, 3761, 3983, 4218, 4467, 4731, 5010,
    5306, 5620, 5952, 6304, 6677, 7072, 7491, 7934, 8404, 8902, 9429, 9988, 10580, 11207, 11872, 12576,
];

const _: () = assert!(MIDI_FREQUENCY_TR.len() == 128);
const _: () = assert!(MIDI_FREQUENCY_RB.len() == 128);

// Il n'y a *pas* de table de gain à transcrire : dans l'amont, `gainCurveTr` et
// `gainCurveRb` valent `{DEFAULT_GAIN}` avec DEFAULT_GAIN à 0 (main.cpp:24, 41-42),
// ce qui en C met les 128 entrées à zéro. Le gain se réduit au gainModifier.

pub const REPORT_LEN: usize = 64;

#[derive(Debug, Clone, Copy, serde::Deserialize, serde::Serialize)]
pub struct DeviceOpts {
    pub swap: bool,
    pub limit_two: bool,
    pub direct_velocity: bool,
    pub gain_modifier: [i8; 5],
}

impl Default for DeviceOpts {
    fn default() -> Self {
        Self {
            swap: false,
            limit_two: false,
            direct_velocity: false,
            gain_modifier: [0; 5],
        }
    }
}

/// reference/main.cpp:245-250
pub fn channel_to_haptic(channel: u8, swap: bool) -> u8 {
    let mut haptic = channel ^ 1;
    if !swap {
        haptic ^= 2;
    }
    haptic + (haptic >> 1)
}

/// reference/main.cpp:251-255
pub fn build_note_off(haptic: u8) -> [u8; REPORT_LEN] {
    let mut b = [0u8; REPORT_LEN];
    b[0] = 0x83;
    b[1] = haptic;
    b[2] = 0x80;
    b[6] = 0x80;
    b
}

/// reference/main.cpp:256-267
pub fn build_note_on(haptic: u8, note: u8, velocity: u8, opts: &DeviceOpts) -> [u8; REPORT_LEN] {
    let idx = note as usize;
    let freq = if haptic > 2 {
        MIDI_FREQUENCY_RB[idx]
    } else {
        MIDI_FREQUENCY_TR[idx]
    };
    let gain: i16 = if opts.direct_velocity {
        (velocity as i16 * 255) / 127 - 128
    } else {
        0 // les courbes de gain de l'amont sont plates
    };

    let mut b = [0u8; REPORT_LEN];
    b[0] = 0x83;
    b[1] = haptic;
    b[2] = (gain + opts.gain_modifier[haptic as usize] as i16) as u8;
    b[3] = (freq % 0xFF) as u8; // arithmétique de l'amont, ne pas "corriger"
    b[4] = (freq / 0xFF) as u8;
    b[5] = 0xFF;
    b[6] = 0x7F;
    b
}

#[derive(Debug, Clone, serde::Serialize)]
pub enum DeviceError {
    NotFound,
    WriteFailed(String),
}

pub trait HapticSink: Send {
    fn write(&mut self, report: &[u8; REPORT_LEN]) -> Result<(), DeviceError>;
}

pub struct HidSink {
    handle: hidapi::HidDevice,
}

impl HapticSink for HidSink {
    fn write(&mut self, report: &[u8; REPORT_LEN]) -> Result<(), DeviceError> {
        self.handle
            .write(report)
            .map(|_| ())
            .map_err(|e| DeviceError::WriteFailed(e.to_string()))
    }
}

const VALVE_VID: u16 = 0x28DE;
const STEAM_CONTROLLER_2026: u16 = 0x1302;
const STEAM_PUCK: u16 = 0x1304;

/// Trace de diagnostic demandée par la Task 10 : liste tout ce que hidapi voit
/// chez Valve, avec les critères que `open_device` applique.
///
/// `probe_open` tente en plus une ouverture complète. À laisser à `false` quand
/// la lecture est en cours : le thread du player détient déjà le périphérique.
pub fn describe_devices(probe_open: bool) -> String {
    let mut out = String::new();
    let api = match hidapi::HidApi::new() {
        Ok(a) => a,
        Err(e) => return format!("hidapi indisponible : {e}\n"),
    };

    out.push_str("VID    PID    usage_page  iface  openable  emits  product\n");
    out.push_str("--------------------------------------------------------------\n");
    let mut seen = 0;
    for info in api.device_list() {
        if info.vendor_id() != VALVE_VID {
            continue;
        }
        seen += 1;
        let (openable, streaming) = match info.open_device(&api) {
            Ok(h) => {
                let mut buf = [0u8; REPORT_LEN];
                let n = h.read_timeout(&mut buf, 100).unwrap_or(0);
                ("yes", if n > 0 { "yes" } else { "no" })
            }
            Err(_) => ("no", "-"),
        };
        out.push_str(&format!(
            "{:#06X} {:#06X} {:#08X}    {:>5}  {:>8}  {:>4}  {}\n",
            info.vendor_id(),
            info.product_id(),
            info.usage_page(),
            info.interface_number(),
            openable,
            streaming,
            info.product_string().unwrap_or("?"),
        ));
    }
    if seen == 0 {
        out.push_str("(no Valve device)\n");
    }
    out.push_str(&format!(
        "\n`open_device` keeps PID {STEAM_CONTROLLER_2026:#06X} then {STEAM_PUCK:#06X}, \
         usage_page 0xFF00, and requires a non-empty read.\n"
    ));
    if probe_open {
        match open_device() {
            Ok(_) => out.push_str("result: controller opened\n"),
            Err(e) => out.push_str(&format!("result: {e:?}\n")),
        }
    }
    out
}

/// reference/main.cpp:78-101 — on ne garde que les interfaces en usage page 0xFF00,
/// et on valide chaque candidate par une lecture : un vrai contrôleur émet en continu.
pub fn open_device() -> Result<HidSink, DeviceError> {
    let api = hidapi::HidApi::new().map_err(|e| DeviceError::WriteFailed(e.to_string()))?;
    for pid in [STEAM_CONTROLLER_2026, STEAM_PUCK] {
        for info in api.device_list() {
            if info.vendor_id() != VALVE_VID || info.product_id() != pid {
                continue;
            }
            if info.usage_page() != 0xFF00 {
                continue;
            }
            let Ok(handle) = info.open_device(&api) else {
                continue;
            };
            let mut buf = [0u8; REPORT_LEN];
            if matches!(handle.read_timeout(&mut buf, 100), Ok(n) if n > 0) {
                return Ok(HidSink { handle });
            }
        }
    }
    Err(DeviceError::NotFound)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opts() -> DeviceOpts {
        DeviceOpts {
            swap: false,
            limit_two: false,
            direct_velocity: false,
            gain_modifier: [0; 5],
        }
    }

    #[test]
    fn maps_channels_to_haptics() {
        // haptic = channel ^ 1 ; si !swap alors ^= 2 ; puis + (haptic >> 1)
        // swap=false : 0->3, 1->0, 2->0... on déroule le calcul complet.
        // canal 0 : 0^1=1, 1^2=3, 3+(3>>1)=3+1=4
        assert_eq!(channel_to_haptic(0, false), 4);
        // canal 1 : 1^1=0, 0^2=2, 2+(2>>1)=2+1=3
        assert_eq!(channel_to_haptic(1, false), 3);
        // canal 2 : 2^1=3, 3^2=1, 1+(1>>1)=1+0=1
        assert_eq!(channel_to_haptic(2, false), 1);
        // canal 3 : 3^1=2, 2^2=0, 0+0=0
        assert_eq!(channel_to_haptic(3, false), 0);

        // swap=true : pas de ^2
        // canal 0 : 0^1=1, 1+(1>>1)=1
        assert_eq!(channel_to_haptic(0, true), 1);
        // canal 1 : 1^1=0, 0
        assert_eq!(channel_to_haptic(1, true), 0);
        // canal 2 : 2^1=3, 3+1=4
        assert_eq!(channel_to_haptic(2, true), 4);
        // canal 3 : 3^1=2, 2+1=3
        assert_eq!(channel_to_haptic(3, true), 3);
    }

    #[test]
    fn note_off_report_matches_upstream() {
        let r = build_note_off(3);
        assert_eq!(r[0], 0x83);
        assert_eq!(r[1], 3);
        assert_eq!(r[2], 0x80);
        assert_eq!(r[6], 0x80);
        assert_eq!(r[3], 0);
        assert_eq!(r[4], 0);
        assert_eq!(r[5], 0);
        assert_eq!(r.len(), 64);
        assert!(r[7..].iter().all(|&b| b == 0));
    }

    #[test]
    fn note_on_uses_trackpad_table_for_low_haptics() {
        // haptic <= 2 -> midiFrequencyTr. Note 69 (A4) -> 439 dans la table.
        let r = build_note_on(1, 69, 100, &opts());
        assert_eq!(r[0], 0x83);
        assert_eq!(r[1], 1);
        assert_eq!(r[2], 0); // gain plat + modifier nul
        assert_eq!(r[3], (439 % 0xFF) as u8); // 439 % 255 = 184
        assert_eq!(r[4], (439 / 0xFF) as u8); // 439 / 255 = 1
        assert_eq!(r[5], 0xFF);
        assert_eq!(r[6], 0x7F);
    }

    #[test]
    fn note_on_uses_rumble_table_for_high_haptics() {
        // haptic > 2 -> midiFrequencyRb. Note 69 -> 449.
        let r = build_note_on(3, 69, 100, &opts());
        assert_eq!(r[3], (449 % 0xFF) as u8);
        assert_eq!(r[4], (449 / 0xFF) as u8);
    }

    #[test]
    fn frequency_split_reproduces_upstream_modulo() {
        // Le point délicat : % 0xFF et / 0xFF, pas & 0xFF et >> 8.
        // Note 127 sur trackpad -> 12531. 12531 % 255 = 36, 12531 / 255 = 49.
        let r = build_note_on(0, 127, 100, &opts());
        assert_eq!(r[3], 36);
        assert_eq!(r[4], 49);
        // Un découpage en octets aurait donné 12531 & 0xFF = 243 et >> 8 = 48.
        assert_ne!(r[3], 243);
    }

    #[test]
    fn direct_velocity_overrides_gain_byte() {
        let o = DeviceOpts {
            direct_velocity: true,
            ..opts()
        };
        // (100 * 255) / 127 - 128 = 200 - 128 = 72
        assert_eq!(build_note_on(1, 69, 100, &o)[2], 72);
    }

    #[test]
    fn gain_modifier_applies_per_haptic() {
        let mut o = opts();
        o.gain_modifier[1] = 10;
        assert_eq!(build_note_on(1, 69, 100, &o)[2], 10);
        assert_eq!(build_note_on(0, 69, 100, &o)[2], 0);
    }
}
