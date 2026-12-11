//! Settings › General › Data: where the home is (beside the program or in the user's data
//! folder, moved between them at the next start), and the store as JSON (export, import).

use egui::{RichText, Ui};
use egui_glass::{Button, Palette, widgets};
use moon_core::home_mode::{self, HomeMode};
use moon_i18n::{k, t, tf};

use crate::app::{App, Manage};

impl App {
    pub(super) fn data_section(&mut self, ui: &mut Ui) {
        let p = Palette::get(ui.ctx());
        widgets::section_label(ui, t(k::settings::DATA_HEADING));
        let root = self.home.root().to_path_buf();
        ui.add(egui::Label::new(RichText::new(root.display().to_string()).monospace().size(11.5)).truncate())
            .on_hover_text(root.display().to_string());
        if std::env::var_os(moon_core::home::HOME_ENV).is_some() {
            ui.label(RichText::new(t(k::settings::DATA_FROM_ENV)).size(11.5).color(p.text3));
        } else {
            self.data_mode(ui, &p);
        }
        ui.horizontal(|ui| {
            if ui.add(Button::new(t(k::settings::EXPORT_DATA)).small()).clicked() {
                self.export_store();
            }
            if ui.add(Button::new(t(k::settings::IMPORT_DATA)).small()).clicked()
                && let Some(path) = rfd::FileDialog::new().add_filter("JSON", &["json"]).pick_file()
            {
                self.dialog = Some(crate::ui::dialogs::Dialog::Confirm {
                    title: t(k::settings::IMPORT_DATA),
                    message: tf(k::settings::IMPORT_DATA_CONFIRM, &[("path", &path.display().to_string())]),
                    then: Manage::ImportStore(path),
                });
            }
        });
        ui.label(RichText::new(t(k::settings::DATA_JSON_HINT)).size(11.5).color(p.text3));
    }

    /// Portable or the user's folder; a change is a move at the next start.
    fn data_mode(&mut self, ui: &mut Ui, p: &Palette) {
        let current = home_mode::mode();
        let pending = *self.home_move.get_or_insert_with(home_mode::pending_move);
        let mut chosen = pending.unwrap_or(current);
        for (mode, label) in
            [(HomeMode::Portable, k::settings::DATA_PORTABLE), (HomeMode::User, k::settings::DATA_USER)]
        {
            let path = home_mode::dir_of(mode).map(|d| d.display().to_string()).unwrap_or_default();
            ui.radio_value(&mut chosen, mode, t(label)).on_hover_text(path);
        }
        if chosen != pending.unwrap_or(current) {
            let result = if chosen == current {
                home_mode::cancel_move(current)
            } else {
                home_mode::request_move(self.home.root(), chosen)
            };
            match result {
                Ok(()) => self.home_move = Some((chosen != current).then_some(chosen)),
                Err(e) => self.error(e.to_string()),
            }
        }
        if let Some(Some(to)) = self.home_move {
            let dest = home_mode::dir_of(to).map(|d| d.display().to_string()).unwrap_or_default();
            ui.label(RichText::new(tf(k::settings::DATA_MOVES, &[("path", &dest)])).size(11.5).color(p.warn));
        }
    }

    fn export_store(&mut self) {
        let Some(path) =
            rfd::FileDialog::new().add_filter("JSON", &["json"]).set_file_name("moon_vfs-data.json").save_file()
        else {
            return;
        };
        match self
            .home
            .store()
            .export_json()
            .map_err(|e| e.to_string())
            .and_then(|json| std::fs::write(&path, json).map_err(|e| format!("{}: {e}", path.display())))
        {
            Ok(()) => self.info(tf(k::status::EXPORTED_TO, &[("path", &path.display().to_string())])),
            Err(e) => self.error(e),
        }
    }
}
