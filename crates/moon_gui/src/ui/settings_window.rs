//! The settings window: look, window chrome and how games are launched.

use egui::{ComboBox, RichText, Slider, Ui};
use egui_glass::{Backdrop, PRESETS, Palette, Switch, WindowControls, palette, widgets};
use moon_deploy::link::LinkMode;
use moon_i18n::t;

use crate::{
    app::{Action, App},
    settings::{BackendChoice, GuiSettings},
    ui::paths_form::PathsForm,
};

/// The tabs, in MO2's order (its Plugins and Diagnostics tabs come later).
pub(crate) mod tab {
    pub(crate) const GENERAL: usize = 0;
    pub(crate) const THEME: usize = 1;
    pub(crate) const PATHS: usize = 2;
    pub(crate) const NEXUS: usize = 3;
    pub(crate) const WORKAROUNDS: usize = 4;
    pub(super) const TITLES: [&str; 5] = ["ui.general", "ui.theme", "ui.paths_tab", "ui.nexus_tab", "ui.workarounds"];
}

impl App {
    pub(crate) fn open_settings(&mut self, tab: usize) {
        self.show_settings = true;
        self.settings_tab = tab;
        // Read again from the instance: it may have changed since the window was last open.
        self.paths_form = None;
    }

    pub(super) fn settings_window(&mut self) {
        if !self.show_settings {
            return;
        }
        // Read the theme folder once per opening, not every frame.
        if self.theme_names.is_empty() {
            self.theme_names = PRESETS.iter().map(|s| (*s).to_owned()).collect();
            self.theme_names.extend(palette::user_themes(&self.home.themes_dir()));
            self.language_names = moon_i18n::languages(&self.home.root().join(crate::app::LOCALES_DIR));
        }
        let before = self.settings.clone();
        let mut open = true;
        let mut apply_paths = false;
        // A handle of its own: the tabs borrow `self` mutably.
        let ctx = self.ctx.clone();
        egui_glass::GlassWindow::new("settings", t("ui.settings")).size(600.0, 0.0).tall().scroll().show(
            &ctx,
            &mut open,
            |ui| {
                widgets::segmented(ui, "settings_tab", &mut self.settings_tab, &tab::TITLES.map(t), false);
                ui.add_space(8.0);
                match self.settings_tab {
                    tab::GENERAL => general(ui, &mut self.settings, &self.language_names),
                    tab::THEME => look(ui, &mut self.settings, &self.theme_names),
                    tab::PATHS => apply_paths = self.paths_tab(ui),
                    tab::NEXUS => self.nexus_tab(ui),
                    tab::WORKAROUNDS => launch(ui, &mut self.settings),
                    _ => {}
                }
            },
        );
        if self.settings != before {
            self.actions.push(Action::SaveSettings);
        }
        if apply_paths && let (Some(form), Some(session)) = (&self.paths_form, &self.session) {
            let mut config = session.instance.config.clone();
            form.apply(&mut config);
            self.actions.push(Action::SaveInstance(Box::new(config)));
            self.paths_first_run = false;
        }
        if !open {
            self.show_settings = false;
            self.theme_names.clear();
            self.paths_form = None;
            self.paths_first_run = false;
        }
    }

    /// MO2's Paths tab, for the open instance. Returns whether Apply was pressed.
    fn paths_tab(&mut self, ui: &mut Ui) -> bool {
        let p = Palette::get(ui.ctx());
        let Some(session) = &self.session else {
            ui.label(RichText::new(t("ui.open_an_instance_to_set_its_paths")).color(p.text3));
            return false;
        };
        if self.paths_first_run {
            ui.label(
                RichText::new(
                    "This instance has no data folders yet. Choose where mods, downloads and profiles go \
                     (any drive); they are created when first used.",
                )
                .color(p.accent),
            );
            ui.add_space(4.0);
        }
        let form = self.paths_form.get_or_insert_with(|| PathsForm::new(&session.instance.config));
        form.ui(ui, session.instance.dir());
        ui.add_space(8.0);
        let changed = {
            let mut config = session.instance.config.clone();
            form.apply(&mut config);
            config != session.instance.config
        };
        let (apply, revert) = ui
            .horizontal(|ui| {
                let apply = ui.add_enabled(changed, egui_glass::Button::new(t("ui.apply")).primary()).clicked();
                let revert = ui.add_enabled(changed, egui_glass::Button::new(t("ui.revert")).ghost()).clicked();
                ui.label(RichText::new(t("ui.applying_reopens_the_instance")).small().color(p.text3));
                (apply, revert)
            })
            .inner;
        if revert {
            self.paths_form = None;
        }
        apply
    }
}

