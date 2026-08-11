//! Conversions temps ↔ pixel du piano roll. Module pur, sans dépendance à egui,
//! pour que la géométrie reste testable indépendamment du rendu (spec §7).

pub const LANE_COUNT: usize = 4;

/// Hauteur d'un bloc de note, en pixels.
pub const BLOCK_HEIGHT: f32 = 6.0;

pub fn lane_of_channel(channel: u8) -> usize {
    channel as usize
}

/// Les hauteurs MIDI utiles vont d'environ 24 à 96 ; on cadre sur cette plage.
const NOTE_MIN: f32 = 24.0;
const NOTE_MAX: f32 = 96.0;

pub fn note_y(note: u8, lane_height: f32) -> f32 {
    let clamped = (note as f32).clamp(NOTE_MIN, NOTE_MAX);
    let ratio = (clamped - NOTE_MIN) / (NOTE_MAX - NOTE_MIN);
    (1.0 - ratio) * (lane_height - BLOCK_HEIGHT)
}

/// `1:12` — utilisé par le transport et l'axe de temps.
pub fn format_time(ms: u32) -> String {
    let total = ms / 1000;
    format!("{}:{:02}", total / 60, total % 60)
}

/// Durée visible minimale : en deçà, on ne lit plus rien d'utile.
pub const MIN_SPAN_MS: f32 = 250.0;

/// Durée visible à l'ouverture d'un morceau.
pub const DEFAULT_SPAN_MS: f32 = 20_000.0;

/// Fenêtre temporelle affichée par le piano roll.
///
/// Afficher le morceau entier sur une page rend les notes illisibles dès qu'il
/// dépasse la minute ; `View` découple ce qu'on regarde de ce qui existe.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    pub start_ms: f32,
    pub span_ms: f32,
}

impl View {
    /// Le morceau entier.
    pub fn full(duration_ms: f32) -> Self {
        Self {
            start_ms: 0.0,
            span_ms: duration_ms.max(MIN_SPAN_MS),
        }
    }

    /// Fenêtre à l'ouverture d'un morceau : assez large pour situer la musique,
    /// assez étroite pour que les notes restent lisibles. Un morceau plus court
    /// que ça tient de toute façon en entier.
    pub fn default_for(duration_ms: f32) -> Self {
        let mut v = Self {
            start_ms: 0.0,
            span_ms: DEFAULT_SPAN_MS,
        };
        v.clamp_to(duration_ms);
        v
    }

    pub fn end_ms(&self) -> f32 {
        self.start_ms + self.span_ms
    }

    pub fn x_of(&self, ms: f32, width: f32) -> f32 {
        if self.span_ms <= 0.0 {
            return 0.0;
        }
        ((ms - self.start_ms) / self.span_ms) * width
    }

    pub fn ms_at(&self, x: f32, width: f32) -> f32 {
        if width <= 0.0 {
            return self.start_ms;
        }
        self.start_ms + (x / width) * self.span_ms
    }

    /// Instant visé par un clic, borné au morceau : un glisser qui sort du cadre
    /// ne doit pas demander un seek négatif ou au-delà de la fin.
    pub fn seek_target(&self, x: f32, width: f32, duration_ms: f32) -> f32 {
        self.ms_at(x, width).clamp(0.0, duration_ms.max(0.0))
    }

    /// Ramène la fenêtre dans `[0, duration]` sans changer sa durée, sauf si
    /// elle est plus large que le morceau — auquel cas elle le cadre en entier.
    pub fn clamp_to(&mut self, duration_ms: f32) {
        let total = duration_ms.max(MIN_SPAN_MS);
        self.span_ms = self.span_ms.clamp(MIN_SPAN_MS, total);
        self.start_ms = self.start_ms.clamp(0.0, total - self.span_ms);
    }

