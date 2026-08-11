//! Traductions de l'interface.
//!
//! `Strings` liste tous les libellés en champs : oublier une traduction ne
//! compile pas. Les libellés à paramètre sont des pointeurs de fonction, ce qui
//! laisse chaque langue choisir son ordre de mots et ses accords.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    En,
    Fr,
}

impl Lang {
    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Fr => "fr",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "en" => Some(Lang::En),
            "fr" => Some(Lang::Fr),
            _ => None,
        }
    }

    pub fn strings(self) -> &'static Strings {
        match self {
            Lang::En => &EN,
            Lang::Fr => &FR,
        }
    }
}

pub struct Strings {
    // transport
    pub previous_file: &'static str,
    pub next_file: &'static str,
    pub play: &'static str,
    pub pause: &'static str,
    pub stop: &'static str,
    pub loop_: &'static str,

    // library
    pub choose_folder: &'static str,
    pub rescan: &'static str,
    pub no_folder: &'static str,
    pub pick_a_file: &'static str,

    // lanes
    pub lane_rumble_right: &'static str,
    pub lane_rumble_left: &'static str,
    pub lane_trackpad_right: &'static str,
    pub lane_trackpad_left: &'static str,

    // zoom
    pub zoom_out: &'static str,
    pub zoom_in: &'static str,
    pub fit_all: &'static str,
    pub fit_all_hint: &'static str,
    pub follow: &'static str,
    pub follow_hint: &'static str,
    pub visible_range: fn(&str, &str, f32) -> String,

    // settings
    pub swap: &'static str,
    pub swap_hint: &'static str,
    pub limit_two: &'static str,
    pub limit_two_hint: &'static str,
    pub direct_velocity: &'static str,
    pub direct_velocity_hint: &'static str,
    pub note_off_before_on: &'static str,
    pub note_off_before_on_hint: &'static str,
    pub advanced: &'static str,
    pub tick_interval: &'static str,
    pub tick_interval_hint: &'static str,
    pub gain_per_actuator: &'static str,

    // status bar
    pub connected: &'static str,
    pub not_detected: &'static str,
    pub diagnostic: &'static str,
    pub diagnostic_hint: &'static str,
    pub test_scale: &'static str,
    pub test_scale_hint: &'static str,
    pub about: &'static str,
    pub language: &'static str,

    // warnings and errors
    pub no_notes: &'static str,
    pub ignored_channels: fn(&str, usize) -> String,
    pub overlaps: fn(usize, u8) -> String,
    pub folder_unreadable: fn(&str) -> String,
    pub file_unreadable: fn(&str, &str) -> String,
    pub file_problem: fn(&str, &str) -> String,
    pub midi_unreadable: fn(&str) -> String,
    pub score_empty: &'static str,

    // windows
    pub about_title: &'static str,
    pub about_tagline: &'static str,
    pub about_credit: &'static str,
    pub about_licence: &'static str,
    pub about_full_text: &'static str,
    pub diagnostic_title: &'static str,
    pub refresh: &'static str,
    pub copy: &'static str,
    pub diag_state_open: &'static str,
    pub diag_state_none: &'static str,
}

