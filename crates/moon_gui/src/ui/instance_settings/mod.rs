//! Instance settings, as MO2's settings for the open instance: where its data lives (Paths)
//! and the programs it starts (Executables).
//!
//! The window edits a copy; Save hands it to the app, which stores it and reopens the
//! instance when a path changed (the mods must be rescanned from the new place).

mod executables;

use egui::RichText;
use egui_glass::{Button, Palette, widgets};
use moon_core::{InstanceConfig, instance::Executable};

use crate::{
    app::{Action, App},
    ui::paths_form::PathsForm,
};

pub(crate) const PATHS: usize = 0;
pub(crate) const EXECUTABLES: usize = 1;

#[derive(Debug)]
pub(crate) struct InstanceSettings {
    tab: usize,
    form: PathsForm,
    exes: Vec<Executable>,
    selected: usize,
    /// Opened because the instance has no data yet: explain why.
    first_run: bool,
    /// Mod names for "create files in mod", read when the window opens.
    mods: Vec<String>,
}

impl InstanceSettings {
    pub(crate) fn new(session: &moon_core::Session, tab: usize, first_run: bool) -> Self {
        let config = &session.instance.config;
        Self {
            tab,
            form: PathsForm::new(config),
            exes: config.executables.clone(),
            selected: 0,
            first_run,
            mods: session
                .mods()
                .entries()
                .iter()
                .filter(|e| e.kind == moon_core::ModKind::Regular)
                .map(|e| e.name.to_string())
                .collect(),
        }
    }

    /// Select the program at `index` of the executables (to edit the one picked in the run list).
    pub(crate) fn select(mut self, index: usize) -> Self {
        self.selected = index;
        self
    }
}

impl App {
    pub(super) fn instance_settings_window(&mut self) {
        let Some(mut state) = self.instance_settings.take() else { return };
        let Some(session) = &self.session else { return };
        let p = Palette::get(&self.ctx);
        let mut open = true;
        let (mut save, mut cancel) = (false, false);
        let instance = &session.instance;
        egui::Window::new(format!("Instance settings · {}", instance.name()))
            .collapsible(false)
            .resizable(true)
            .default_width(640.0)
            .open(&mut open)
            .show(&self.ctx, |ui| {
                if state.first_run {
                    ui.label(
                        RichText::new("This instance has no data folders yet. Choose where mods, downloads and profiles go (any drive); they are created when first used.")
                            .color(p.accent),
                    );
                    ui.add_space(4.0);
                }
                widgets::segmented(ui, "instance_tab", &mut state.tab, &["Paths", "Executables"], false);
                ui.add_space(6.0);
                match state.tab {
                    PATHS => state.form.ui(ui, instance.dir()),
                    _ => {
                        let expand = |t: &str| instance.expand(t);
                        let mut env = executables::Env {
                            ctx: &self.ctx,
                            icons: &mut self.exe_icons,
                            expand: &expand,
                            game_dir: &instance.config.game_dir,
                            mods: &state.mods,
                        };
                        executables::ui(ui, &mut state.exes, &mut state.selected, &mut env);
                    }
                }
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    save = ui.add(Button::new("Save").primary()).clicked();
                    cancel = ui.add(Button::new("Cancel").ghost()).clicked();
                });
            });
        if save {
            let mut config: InstanceConfig = instance.config.clone();
            state.form.apply(&mut config);
            config.executables = std::mem::take(&mut state.exes);
            self.actions.push(Action::SaveInstance(Box::new(config)));
            return;
        }
        if open && !cancel {
            self.instance_settings = Some(state);
        }
    }
}
