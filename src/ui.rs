//! Rendu egui. La géométrie du piano roll vit dans `geometry.rs`, testée à part,
//! et tous les libellés viennent de `i18n.rs`.

use std::path::PathBuf;

use egui::{Color32, FontId, Pos2, Rect, Sense, Stroke, Vec2};

use crate::app::{Cmd, Status};
use crate::geometry::{format_time, lane_of_channel, note_y, View, BLOCK_HEIGHT, LANE_COUNT};
use crate::i18n::{Lang, Strings};
use crate::library::LibraryNode;
use crate::player::PlayerState;
use crate::StudioApp;

const LANE_BG_A: Color32 = Color32::from_rgb(0x16, 0x18, 0x1d);
const LANE_BG_B: Color32 = Color32::from_rgb(0x1b, 0x1e, 0x24);
const NOTE_RUMBLE: Color32 = Color32::from_rgb(0x5c, 0xc8, 0xff);
const NOTE_TRACKPAD: Color32 = Color32::from_rgb(0xff, 0xb0, 0x57);
const PLAYHEAD: Color32 = Color32::from_rgb(0xff, 0x4d, 0x6d);
const GRID: Color32 = Color32::from_rgb(0x2a, 0x2e, 0x36);
const WARN: Color32 = Color32::from_rgb(0xfb, 0xbf, 0x24);
const DOT_ON: Color32 = Color32::from_rgb(0x4a, 0xde, 0x80);
const DOT_OFF: Color32 = Color32::from_rgb(0xf8, 0x71, 0x71);

/// Glyphes vérifiés un par un à l'écran : la police par défaut d'egui est
/// lacunaire et rend un carré vide pour ce qu'elle n'a pas. Sont absents, entre
/// autres : `❚❚` (U+275A), `▮` (U+25AE), `‖` (U+2016) et `→` (U+2192).
/// Ne remplacer un de ces caractères qu'après l'avoir vu s'afficher.
const ICON_PREV: &str = "◀◀";
const ICON_NEXT: &str = "▶▶";
const ICON_PLAY: &str = "▶";
const ICON_PAUSE: &str = "⏸";
const ICON_STOP: &str = "■";
const ICON_LOOP: &str = "↻";

const GUTTER: f32 = 96.0;