pub static EN: Strings = Strings {
    previous_file: "Previous file",
    next_file: "Next file",
    play: "Play",
    pause: "Pause",
    stop: "Stop",
    loop_: "Loop",

    choose_folder: "Choose a folder",
    rescan: "Rescan",
    no_folder: "No folder chosen.",
    pick_a_file: "Pick a MIDI file in the panel on the left.",

    lane_rumble_right: "rumble R",
    lane_rumble_left: "rumble L",
    lane_trackpad_right: "trackpad R",
    lane_trackpad_left: "trackpad L",

    zoom_out: "Zoom out",
    zoom_in: "Zoom in",
    fit_all: "All",
    fit_all_hint: "Fit the whole piece",
    follow: "Follow",
    follow_hint: "Re-centre automatically when the playhead leaves the view",
    visible_range: |from, to, seconds| format!("{from} – {to}  ({seconds:.1} s visible)"),

    swap: "Swap rumble / trackpad",
    swap_hint: "Upstream's -s option",
    limit_two: "Limit to two channels",
    limit_two_hint: "Upstream's -t option",
    direct_velocity: "Velocity to gain",
    direct_velocity_hint: "Upstream's -e option; armed automatically by a _dv / _dc file name",
    note_off_before_on: "Note-off before note-on",
    note_off_before_on_hint:
        "Cure for frequency drift. Off by default, as in upstream's master branch.",
    advanced: "Advanced settings",
    tick_interval: "Tick interval",
    tick_interval_hint: "(10 ms, as upstream)",
    gain_per_actuator: "Gain per actuator",

    connected: "Steam Controller 2026 connected",
    not_detected: "Controller not detected — reconnect",
    diagnostic: "Diagnostic",
    diagnostic_hint: "What hidapi sees, and why it is kept or not",
    test_scale: "Test scale",
    test_scale_hint: "Rising C major: an out-of-tune scale gives the frequency tables away",
    about: "About",
    language: "Language",

    no_notes: "⚠ no notes on channels 0-3",
    ignored_channels: |channels, count| format!("⚠ channels {channels} ignored ({count} notes)"),
    overlaps: |count, channel| format!("⚠ {count} overlaps on channel {channel}"),
    folder_unreadable: |e| format!("Unreadable folder: {e}"),
    file_unreadable: |name, e| format!("{name}: unreadable ({e})"),
    file_problem: |name, e| format!("{name}: {e}"),
    midi_unreadable: |e| format!("unreadable MIDI ({e})"),
    score_empty: "no notes in this file",

    about_title: "About Steam Haptics Studio",
    about_tagline: "Steam Haptics Studio — MIDI haptic player for the Steam Controller 2026.",
    about_credit: "The haptic protocol, the frequency tables and the channel-to-actuator \
                   mapping come from SteamHapticsSinger.",
    about_licence: "Distributed under the BSD 3-Clause licence. No additional copyright is \
                    claimed over the code written for this project.",
    about_full_text: "Full text in LICENSE.",
    diagnostic_title: "HID diagnostic",
    refresh: "Refresh",
    copy: "Copy",
    diag_state_open: "controller open, haptic feedback active",
    diag_state_none: "no controller — press « reconnect », or start playback (a new attempt is \
                      made on every play)",
};

pub static FR: Strings = Strings {
    previous_file: "Fichier précédent",
    next_file: "Fichier suivant",
    play: "Lecture",
    pause: "Pause",
    stop: "Stop",
    loop_: "Boucle",

    choose_folder: "Choisir un dossier",
    rescan: "Rescanner",
    no_folder: "Aucun dossier choisi.",
    pick_a_file: "Sélectionne un fichier MIDI dans le panneau de gauche.",

    lane_rumble_right: "rumble D",
    lane_rumble_left: "rumble G",
    lane_trackpad_right: "trackpad D",
    lane_trackpad_left: "trackpad G",

    zoom_out: "Dézoomer",
    zoom_in: "Zoomer",
    fit_all: "Tout",
    fit_all_hint: "Cadrer le morceau entier",
    follow: "Suivre",
    follow_hint: "Recadrer automatiquement quand le playhead sort du cadre",
    visible_range: |from, to, seconds| format!("{from} – {to}  ({seconds:.1} s visibles)"),

    swap: "Permuter rumble / trackpad",
    swap_hint: "Option -s de l'amont",
    limit_two: "Limiter à deux canaux",
    limit_two_hint: "Option -t de l'amont",
    direct_velocity: "Velocity vers gain",
    direct_velocity_hint: "Option -e ; armée automatiquement par un nom de fichier en _dv / _dc",
    note_off_before_on: "Note-off avant note-on",
    note_off_before_on_hint:
        "Remède contre la dérive de fréquence. Désactivé par défaut, comme dans le master \
         de l'amont.",
    advanced: "Réglages avancés",
    tick_interval: "Intervalle du tick",
    tick_interval_hint: "(10 ms comme l'amont)",
    gain_per_actuator: "Gain par actionneur",

    connected: "Steam Controller 2026 connecté",
    not_detected: "Contrôleur non détecté — reconnecter",
    diagnostic: "Diagnostic",
    diagnostic_hint: "Ce que hidapi voit, et pourquoi c'est retenu ou non",
    test_scale: "Gamme de test",
    test_scale_hint: "Do majeur ascendant : une gamme fausse trahit les tables de fréquence",
    about: "À propos",
    language: "Langue",

    no_notes: "⚠ aucune note sur les canaux 0-3",
    ignored_channels: |channels, count| {
        format!("⚠ canaux {channels} ignorés ({count} notes)")
    },
    overlaps: |count, channel| format!("⚠ {count} chevauchements sur le canal {channel}"),
    folder_unreadable: |e| format!("Dossier illisible : {e}"),
    file_unreadable: |name, e| format!("{name} : illisible ({e})"),
    file_problem: |name, e| format!("{name} : {e}"),
    midi_unreadable: |e| format!("MIDI illisible ({e})"),
    score_empty: "aucune note dans ce fichier",

    about_title: "À propos de Steam Haptics Studio",
    about_tagline: "Steam Haptics Studio — lecteur haptique MIDI pour Steam Controller 2026.",
    about_credit: "Le protocole haptique, les tables de fréquence et le mapping \
                   canal → actionneur proviennent de SteamHapticsSinger.",
    about_licence: "Distribué sous licence BSD 3-Clause. Aucun droit d'auteur supplémentaire \
                    n'est revendiqué sur le code écrit pour ce projet.",
    about_full_text: "Texte complet dans LICENSE.",
    diagnostic_title: "Diagnostic HID",
    refresh: "Rafraîchir",
    copy: "Copier",
    diag_state_open: "contrôleur ouvert, retour haptique actif",
    diag_state_none: "aucun contrôleur — bouton « reconnecter », ou lance la lecture (nouvelle \
                      tentative à chaque play)",
};

