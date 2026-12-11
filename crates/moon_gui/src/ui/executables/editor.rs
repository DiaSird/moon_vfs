//! The Executables tab: MO2's "Modify Executables" dialog. A list of programs on the left
//! (add, remove, reorder), the selected program's settings on the right.

use std::path::{Path, PathBuf};

use egui::{ComboBox, RichText, ScrollArea, Ui};
use egui_glass::{Button, Palette, Switch, widgets};
use moon_core::instance::{Executable, config::GAME_DIR};
use moon_i18n::{k, t, tf};

use crate::ui::{
    exe_icons::{self, ExeIcons},
    icons::{self, Icon},
};

/// What the tab needs from the open instance.
pub(super) struct Env<'a> {
    pub(super) ctx: &'a egui::Context,
    pub(super) icons: &'a mut ExeIcons,
    /// Expands a path template of the instance.
    pub(super) expand: &'a dyn Fn(&str) -> PathBuf,
    pub(super) game_dir: &'a Path,
    /// Mod names, for "create files in mod".
    pub(super) mods: &'a [String],
}

pub(super) fn ui(ui: &mut Ui, exes: &mut Vec<Executable>, selected: &mut usize, env: &mut Env<'_>) {
    let p = Palette::get(ui.ctx());
    ui.horizontal_top(|ui| {
        // --- list --------------------------------------------------------------------------
        ui.vertical(|ui| {
            ui.set_width(200.0);
            ScrollArea::vertical().id_salt("exe_list").max_height(300.0).auto_shrink([false, true]).show(ui, |ui| {
                for (i, exe) in exes.iter().enumerate() {
                    let icon = env.icons.get(env.ctx, &(env.expand)(&exe.binary));
                    ui.horizontal(|ui| {
                        let image = exe_icons::image(icon.as_ref(), 16.0).unwrap_or_else(|| Icon::Program.image());
                        ui.add(image.fit_to_exact_size(egui::vec2(16.0, 16.0)));
                        let title =
                            if exe.hidden { RichText::new(&exe.title).color(p.text3) } else { (&exe.title).into() };
                        if ui.selectable_label(*selected == i, title).clicked() {
                            *selected = i;
                        }
                    });
                }
            });
            ui.horizontal(|ui| {
                if ui
                    .add(Button::new(t(k::executables::ADD)).small())
                    .on_hover_text(t(k::executables::ADD_A_PROGRAM_FILE))
                    .clicked()
                    && let Some(file) = rfd::FileDialog::new().set_directory(env.game_dir).pick_file()
                {
                    let title = file.file_stem().map_or_else(String::new, |s| s.to_string_lossy().into_owned());
                    exes.push(Executable { title, binary: template(&file, env.game_dir), ..Executable::default() });
                    *selected = exes.len() - 1;
                }
                let has = *selected < exes.len();
                if ui.add_enabled(has, Button::new(t(k::executables::REMOVE)).small().ghost()).clicked() {
                    exes.remove(*selected);
                    *selected = selected.saturating_sub(1);
                }
                if ui.add_enabled(has && *selected > 0, icons::small(Icon::Up)).clicked() {
                    exes.swap(*selected, *selected - 1);
                    *selected -= 1;
                }
                if ui.add_enabled(*selected + 1 < exes.len(), icons::small(Icon::Down)).clicked() {
                    exes.swap(*selected, *selected + 1);
                    *selected += 1;
                }
            });
        });
        ui.separator();

        // --- details -----------------------------------------------------------------------
        ui.vertical(|ui| {
            let Some(exe) = exes.get_mut(*selected) else {
                ui.label(RichText::new(t(k::executables::NO_PROGRAM_ADD_ONE_WITH_ADD)).color(p.text3));
                return;
            };
            // Field widths are minimums, not desired widths: a grid's middle column keeps the
            // width of its first (narrow) sizing pass, and a desired width never grows it.
            egui::Grid::new("exe_fields").num_columns(3).spacing([8.0, 4.0]).show(ui, |ui| {
                ui.label(t(k::executables::TITLE));
                ui.add(egui::TextEdit::singleline(&mut exe.title).min_size(egui::vec2(300.0, 0.0)));
                ui.end_row();
                path_row(ui, t(k::executables::BINARY), &mut exe.binary, env, false);
                path_row(ui, t(k::executables::START_IN), &mut exe.working_dir, env, true);
                ui.label(t(k::executables::ARGUMENTS));
                ui.add(egui::TextEdit::singleline(&mut exe.arguments).min_size(egui::vec2(300.0, 0.0)));
                ui.end_row();
                ui.label(t(k::executables::STEAM_APP_ID));
                ui.add(
                    egui::TextEdit::singleline(&mut exe.steam_app_id)
                        .hint_text(t(k::executables::GAME_DEFAULT))
                        .min_size(egui::vec2(120.0, 0.0)),
                );
                ui.end_row();
            });
            let resolved = (env.expand)(&exe.binary);
            if !exe.binary.is_empty() && !resolved.is_file() {
                ui.colored_label(p.warn, tf(k::executables::NOT_FOUND, &[("path", &resolved.display().to_string())]));
            }

            widgets::section_label(ui, t(k::common::OPTIONS));
            // Switched on before a mod is picked: remembered here, or the switch would read
            // the still empty mod name and turn itself off again the next frame.
            let pending = ui.scope_id().with(("output_mod_on", *selected));
            let mut to_mod = !exe.output_mod.is_empty() || ui.data(|d| d.get_temp(pending).unwrap_or(false));
            ui.horizontal(|ui| {
                if ui
                    .add(Switch::new(&mut to_mod, t(k::executables::CREATE_FILES_IN_MOD_INSTEAD_OF_OVERWRITE)))
                    .changed()
                {
                    ui.data_mut(|d| d.insert_temp(pending, to_mod));
                    if !to_mod {
                        exe.output_mod.clear();
                    }
                }
                if to_mod {
                    let shown = if exe.output_mod.is_empty() {
                        t(k::executables::CHOOSE_A_MOD)
                    } else {
                        exe.output_mod.as_str()
                    };
                    ComboBox::from_id_salt("output_mod").selected_text(shown).width(180.0).show_ui(ui, |ui| {
                        for name in env.mods {
                            if ui.selectable_label(exe.output_mod == *name, name.as_str()).clicked() {
                                exe.output_mod.clone_from(name);
                            }
                        }
                    });
                }
            });
            ui.add(Switch::new(&mut exe.toolbar, t(k::executables::SHOW_IN_THE_TOOL_BAR)));
            ui.add(Switch::new(&mut exe.hidden, t(k::executables::HIDE_FROM_THE_RUN_LIST)));
        });
    });
}