impl StudioApp {
    fn tr(&self) -> &'static Strings {
        self.lang.strings()
    }

    fn lane_labels(&self) -> [&'static str; LANE_COUNT] {
        let t = self.tr();
        // Par défaut (swap = false) les canaux 0 et 1 partent sur les haptics 4
        // et 3, donc sur les rumbles — c'est le défaut de la v1.11.1 de l'amont.
        if self.opts.swap {
            [
                t.lane_trackpad_right,
                t.lane_trackpad_left,
                t.lane_rumble_right,
                t.lane_rumble_left,
            ]
        } else {
            [
                t.lane_rumble_right,
                t.lane_rumble_left,
                t.lane_trackpad_right,
                t.lane_trackpad_left,
            ]
        }
    }

    // ---------------------------------------------------------------- transport

    pub fn transport_bar(&mut self, ui: &mut egui::Ui, status: &Status) {
        let t = self.tr();
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            if ui.button(ICON_PREV).on_hover_text(t.previous_file).clicked() {
                self.step(-1);
            }

            if status.state == PlayerState::Playing {
                if ui.button(ICON_PAUSE).on_hover_text(t.pause).clicked() {
                    self.player.send(Cmd::Pause);
                }
            } else if ui.button(ICON_PLAY).on_hover_text(t.play).clicked() {
                // Nouvelle énumération à chaque play si rien n'est branché (spec §6).
                if !status.connected {
                    self.player.send(Cmd::Reopen);
                }
                self.player.send(Cmd::Play);
            }

            if ui.button(ICON_STOP).on_hover_text(t.stop).clicked() {
                self.player.send(Cmd::Stop);
            }
            if ui.button(ICON_NEXT).on_hover_text(t.next_file).clicked() {
                self.step(1);
            }
            if ui
                .selectable_label(self.looping, ICON_LOOP)
                .on_hover_text(t.loop_)
                .clicked()
            {
                self.looping = !self.looping;
                self.player.send(Cmd::SetLoop(self.looping));
            }

            ui.separator();

            let duration = self.score.as_ref().map(|s| s.duration_ms).unwrap_or(0);
            ui.monospace(format!(
                "{} / {}",
                format_time(status.position_ms),
                format_time(duration)
            ));

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if let Some(name) = self
                    .selected
                    .as_ref()
                    .and_then(|p| p.file_name())
                    .map(|n| n.to_string_lossy().to_string())
                {
                    ui.label(egui::RichText::new(name).weak());
                }
            });
        });
        ui.add_space(4.0);
    }

    // ------------------------------------------------------------------ library

    pub fn library_panel(&mut self, ui: &mut egui::Ui) {
        let t = self.tr();
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            if ui.button(format!("📁 {}", t.choose_folder)).clicked() {
                self.pick_root();
            }
            if self.root.is_some() && ui.button("⟳").on_hover_text(t.rescan).clicked() {
                if let Some(root) = self.root.clone() {
                    self.set_root(root);
                }
            }
        });
        if let Some(root) = &self.root {
            ui.add(
                egui::Label::new(egui::RichText::new(root.to_string_lossy()).weak().small())
                    .truncate(),
            )
            .on_hover_text(root.to_string_lossy());
        }
        ui.separator();

        let mut clicked: Option<PathBuf> = None;
        egui::ScrollArea::both().show(ui, |ui| match &self.tree {
            Some(tree) => draw_tree(ui, tree, &self.selected, &mut clicked, true),
            None => {
                ui.label(egui::RichText::new(t.no_folder).weak());
            }
        });

        if let Some(path) = clicked {
            self.select(path);
        }
    }

    // --------------------------------------------------------------- piano roll

    pub fn piano_roll(&mut self, ui: &mut egui::Ui, status: &Status) {
        let t = self.tr();
        let Some(score) = &self.score else {
            ui.centered_and_justified(|ui| {
                ui.label(egui::RichText::new(t.pick_a_file).weak());
            });
            return;
        };

        let duration = score.duration_ms as f32;
        let size = Vec2::new(ui.available_width(), (ui.available_height() - 118.0).max(160.0));
        let (rect, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
        let painter = ui.painter_at(rect);

        let canvas = Rect::from_min_max(
            Pos2::new(rect.left() + GUTTER, rect.top()),
            Pos2::new(rect.right(), rect.bottom()),
        );
        let lane_h = rect.height() / LANE_COUNT as f32;

        // --- fenêtre visible -------------------------------------------------
        self.view.clamp_to(duration);

        // Molette : zoom autour du curseur ; avec Maj, défilement horizontal.
        if response.hovered() {
            let (scroll, shift) = ui.input(|i| (i.raw_scroll_delta.y, i.modifiers.shift));
            if scroll.abs() > 0.0 {
                if let Some(pos) = ui.input(|i| i.pointer.hover_pos()) {
                    let pivot = pos.x - canvas.left();
                    if shift {
                        self.view
                            .pan(-scroll / canvas.width() * self.view.span_ms, duration);
                    } else {
                        // molette vers le haut = on rapproche
                        let factor = (-scroll * 0.0015).exp();
                        self.view.zoom_at(factor, pivot, canvas.width(), duration);
                    }
                    self.follow = false;
                }
            }
        }

        // Suivi du playhead : on ne recadre que lorsqu'il sort, pour éviter un
        // défilement permanent qui rendrait la lecture illisible.
        let head_ms = status.position_ms as f32;
        if self.follow && status.state == PlayerState::Playing && !self.view.contains(head_ms) {
            self.view.center_on(head_ms, duration);
        }
        let view = self.view;
        let labels = self.lane_labels();

        // fond des voies + intitulés
        for lane in 0..LANE_COUNT {
            let top = rect.top() + lane as f32 * lane_h;
            let lane_rect = Rect::from_min_max(
                Pos2::new(canvas.left(), top),
                Pos2::new(canvas.right(), top + lane_h),
            );
            painter.rect_filled(
                lane_rect,
                0.0,
                if lane % 2 == 0 { LANE_BG_A } else { LANE_BG_B },
            );
            let muted = self.opts.limit_two && lane >= 2;
            painter.text(
                Pos2::new(rect.left() + 10.0, top + lane_h / 2.0),
                egui::Align2::LEFT_CENTER,
                labels[lane],
                FontId::proportional(12.0),
                if muted {
                    Color32::from_gray(90)
                } else {
                    Color32::from_gray(180)
                },
            );
        }

        // graduation temporelle
        for (x, label) in time_gridlines(&view, canvas.width()) {
            let gx = canvas.left() + x;
            painter.line_segment(
                [Pos2::new(gx, rect.top()), Pos2::new(gx, rect.bottom())],
                Stroke::new(1.0_f32, GRID),
            );
            painter.text(
                Pos2::new(gx + 3.0, rect.bottom() - 12.0),
                egui::Align2::LEFT_CENTER,
                label,
                FontId::proportional(10.0),
                Color32::from_gray(110),
            );
        }

        // notes — on saute celles hors cadre, un gros morceau zoomé n'en dessine
        // alors qu'une poignée
        for n in &score.notes {
            let lane = lane_of_channel(n.channel);
            if lane >= LANE_COUNT {
                continue;
            }
            if (n.end_ms as f32) < view.start_ms || (n.start_ms as f32) > view.end_ms() {
                continue;
            }
            let x = view.x_of(n.start_ms as f32, canvas.width());
            let w = (view.x_of(n.end_ms as f32, canvas.width()) - x).max(2.0);
            let y = rect.top() + lane as f32 * lane_h + note_y(n.note, lane_h);
            let muted = self.opts.limit_two && lane >= 2;
            let colour = if lane < 2 { NOTE_RUMBLE } else { NOTE_TRACKPAD };
            painter.rect_filled(
                Rect::from_min_size(Pos2::new(canvas.left() + x, y), Vec2::new(w, BLOCK_HEIGHT)),
                1.0,
                if muted { colour.gamma_multiply(0.28) } else { colour },
            );
        }

        // playhead, seulement s'il est dans le cadre
        if view.contains(head_ms) {
            let px = canvas.left() + view.x_of(head_ms, canvas.width());
            painter.line_segment(
                [Pos2::new(px, rect.top()), Pos2::new(px, rect.bottom())],
                Stroke::new(2.0_f32, PLAYHEAD),
            );
        }

        // clic ou drag n'importe où pour sauter
        if response.clicked() || response.dragged() {
            if let Some(pos) = response.interact_pointer_pos() {
                let ms = view.seek_target(pos.x - canvas.left(), canvas.width(), duration);
                self.player.send(Cmd::Seek(ms.round() as u32));
            }
        }

        ui.add_space(4.0);
        self.zoom_row(ui, duration);
        ui.add_space(4.0);
        self.settings_row(ui, status);
    }

    /// Barre de navigation temporelle : niveau de zoom et position dans le morceau.
    fn zoom_row(&mut self, ui: &mut egui::Ui, duration: f32) {
        let t = self.tr();
        ui.horizontal(|ui| {
            if ui.button("−").on_hover_text(t.zoom_out).clicked() {
                self.view.zoom_at(1.6, 0.0, 1.0, duration);
            }
            if ui.button("+").on_hover_text(t.zoom_in).clicked() {
                self.view.zoom_at(1.0 / 1.6, 0.0, 1.0, duration);
                self.follow = false;
            }
            if ui.button(t.fit_all).on_hover_text(t.fit_all_hint).clicked() {
                self.view = View::full(duration);
            }
            if ui
                .selectable_label(self.follow, t.follow)
                .on_hover_text(t.follow_hint)
                .clicked()
            {
                self.follow = !self.follow;
            }

            ui.separator();

            // Défilement horizontal.
            let max_start = (duration - self.view.span_ms).max(0.0);
            let mut start = self.view.start_ms;
            let slider = ui.add_enabled(
                max_start > 0.0,
                egui::Slider::new(&mut start, 0.0..=max_start)
                    .show_value(false)
                    .custom_formatter(|v, _| format_time(v as u32)),
            );
            if slider.changed() {
                self.view.start_ms = start;
                self.view.clamp_to(duration);
                self.follow = false;
            }

            ui.label(
                egui::RichText::new((t.visible_range)(
                    &format_time(self.view.start_ms as u32),
                    &format_time(self.view.end_ms() as u32),
                    self.view.span_ms / 1000.0,
                ))
                .weak()
                .small(),
            );
        });
    }

    // ------------------------------------------------------------------ réglages

    fn settings_row(&mut self, ui: &mut egui::Ui, status: &Status) {
        let t = self.tr();
        ui.horizontal_wrapped(|ui| {
            if ui
                .checkbox(&mut self.opts.swap, t.swap)
                .on_hover_text(t.swap_hint)
                .changed()
            {
                self.push_opts();
            }
            if ui
                .checkbox(&mut self.opts.limit_two, t.limit_two)
                .on_hover_text(t.limit_two_hint)
                .changed()
            {
                self.push_opts();
            }

            let mut dv = status.direct_velocity;
            if ui
                .checkbox(&mut dv, t.direct_velocity)
                .on_hover_text(t.direct_velocity_hint)
                .changed()
            {
                self.player.send(Cmd::SetDirectVelocity(dv));
            }

            if ui
                .checkbox(&mut self.note_off_before_on, t.note_off_before_on)
                .on_hover_text(t.note_off_before_on_hint)
                .changed()
            {
                self.player
                    .send(Cmd::SetNoteOffBeforeOn(self.note_off_before_on));
            }
        });

        ui.collapsing(t.advanced, |ui| {
            ui.horizontal(|ui| {
                ui.label(t.tick_interval);
                if ui
                    .add(
                        egui::DragValue::new(&mut self.tick_interval_ms)
                            .range(1..=100)
                            .suffix(" ms"),
                    )
                    .changed()
                {
                    self.player.send(Cmd::SetInterval(self.tick_interval_ms));
                }
                ui.label(egui::RichText::new(t.tick_interval_hint).weak().small());
            });

            ui.horizontal(|ui| {
                ui.label(t.gain_per_actuator);
                let mut changed = false;
                for haptic in 0..5 {
                    changed |= ui
                        .add(
                            egui::DragValue::new(&mut self.opts.gain_modifier[haptic])
                                .range(-128..=127)
                                .speed(1.0)
                                .prefix(format!("{haptic}: ")),
                        )
                        .changed();
                }
                if changed {
                    self.push_opts();
                }
            });
        });
    }

    // ----------------------------------------------------------------- statut

    pub fn status_bar(&mut self, ui: &mut egui::Ui, status: &Status) {
        let t = self.tr();
        ui.add_space(3.0);
        ui.horizontal_wrapped(|ui| {
            if status.connected {
                ui.colored_label(DOT_ON, "●");
                ui.label(t.connected);
            } else {
                ui.colored_label(DOT_OFF, "●");
                if ui.button(t.not_detected).clicked() {
                    self.player.send(Cmd::Reopen);
                }
            }

            if ui
                .button(t.diagnostic)
                .on_hover_text(t.diagnostic_hint)
                .clicked()
            {
                self.diagnostic = Some(diagnostic_text(status, self.lang));
            }

            ui.separator();

            if let Some(err) = &self.error {
                ui.colored_label(DOT_OFF, format!("⚠ {err}"));
            }

            // Les deux informations qui expliquent pourquoi un fichier sonne mal.
            if let Some(score) = &self.score {
                if score.notes.is_empty() {
                    ui.colored_label(WARN, t.no_notes);
                }
                for w in &score.warnings {
                    let text = match w {
                        crate::score::ScoreWarning::IgnoredChannels {
                            channels,
                            note_count,
                        } => {
                            let list = channels
                                .iter()
                                .map(|c| c.to_string())
                                .collect::<Vec<_>>()
                                .join(", ");
                            (t.ignored_channels)(&list, *note_count)
                        }
                        crate::score::ScoreWarning::OverlappingNotes { channel, count } => {
                            (t.overlaps)(*count, *channel)
                        }
                    };
                    ui.colored_label(WARN, text);
                }
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(t.about).clicked() {
                    self.show_about = true;
                }
                if ui
                    .button(t.test_scale)
                    .on_hover_text(t.test_scale_hint)
                    .clicked()
                {
                    if !status.connected {
                        self.player.send(Cmd::Reopen);
                    }
                    self.player.send(Cmd::TestScale);
                }

                ui.separator();
                self.language_picker(ui);
            });
        });
        ui.add_space(3.0);
    }

    fn language_picker(&mut self, ui: &mut egui::Ui) {
        let t = self.tr();
        egui::ComboBox::from_id_salt("lang")
            .selected_text(self.lang.code().to_uppercase())
            .width(52.0)
            .show_ui(ui, |ui| {
                for lang in [Lang::En, Lang::Fr] {
                    let label = match lang {
                        Lang::En => "English",
                        Lang::Fr => "Français",
                    };
                    ui.selectable_value(&mut self.lang, lang, label);
                }
            })
            .response
            .on_hover_text(t.language);
    }

    pub fn diagnostic_window(&mut self, ctx: &egui::Context, status: &Status) {
        let Some(text) = self.diagnostic.clone() else {
            return;
        };
        let t = self.tr();
        let mut open = true;
        egui::Window::new(t.diagnostic_title)
            .open(&mut open)
            .collapsible(false)
            .default_width(680.0)
            .show(ctx, |ui| {
                egui::ScrollArea::both().max_height(360.0).show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut text.as_str())
                            .font(egui::TextStyle::Monospace)
                            .desired_width(f32::INFINITY),
                    );
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if ui.button(t.refresh).clicked() {
                        self.diagnostic = Some(diagnostic_text(status, self.lang));
                    }
                    if ui.button(t.copy).clicked() {
                        ui.ctx().copy_text(text.clone());
                    }
                });
            });
        if !open {
            self.diagnostic = None;
        }
    }

    pub fn about_window(&mut self, ctx: &egui::Context) {
        let t = self.tr();
        let mut open = self.show_about;
        egui::Window::new(t.about_title)
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label(t.about_tagline);
                ui.add_space(8.0);
                ui.separator();
                ui.add_space(8.0);
                ui.label(t.about_credit);
                ui.add_space(6.0);
                ui.label("Copyright (c) 2015-2016 Pila");
                ui.label("Copyright (c) 2022-2026 Crazy, AAGaming");
                ui.label(t.about_licence);
                ui.add_space(6.0);
                ui.hyperlink("https://github.com/CrazyCritic89/SteamHapticsSinger");
                ui.add_space(6.0);
                ui.label(egui::RichText::new(t.about_full_text).weak().small());
            });
        self.show_about = open;
    }
}

