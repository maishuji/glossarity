//! The settings window. It runs as a separate process (ADR 0009): it saves each
//! change at once, then tells the background process.

use std::error::Error;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use eframe::egui;
use glossarity_core::languages::{self, Language};
use glossarity_core::settings::{self, Settings, TEXT_SIZES};
use glossarity_core::sources::data_directories;

use crate::control;

const NOT_RUNNING: &str = "Glossarity is not running. Your choices apply when it starts.";

/// How often to look for changes made with the tray icon or the mouse wheel.
const REFRESH: Duration = Duration::from_millis(500);

/// Opens the window and returns when it is closed.
pub fn run() -> Result<(), Box<dyn Error>> {
    let path = settings::default_path();
    let directories = data_directories();
    let window = SettingsWindow {
        settings: Settings::load(&path)?,
        path,
        sources: languages::sources(&directories),
        targets: languages::targets(&directories),
        read_at: Instant::now(),
        message: None,
    };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Glossarity settings")
            .with_app_id("glossarity")
            .with_inner_size([460.0, 340.0])
            .with_min_inner_size([400.0, 300.0]),
        ..Default::default()
    };
    let create = |context: &eframe::CreationContext| {
        context.egui_ctx.all_styles_mut(|style| {
            for font in style.text_styles.values_mut() {
                font.size *= 1.15;
            }
            style.spacing.item_spacing.y = 10.0;
        });
        Ok(Box::new(window) as Box<dyn eframe::App>)
    };
    eframe::run_native("glossarity-settings", options, Box::new(create))?;
    Ok(())
}

struct SettingsWindow {
    path: PathBuf,
    settings: Settings,
    sources: Vec<Language>,
    targets: Vec<Language>,
    read_at: Instant,
    /// Problem with the last change.
    message: Option<String>,
}

impl SettingsWindow {
    /// Saves one change, without touching what the background process saved.
    fn change(&mut self, change: impl FnOnce(&mut Settings)) {
        match Settings::update(&self.path, change) {
            Ok(settings) => {
                self.settings = settings;
                self.message = control::reload().err().map(|_| NOT_RUNNING.to_owned());
            }
            Err(error) => self.message = Some(format!("The settings were not saved: {error}")),
        }
    }

    fn source_row(&mut self, ui: &mut egui::Ui) {
        ui.label("Translate from");
        let (current, other) = (&self.settings.source, &self.settings.target);
        if let Some(source) = language_box(ui, "source", &self.sources, current, other) {
            self.change(|settings| settings.source = source);
        }
    }

    fn target_row(&mut self, ui: &mut egui::Ui) {
        ui.label("Translate to");
        let (current, other) = (&self.settings.target, &self.settings.source);
        if let Some(target) = language_box(ui, "target", &self.targets, current, other) {
            self.change(|settings| settings.target = target);
        }
    }

    fn size_row(&mut self, ui: &mut egui::Ui) {
        ui.label("Default text size");
        let slider = egui::Slider::new(&mut self.settings.text_size, TEXT_SIZES)
            .step_by(10.0)
            .suffix(" %");
        let response = ui.add(slider);
        // While dragging, wait for the final value.
        if response.drag_stopped() || (response.changed() && !response.dragged()) {
            let size = self.settings.text_size;
            self.change(|settings| settings.text_size = size);
        }
    }

    fn screens(&mut self, ui: &mut egui::Ui) {
        if self.settings.screens.is_empty() {
            ui.label("Ctrl + mouse wheel resizes a visible popup, for its screen only.");
            return;
        }
        ui.label("Sizes set with Ctrl + mouse wheel:");
        for (screen, size) in &self.settings.screens {
            ui.label(format!("    {screen}: {size} %"));
        }
        if ui.button("Use the default size on every screen").clicked() {
            self.change(|settings| settings.screens.clear());
        }
    }
}

/// Shows a list of languages and returns a new choice. `other` is left out:
/// translating a language to itself is useless.
fn language_box(
    ui: &mut egui::Ui,
    id: &str,
    languages: &[Language],
    current: &str,
    other: &str,
) -> Option<String> {
    let name = languages.iter().find(|(code, _)| *code == current);
    let mut chosen = None;
    egui::ComboBox::from_id_salt(id)
        .selected_text(name.map_or(current, |(_, name)| name))
        .show_ui(ui, |ui| {
            for (code, name) in languages.iter().filter(|(code, _)| *code != other) {
                if ui.selectable_label(*code == current, *name).clicked() {
                    chosen = Some((*code).to_owned());
                }
            }
        });
    chosen
}

impl eframe::App for SettingsWindow {
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        // A value being dragged is not saved yet: reading would reset it.
        let dragging = ui.input(|input| input.pointer.any_down());
        // The window can wake slightly early, so half of the time is enough.
        if self.read_at.elapsed() >= REFRESH / 2 && !dragging {
            self.read_at = Instant::now();
            // A damaged file is reported when something is changed.
            if let Ok(settings) = Settings::load(&self.path) {
                self.settings = settings;
            }
        }
        ui.ctx().request_repaint_after(REFRESH);
        let frame = egui::Frame::central_panel(ui.style()).inner_margin(20);
        egui::CentralPanel::default().frame(frame).show(ui, |ui| {
            let mut enabled = self.settings.enabled;
            let text = egui::RichText::new("Translate labels").strong();
            if ui.checkbox(&mut enabled, text).changed() {
                self.change(|settings| settings.enabled = enabled);
            }
            ui.label("Point at a label and double-tap Left Ctrl.");
            ui.separator();
            egui::Grid::new("settings")
                .num_columns(2)
                .spacing([24.0, 12.0])
                .show(ui, |ui| {
                    self.source_row(ui);
                    ui.end_row();
                    self.target_row(ui);
                    ui.end_row();
                    self.size_row(ui);
                    ui.end_row();
                });
            self.screens(ui);
            if let Some(message) = &self.message {
                ui.separator();
                ui.colored_label(ui.visuals().warn_fg_color, message);
            }
        });
    }
}