fn look(ui: &mut Ui, s: &mut GuiSettings, themes: &[String]) {
    widgets::section_label(ui, t("ui.appearance"));
    ComboBox::from_label(t("ui.theme")).selected_text(s.theme.as_str()).show_ui(ui, |ui| {
        for name in themes {
            if ui.selectable_label(s.theme == *name, name.as_str()).clicked() {
                s.theme.clone_from(name);
            }
        }
    });
    ComboBox::from_label(t("ui.backdrop")).selected_text(s.backdrop.label()).show_ui(ui, |ui| {
        for b in Backdrop::ALL {
            ui.selectable_value(&mut s.backdrop, b, b.label());
        }
    });
    ui.add(Slider::new(&mut s.glass_opacity, 0.0..=2.0).text("Glass opacity"));
    ui.horizontal(|ui| {
        ui.label(moon_i18n::t("settings.size"));
        let titles = crate::settings::UI_SCALES.map(|(name, _)| name);
        let mut at = crate::settings::UI_SCALES.iter().position(|(_, v)| (*v - s.ui_scale).abs() < 0.01).unwrap_or(1);
        if widgets::segmented(ui, "ui_scale", &mut at, &titles, false).changed() {
            s.ui_scale = crate::settings::UI_SCALES[at].1;
        }
    });
}

fn general(ui: &mut Ui, s: &mut GuiSettings, languages: &[String]) {
    let p = Palette::get(ui.ctx());
    widgets::section_label(ui, t("ui.language"));
    let shown = if s.language == "system" { moon_i18n::t("settings.language_system") } else { s.language.as_str() };
    ComboBox::from_label(moon_i18n::t("settings.language")).selected_text(shown).show_ui(ui, |ui| {
        ui.selectable_value(&mut s.language, "system".to_owned(), moon_i18n::t("settings.language_system"));
        for lang in languages {
            ui.selectable_value(&mut s.language, lang.clone(), lang.as_str());
        }
    });
    ui.label(RichText::new(t("ui.more_languages_copy_locales_en_json_of_the_sourc")).size(11.5).color(p.text3));
    widgets::section_label(ui, t("ui.window"));
    ui.add(Switch::new(&mut s.transparent, t("ui.transparent_window")));
    ui.add(Switch::new(&mut s.custom_title_bar, t("ui.custom_title_bar")));
    let mut mac = s.window_controls == WindowControls::Mac;
    if ui.add(Switch::new(&mut mac, t("ui.traffic_light_buttons"))).changed() {
        s.window_controls = if mac { WindowControls::Mac } else { WindowControls::Windows };
    }
    ui.label(RichText::new(t("ui.window_changes_apply_after_a_restart")).size(11.5).color(p.text3));
}

fn launch(ui: &mut Ui, s: &mut GuiSettings) {
    widgets::section_label(ui, t("ui.launch"));
    ComboBox::from_label(t("ui.backend")).selected_text(backend_label(s.backend)).show_ui(ui, |ui| {
        for b in [BackendChoice::Auto, BackendChoice::Usvfs, BackendChoice::Link] {
            ui.selectable_value(&mut s.backend, b, backend_label(b));
        }
    });
    ComboBox::from_label(t("ui.link_mode")).selected_text(link_label(s.link_mode)).show_ui(ui, |ui| {
        for m in [LinkMode::Hardlink, LinkMode::Symlink, LinkMode::Copy] {
            ui.selectable_value(&mut s.link_mode, m, link_label(m));
        }
    });
    ui.horizontal(|ui| {
        let text = s
            .usvfs_dll
            .as_ref()
            .map_or_else(|| "usvfs_x64.dll next to the program".to_owned(), |p| p.display().to_string());
        ui.label(text);
        if ui.add(egui_glass::Button::new(t("ui.browse")).small()).clicked()
            && let Some(file) = rfd::FileDialog::new().add_filter("DLL", &["dll"]).pick_file()
        {
            s.usvfs_dll = Some(file);
        }
        if s.usvfs_dll.is_some() && ui.add(egui_glass::Button::new(t("ui.reset")).small().ghost()).clicked() {
            s.usvfs_dll = None;
        }
    });
}

const fn backend_label(b: BackendChoice) -> &'static str {
    match b {
        BackendChoice::Auto => "Automatic",
        BackendChoice::Usvfs => "usvfs (hooks)",
        BackendChoice::Link => "Links (deploy)",
    }
}

fn link_label(m: LinkMode) -> &'static str {
    match m {
        LinkMode::Hardlink => t("ui.hard_links"),
        LinkMode::Symlink => t("ui.symbolic_links"),
        LinkMode::Copy => "Copies",
    }
}