    /// Zoom autour d'un point de l'écran : l'instant sous le curseur ne bouge pas.
    /// `factor < 1` rapproche, `factor > 1` éloigne.
    pub fn zoom_at(&mut self, factor: f32, pivot_x: f32, width: f32, duration_ms: f32) {
        let anchor = self.ms_at(pivot_x, width);
        let ratio = if width > 0.0 { pivot_x / width } else { 0.5 };
        self.span_ms = (self.span_ms * factor).clamp(MIN_SPAN_MS, duration_ms.max(MIN_SPAN_MS));
        self.start_ms = anchor - ratio * self.span_ms;
        self.clamp_to(duration_ms);
    }

    pub fn pan(&mut self, delta_ms: f32, duration_ms: f32) {
        self.start_ms += delta_ms;
        self.clamp_to(duration_ms);
    }

    pub fn center_on(&mut self, ms: f32, duration_ms: f32) {
        self.start_ms = ms - self.span_ms / 2.0;
        self.clamp_to(duration_ms);
    }

    pub fn contains(&self, ms: f32) -> bool {
        ms >= self.start_ms && ms <= self.end_ms()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_ms_to_x_across_the_full_width() {
        let v = View::full(10_000.0);
        assert_eq!(v.x_of(0.0, 800.0), 0.0);
        assert_eq!(v.x_of(5_000.0, 800.0), 400.0);
        assert_eq!(v.x_of(10_000.0, 800.0), 800.0);
    }

    #[test]
    fn round_trips_ms_to_x_to_ms() {
        let v = View::full(10_000.0);
        let back = v.ms_at(v.x_of(3_210.0, 800.0), 800.0);
        assert!((back - 3_210.0).abs() < 0.5, "got {back}");
    }

    #[test]
    fn clamps_seek_at_both_ends() {
        let v = View::full(10_000.0);
        assert_eq!(v.seek_target(-50.0, 800.0, 10_000.0), 0.0);
        assert_eq!(v.seek_target(9_999.0, 800.0, 10_000.0), 10_000.0);
    }

    #[test]
    fn clamps_seek_inside_a_zoomed_window_too() {
        // fenêtre 30 s -> 40 s : un glisser vers la gauche ne remonte pas avant 0
        let v = View { start_ms: 30_000.0, span_ms: 10_000.0 };
        assert_eq!(v.seek_target(-4_000.0, 800.0, 120_000.0), 0.0);
        assert_eq!(v.seek_target(400.0, 800.0, 120_000.0), 35_000.0);
    }

    #[test]
    fn never_divides_by_zero_on_an_empty_score() {
        let v = View::full(0.0);
        assert_eq!(v.x_of(0.0, 800.0), 0.0);
        assert_eq!(v.seek_target(400.0, 800.0, 0.0), 0.0);
    }

    #[test]
    fn places_channels_on_lanes_in_display_order() {
        assert_eq!(lane_of_channel(0), 0);
        assert_eq!(lane_of_channel(3), 3);
    }

    #[test]
    fn puts_high_notes_above_low_ones() {
        let lane_height = 100.0;
        assert!(note_y(84, lane_height) < note_y(36, lane_height));
    }

    #[test]
    fn keeps_extreme_notes_inside_the_lane() {
        let h = 100.0;
        assert!(note_y(0, h) <= h);
        assert!(note_y(127, h) >= 0.0);
        // le bloc entier tient dans la voie, pas seulement son bord haut
        assert!(note_y(0, h) + BLOCK_HEIGHT <= h);
    }

    // --- fenêtre de visualisation ----------------------------------------

    #[test]
    fn full_view_spans_the_whole_piece() {
        let v = View::full(120_000.0);
        assert_eq!(v.start_ms, 0.0);
        assert_eq!(v.span_ms, 120_000.0);
        assert_eq!(v.x_of(60_000.0, 800.0), 400.0);
    }

    #[test]
    fn default_view_caps_long_pieces_but_frames_short_ones() {
        // un morceau de 3 minutes ne s'affiche pas d'un bloc
        let long = View::default_for(180_000.0);
        assert_eq!(long.span_ms, DEFAULT_SPAN_MS);
        assert_eq!(long.start_ms, 0.0);

        // un morceau de 8 secondes tient en entier
        let short = View::default_for(8_000.0);
        assert_eq!(short.span_ms, 8_000.0);
        assert_eq!(short.start_ms, 0.0);
    }

    #[test]
    fn view_round_trips_x_and_ms() {
        let v = View { start_ms: 30_000.0, span_ms: 10_000.0 };
        let back = v.ms_at(v.x_of(34_321.0, 800.0), 800.0);
        assert!((back - 34_321.0).abs() < 0.5, "got {back}");
    }

    #[test]
    fn zoom_keeps_the_instant_under_the_cursor_fixed() {
        let duration = 120_000.0;
        let width = 800.0;
        let mut v = View::full(duration);

        // le curseur est au quart de la largeur : 30 s
        let pivot = 200.0;
        let before = v.ms_at(pivot, width);
        assert!((before - 30_000.0).abs() < 0.01);

        v.zoom_at(0.25, pivot, width, duration);
        let after = v.ms_at(pivot, width);
        assert!((after - before).abs() < 0.5, "avant {before}, apres {after}");
        assert!((v.span_ms - 30_000.0).abs() < 0.01);
    }

    #[test]
    fn zoom_never_goes_below_the_minimum_span() {
        let mut v = View::full(120_000.0);
        for _ in 0..50 {
            v.zoom_at(0.5, 400.0, 800.0, 120_000.0);
        }
        assert_eq!(v.span_ms, MIN_SPAN_MS);
    }

    #[test]
    fn zoom_out_never_exceeds_the_piece() {
        let mut v = View { start_ms: 10_000.0, span_ms: 5_000.0 };
        for _ in 0..50 {
            v.zoom_at(2.0, 400.0, 800.0, 120_000.0);
        }
        assert_eq!(v.span_ms, 120_000.0);
        assert_eq!(v.start_ms, 0.0);
    }

    #[test]
    fn panning_stops_at_both_ends() {
        let duration = 120_000.0;
        let mut v = View { start_ms: 0.0, span_ms: 10_000.0 };

        v.pan(-5_000.0, duration);
        assert_eq!(v.start_ms, 0.0, "on ne recule pas avant le début");

        v.pan(1_000_000.0, duration);
        assert_eq!(v.end_ms(), duration, "on ne dépasse pas la fin");
    }

    #[test]
    fn centring_clamps_near_the_edges() {
        let duration = 120_000.0;
        let mut v = View { start_ms: 0.0, span_ms: 10_000.0 };

        v.center_on(60_000.0, duration);
        assert_eq!(v.start_ms, 55_000.0);

        v.center_on(1_000.0, duration);
        assert_eq!(v.start_ms, 0.0);

        v.center_on(119_000.0, duration);
        assert_eq!(v.end_ms(), duration);
    }

    #[test]
    fn a_view_wider_than_the_piece_frames_it_entirely() {
        let mut v = View { start_ms: 500.0, span_ms: 90_000.0 };
        v.clamp_to(20_000.0);
        assert_eq!(v.start_ms, 0.0);
        assert_eq!(v.span_ms, 20_000.0);
    }

    #[test]
    fn knows_whether_the_playhead_is_visible() {
        let v = View { start_ms: 10_000.0, span_ms: 5_000.0 };
        assert!(v.contains(12_000.0));
        assert!(!v.contains(9_000.0));
        assert!(!v.contains(16_000.0));
    }

    #[test]
    fn formats_time_as_minutes_and_seconds() {
        assert_eq!(format_time(0), "0:00");
        assert_eq!(format_time(72_000), "1:12");
        assert_eq!(format_time(220_000), "3:40");
        assert_eq!(format_time(9_999), "0:09");
    }
}