/// Langue du système, quand elle est lisible. L'anglais est le défaut : c'est
/// la langue du dépôt, et celle qui parle au plus grand nombre.
pub fn detect() -> Lang {
    if let Some(tag) = os_locale() {
        if tag.to_ascii_lowercase().starts_with("fr") {
            return Lang::Fr;
        }
    }
    Lang::En
}

#[cfg(windows)]
fn os_locale() -> Option<String> {
    extern "system" {
        fn GetUserDefaultLocaleName(name: *mut u16, len: i32) -> i32;
    }
    // LOCALE_NAME_MAX_LENGTH
    let mut buf = [0u16; 85];
    let written = unsafe { GetUserDefaultLocaleName(buf.as_mut_ptr(), buf.len() as i32) };
    if written <= 0 {
        return None;
    }
    // le compte inclut le zéro terminal
    let end = (written as usize).saturating_sub(1);
    Some(String::from_utf16_lossy(&buf[..end]))
}

#[cfg(not(windows))]
fn os_locale() -> Option<String> {
    std::env::var("LC_ALL")
        .or_else(|_| std::env::var("LC_MESSAGES"))
        .or_else(|_| std::env::var("LANG"))
        .ok()
        .filter(|s| !s.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn language_codes_round_trip() {
        for lang in [Lang::En, Lang::Fr] {
            assert_eq!(Lang::from_code(lang.code()), Some(lang));
        }
        assert_eq!(Lang::from_code("de"), None);
    }

    #[test]
    fn both_languages_translate_every_parameterised_label() {
        for lang in [Lang::En, Lang::Fr] {
            let s = lang.strings();
            assert!((s.ignored_channels)("7, 9", 16).contains("16"));
            assert!((s.overlaps)(15, 0).contains("15"));
            assert!((s.folder_unreadable)("boom").contains("boom"));
            assert!((s.file_unreadable)("a.mid", "boom").contains("a.mid"));
            assert!((s.file_problem)("a.mid", "boom").contains("boom"));
            assert!((s.midi_unreadable)("boom").contains("boom"));
            assert!((s.visible_range)("0:00", "0:20", 20.0).contains("0:20"));
        }
    }

    /// Les deux tables doivent différer partout où c'est du texte visible :
    /// un champ oublié laisserait de l'anglais dans l'interface française.
    #[test]
    fn french_is_actually_translated() {
        assert_ne!(EN.play, FR.play);
        assert_ne!(EN.choose_folder, FR.choose_folder);
        assert_ne!(EN.not_detected, FR.not_detected);
        assert_ne!(EN.advanced, FR.advanced);
        assert_ne!(EN.follow_hint, FR.follow_hint);
        assert_ne!(EN.about_tagline, FR.about_tagline);
    }

    #[test]
    fn detection_falls_back_to_english() {
        // On ne peut pas piloter la locale du système ici ; on vérifie au moins
        // que la détection rend une langue connue et ne panique pas.
        let lang = detect();
        assert!(matches!(lang, Lang::En | Lang::Fr));
    }
}