/// A path template field with a Browse button (file or folder).
fn path_row(ui: &mut Ui, label: &str, value: &mut String, env: &Env<'_>, folder: bool) {
    ui.label(label);
    let hint = if folder { t(k::executables::PROGRAMS_FOLDER) } else { "%GAME_DIR%/game.exe" };
    ui.add(egui::TextEdit::singleline(value).hint_text(hint).min_size(egui::vec2(300.0, 0.0)));
    if ui.add(Button::new(t(k::common::BROWSE)).small()).clicked() {
        let dialog = rfd::FileDialog::new().set_directory(env.game_dir);
        let picked = if folder { dialog.pick_folder() } else { dialog.pick_file() };
        if let Some(path) = picked {
            *value = template(&path, env.game_dir);
        }
    }
    ui.end_row();
}

/// `path` relative to the game as `%GAME_DIR%/...`, so moving the game keeps it working.
fn template(path: &Path, game_dir: &Path) -> String {
    match path.strip_prefix(game_dir) {
        Ok(rest) => format!("{GAME_DIR}/{}", rest.to_string_lossy().replace('\\', "/")),
        Err(_) => path.display().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn programs_in_the_game_folder_become_templates() {
        let game = Path::new("/games/skyrim");
        assert_eq!(template(Path::new("/games/skyrim/skse64_loader.exe"), game), "%GAME_DIR%/skse64_loader.exe");
        assert_eq!(template(Path::new("/tools/xedit.exe"), game), Path::new("/tools/xedit.exe").display().to_string());
    }
}
