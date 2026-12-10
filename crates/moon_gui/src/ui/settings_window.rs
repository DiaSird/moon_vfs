//! The settings window: look, window chrome and how games are launched.

use egui::{ComboBox, RichText, Slider, Ui};
use egui_glass::{Backdrop, PRESETS, Palette, Switch, WindowControls, palette, widgets};
use moon_deploy::link::LinkMode;

use crate::{
    app::{Action, App},
    settings::{BackendChoice, GuiSettings},
};

impl App {
    pub(super) fn settings_window(&mut self) {
        if !self.show_settings {
            return;
        }
        // Read the theme folder once per opening, not every frame.
        if self.theme_names.is_empty() {
            self.theme_names = PRESETS.iter().map(|s| (*s).to_owned()).collect();
            self.theme_names.extend(palette::user_themes(&self.home.themes_dir()));
        }
        let before = self.settings.clone();
        let mut open = true;
        egui::Window::new("Settings").collapsible(false).resizable(false).open(&mut open).show(&self.ctx, |ui| {
            look(ui, &mut self.settings, &self.theme_names);
            launch(ui, &mut self.settings);
        });
        if self.settings != before {
            self.actions.push(Action::SaveSettings);
        }
        if !open {
            self.show_settings = false;
            self.theme_names.clear();
        }
    }
}

fn look(ui: &mut Ui, s: &mut GuiSettings, themes: &[String]) {
    let p = Palette::get(ui.ctx());
    widgets::section_label(ui, "APPEARANCE");
    ComboBox::from_label("Theme").selected_text(s.theme.as_str()).show_ui(ui, |ui| {
        for name in themes {
            if ui.selectable_label(s.theme == *name, name.as_str()).clicked() {
                s.theme.clone_from(name);
            }
        }
    });
    ComboBox::from_label("Backdrop").selected_text(s.backdrop.label()).show_ui(ui, |ui| {
        for b in Backdrop::ALL {
            ui.selectable_value(&mut s.backdrop, b, b.label());
        }
    });
    ui.add(Slider::new(&mut s.glass_opacity, 0.0..=2.0).text("Glass opacity"));

    widgets::section_label(ui, "WINDOW");
    ui.add(Switch::new(&mut s.transparent, "Transparent window"));
    ui.add(Switch::new(&mut s.custom_title_bar, "Custom title bar"));
    let mut mac = s.window_controls == WindowControls::Mac;
    if ui.add(Switch::new(&mut mac, "Traffic-light buttons")).changed() {
        s.window_controls = if mac { WindowControls::Mac } else { WindowControls::Windows };
    }
    ui.label(RichText::new("Window changes apply after a restart.").size(11.5).color(p.text3));
}

fn launch(ui: &mut Ui, s: &mut GuiSettings) {
    widgets::section_label(ui, "LAUNCH");
    ComboBox::from_label("Backend").selected_text(backend_label(s.backend)).show_ui(ui, |ui| {
        for b in [BackendChoice::Auto, BackendChoice::Usvfs, BackendChoice::Link] {
            ui.selectable_value(&mut s.backend, b, backend_label(b));
        }
    });
    ComboBox::from_label("Link mode").selected_text(link_label(s.link_mode)).show_ui(ui, |ui| {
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
        if ui.add(egui_glass::Button::new("Browse…").small()).clicked()
            && let Some(file) = rfd::FileDialog::new().add_filter("DLL", &["dll"]).pick_file()
        {
            s.usvfs_dll = Some(file);
        }
        if s.usvfs_dll.is_some() && ui.add(egui_glass::Button::new("Reset").small().ghost()).clicked() {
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

const fn link_label(m: LinkMode) -> &'static str {
    match m {
        LinkMode::Hardlink => "Hard links",
        LinkMode::Symlink => "Symbolic links",
        LinkMode::Copy => "Copies",
    }
}
