#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod device;
mod geometry;
mod i18n;
mod library;
mod player;
mod score;
mod ui;

use std::path::PathBuf;

use app::{Cmd, PlayerHandle};
use device::DeviceOpts;
use i18n::Lang;
use library::LibraryNode;
use score::HapticScore;

const ROOT_KEY: &str = "library_root";
const LANG_KEY: &str = "language";
const APP_TITLE: &str = "Steam Haptics Studio";

pub struct StudioApp {
    pub player: PlayerHandle,
    pub root: Option<PathBuf>,
    pub tree: Option<LibraryNode>,
    /// tous les fichiers de l'arbre à plat, dans l'ordre d'affichage —
    /// c'est l'ordre du « suivant » et du « précédent »
    pub playlist: Vec<PathBuf>,
    pub selected: Option<PathBuf>,
    pub score: Option<HapticScore>,
    pub opts: DeviceOpts,
    pub looping: bool,
    pub note_off_before_on: bool,
    pub tick_interval_ms: u32,
    pub error: Option<String>,
    pub show_about: bool,
    /// trace HID, calculée à la demande depuis la barre de statut
    pub diagnostic: Option<String>,
    /// fenêtre temporelle affichée par le piano roll
    pub view: geometry::View,
    /// recentrer automatiquement quand le playhead sort du cadre
    pub follow: bool,
    pub lang: Lang,
}

impl StudioApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        cc.egui_ctx.set_visuals(egui::Visuals::dark());

        let mut me = Self {
            player: PlayerHandle::spawn(),
            root: None,
            tree: None,
            playlist: Vec::new(),
            selected: None,
            score: None,
            opts: DeviceOpts::default(),
            looping: false,
            note_off_before_on: false,
            tick_interval_ms: 10,
            error: None,
            show_about: false,
            diagnostic: None,
            view: geometry::View::full(0.0),
            follow: true,
            // Anglais par défaut ; un système en français démarre en français.
            // Un choix explicite déjà mémorisé l'emporte sur les deux.
            lang: cc
                .storage
                .and_then(|s| eframe::get_value::<String>(s, LANG_KEY))
                .and_then(|c| Lang::from_code(&c))
                .unwrap_or_else(i18n::detect),
        };

        // `--lang fr` force la langue pour cette exécution.
        if let Some(lang) = lang_from_args() {
            me.lang = lang;
        }

        // Un chemin passé en argument gagne sur la racine mémorisée. Un dossier
        // devient la racine ; un fichier ouvre son dossier parent et se
        // sélectionne — pratique pour lancer l'app sur un morceau précis.
        let arg = std::env::args()
            .skip(1)
            .find(|a| !a.starts_with("--") && Lang::from_code(a).is_none())
            .map(PathBuf::from);
        let (root, preselect) = match arg {
            Some(p) if p.is_dir() => (Some(p), None),
            Some(p) if p.is_file() => (p.parent().map(PathBuf::from), Some(p)),
            _ => (None, None),
        };

        let root = root.or_else(|| {
            // La racine est relue au démarrage : on ne redemande pas le dossier
            // à chaque lancement.
            cc.storage
                .and_then(|s| eframe::get_value::<String>(s, ROOT_KEY))
                .map(PathBuf::from)
                .filter(|p| p.is_dir())
        });

        if let Some(root) = root {
            me.set_root(root);
        }
        if let Some(path) = preselect {
            me.select(path);
        }
        me
    }

    pub fn set_root(&mut self, root: PathBuf) {
        match library::scan(&root) {
            Ok(tree) => {
                let mut playlist = Vec::new();
                flatten(&tree, &mut playlist);
                self.tree = Some(tree);
                self.playlist = playlist;
                self.root = Some(root);
                self.error = None;
            }
            Err(e) => {
                self.error = Some((self.lang.strings().folder_unreadable)(&e.to_string()));
            }
        }
    }

    pub fn pick_root(&mut self) {
        if let Some(dir) = rfd::FileDialog::new().pick_folder() {
            self.set_root(dir);
        }
    }

    pub fn select(&mut self, path: PathBuf) {
        self.selected = Some(path.clone());
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();

        let t = self.lang.strings();
        let bytes = match std::fs::read(&path) {
            Ok(b) => b,
            Err(e) => {
                self.score = None;
                self.error = Some((t.file_unreadable)(&name, &e.to_string()));
                return;
            }
        };

        match score::parse_score(&bytes, &name) {
            Ok(s) => {
                self.error = None;
                // Un morceau long ne s'affiche pas d'un bloc : illisible.
                self.view = geometry::View::default_for(s.duration_ms as f32);
                self.follow = true;
                self.player.send(Cmd::Load(s.clone()));
                self.score = Some(s);
            }
            Err(e) => {
                // Le fichier est signalé inutilisable, l'app ne tombe pas (spec §6).
                self.score = None;
                let why = match &e {
                    score::ScoreError::Unreadable(inner) => (t.midi_unreadable)(inner),
                    score::ScoreError::Empty => t.score_empty.to_string(),
                };
                self.error = Some((t.file_problem)(&name, &why));
            }
        }
    }

    /// Fichier suivant (`delta = 1`) ou précédent (`delta = -1`) dans l'arbre.
    pub fn step(&mut self, delta: isize) {
        if self.playlist.is_empty() {
            return;
        }
        let current = self
            .selected
            .as_ref()
            .and_then(|s| self.playlist.iter().position(|p| p == s))
            .unwrap_or(0) as isize;
        let len = self.playlist.len() as isize;
        let next = ((current + delta) % len + len) % len;
        let path = self.playlist[next as usize].clone();
        self.select(path);
    }

    pub fn push_opts(&mut self) {
        self.player.send(Cmd::SetOpts(self.opts));
    }
}