/// Trace HID, conclue par l'état réel du thread de lecture.
///
/// On ne retente pas une ouverture ici : quand un contrôleur a été trouvé, le
/// thread le détient déjà. C'est donc `status.connected` qui fait foi, et pas
/// une seconde énumération qui se battrait avec lui pour le périphérique.
fn diagnostic_text(status: &Status, lang: Lang) -> String {
    let t = lang.strings();
    let mut out = crate::device::describe_devices(false);
    out.push_str(&format!(
        "\n{}\n",
        if status.connected {
            t.diag_state_open
        } else {
            t.diag_state_none
        }
    ));
    out
}

/// Arbre de dossiers. Renvoie le chemin cliqué via `clicked` plutôt que d'agir
/// directement : l'appelant tient `&self.tree` emprunté pendant le dessin.
fn draw_tree(
    ui: &mut egui::Ui,
    node: &LibraryNode,
    selected: &Option<PathBuf>,
    clicked: &mut Option<PathBuf>,
    is_root: bool,
) {
    match node {
        LibraryNode::File { name, path } => {
            let is_selected = selected.as_ref() == Some(path);
            if ui.selectable_label(is_selected, name).clicked() {
                *clicked = Some(path.clone());
            }
        }
        LibraryNode::Dir { name, children, .. } => {
            egui::CollapsingHeader::new(name)
                .default_open(is_root)
                .show(ui, |ui| {
                    for child in children {
                        draw_tree(ui, child, selected, clicked, false);
                    }
                });
        }
    }
}

/// Graduations régulières : on choisit le plus petit pas « rond » qui laisse au
/// moins 70 px entre deux traits, et on ne gradue que la fenêtre visible.
fn time_gridlines(view: &View, width: f32) -> Vec<(f32, String)> {
    if view.span_ms <= 0.0 || width <= 0.0 {
        return Vec::new();
    }
    const STEPS_S: [f32; 14] = [
        0.05, 0.1, 0.25, 0.5, 1.0, 2.0, 5.0, 10.0, 15.0, 30.0, 60.0, 120.0, 300.0, 600.0,
    ];
    let px_per_ms = width / view.span_ms;
    let step_s = STEPS_S
        .iter()
        .copied()
        .find(|s| s * 1000.0 * px_per_ms >= 70.0)
        .unwrap_or(600.0);
    let step_ms = step_s * 1000.0;

    let mut out = Vec::new();
    let mut t = (view.start_ms / step_ms).ceil() * step_ms;
    while t <= view.end_ms() {
        if t > 0.0 {
            out.push((view.x_of(t, width), format_time(t.round() as u32)));
        }
        t += step_ms;
    }
    out
}