/// `--lang fr` / `--lang=fr`. Une langue inconnue est ignorée plutôt que fatale :
/// l'application est utilisable dans tous les cas.
fn lang_from_args() -> Option<Lang> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    for (i, arg) in args.iter().enumerate() {
        if let Some(code) = arg.strip_prefix("--lang=") {
            return Lang::from_code(code);
        }
        if arg == "--lang" {
            return args.get(i + 1).and_then(|c| Lang::from_code(c));
        }
    }
    None
}

fn flatten(node: &LibraryNode, out: &mut Vec<PathBuf>) {
    match node {
        LibraryNode::File { path, .. } => out.push(path.clone()),
        LibraryNode::Dir { children, .. } => {
            for child in children {
                flatten(child, out);
            }
        }
    }
}

impl eframe::App for StudioApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let status = self.player.status();

        // Le playhead doit avancer sans interaction de l'utilisateur.
        if status.state == player::PlayerState::Playing {
            ctx.request_repaint_after(std::time::Duration::from_millis(16));
        }

        egui::TopBottomPanel::top("transport").show(ctx, |ui| self.transport_bar(ui, &status));
        egui::TopBottomPanel::bottom("status").show(ctx, |ui| self.status_bar(ui, &status));
        egui::SidePanel::left("library")
            .resizable(true)
            .default_width(260.0)
            .width_range(180.0..=460.0)
            .show(ctx, |ui| self.library_panel(ui));
        egui::CentralPanel::default().show(ctx, |ui| self.piano_roll(ui, &status));

        self.about_window(ctx);
        self.diagnostic_window(ctx, &status);
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        if let Some(root) = &self.root {
            eframe::set_value(storage, ROOT_KEY, &root.to_string_lossy().to_string());
        }
        eframe::set_value(storage, LANG_KEY, &self.lang.code().to_string());
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        // Extinction des actionneurs quelle que soit la manière de fermer (spec §6).
        self.player.send(Cmd::Stop);
        std::thread::sleep(std::time::Duration::from_millis(60));
    }
}

/// Écrit une trace en ligne de commande depuis un binaire graphique.
///
/// En release l'exécutable est en sous-système « windows » : il démarre sans
/// console et sans handle de sortie valide. Quand la sortie n'est pas redirigée,
/// on s'accroche à la console du terminal appelant et on écrit dans `CONOUT$` —
/// `AttachConsole` seul ne rebranche pas les handles standard de Rust.
#[cfg(windows)]
fn emit(text: &str) {
    use std::io::Write;

    extern "system" {
        fn AttachConsole(process_id: u32) -> i32;
        fn GetStdHandle(which: u32) -> isize;
    }
    const ATTACH_PARENT_PROCESS: u32 = u32::MAX;
    const STD_OUTPUT_HANDLE: u32 = -11i32 as u32;

    // Sortie redirigée (`> fichier`, pipe) : le handle est valide, stdout suffit.
    let redirected = unsafe { GetStdHandle(STD_OUTPUT_HANDLE) } > 0;
    if !redirected {
        unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
        if let Ok(mut console) = std::fs::OpenOptions::new().write(true).open("CONOUT$") {
            let _ = console.write_all(text.as_bytes());
            return;
        }
    }
    print!("{text}");
    let _ = std::io::stdout().flush();
}

#[cfg(not(windows))]
fn emit(text: &str) {
    use std::io::Write;
    print!("{text}");
    let _ = std::io::stdout().flush();
}

fn main() -> eframe::Result<()> {
    // `shs-studio --devices` : trace d'énumération HID (Task 10, étape 1).
    if std::env::args().any(|a| a == "--devices") {
        emit(&device::describe_devices(true));
        return Ok(());
    }

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1100.0, 700.0])
            .with_min_inner_size([780.0, 500.0])
            .with_title(APP_TITLE),
        ..Default::default()
    };
    eframe::run_native(
        "steam-haptics-studio",
        options,
        Box::new(|cc| Ok(Box::new(StudioApp::new(cc)))),
    )
}

