//! The Saves tab (MO2's saves tab): the game's save files, newest first, with the character,
//! level and location read from the save header (Skyrim, Fallout 4) and the screenshot on
//! hover.
//!
//! The list is read when the tab opens, the instance changes or Refresh is pressed; only
//! the header's first bytes are read per file, and a screenshot only for the hovered row.

use std::{
    path::{Path, PathBuf},
    time::SystemTime,
};

use egui::{Align2, FontId, Rangef, RichText, ScrollArea, Sense, TextureHandle, Ui, vec2};
use egui_glass::{
    Button, MenuItem, Palette,
    widgets::{Column, SortBy, Width, list_header},
};
use moon_i18n::t;
use moon_plugin::{Panel, PanelCtx, Request};

const ROW: f32 = 34.0;
/// Header columns.
const CHARACTER: usize = 0;
const LEVEL: usize = 1;
const DATE: usize = 2;

#[derive(Debug)]
struct Save {
    path: PathBuf,
    /// File name without the extension.
    name: String,
    /// Seconds since the Unix epoch of the last write.
    modified: u64,
    /// `None` for games whose saves are not understood: the file name is shown.
    header: Option<bethesda_save::SaveHeader>,
}

#[derive(Default)]
pub(super) struct SavesPanel {
    /// The folder the list was read from.
    dir: Option<PathBuf>,
    saves: Vec<Save>,
    filter: String,
    /// `None` until first shown: newest first.
    sort: Option<SortBy>,
    /// The screenshot of the last hovered save.
    shot: Option<(PathBuf, Option<TextureHandle>)>,
}

impl std::fmt::Debug for SavesPanel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SavesPanel").field("dir", &self.dir).field("saves", &self.saves.len()).finish_non_exhaustive()
    }
}

/// The saves in `dir` with extension `ext` (any file when empty), newest first.
fn read_saves(dir: &Path, ext: &str) -> Vec<Save> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut saves: Vec<Save> = entries
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_ok_and(|t| t.is_file()))
        .map(|e| e.path())
        .filter(|p| ext.is_empty() || p.extension().is_some_and(|x| x.eq_ignore_ascii_case(ext)))
        .map(|path| {
            let modified = std::fs::metadata(&path)
                .and_then(|m| m.modified())
                .ok()
                .and_then(|t| t.duration_since(SystemTime::UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_secs());
            let name = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            let header = bethesda_save::read_file(&path, false).ok();
            Save { path, name, modified, header }
        })
        .collect();
    saves.sort_by_key(|s| std::cmp::Reverse(s.modified));
    saves
}

impl SavesPanel {
    fn screenshot(&mut self, ui: &Ui, path: &Path) -> Option<TextureHandle> {
        if self.shot.as_ref().is_none_or(|(p, _)| p != path) {
            let texture = bethesda_save::read_file(path, true).ok().and_then(|h| h.screenshot).map(|s| {
                let size = [s.width as usize, s.height as usize];
                let image = egui::ColorImage::from_rgba_unmultiplied(size, &s.rgba);
                ui.ctx().load_texture("save_shot", image, egui::TextureOptions::LINEAR)
            });
            self.shot = Some((path.to_path_buf(), texture));
        }
        self.shot.as_ref().and_then(|(_, t)| t.clone())
    }

    fn row(&mut self, ui: &mut Ui, at: usize, ctx: &mut PanelCtx<'_>, cols: &[Rangef], p: &Palette) {
        let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
        if response.hovered() {
            ui.painter().rect_filled(rect, 5.0, p.fill2);
        }
        let save = &self.saves[at];
        let (title, sub) = match &save.header {
            Some(h) => (h.player.clone(), format!("{} · {}", h.location, save.name)),
            None => (save.name.clone(), String::new()),
        };
        let painter = ui.painter_at(rect.with_max_x(cols[CHARACTER].max));
        let left = cols[CHARACTER].min;
        painter.text(
            egui::pos2(left, rect.top() + 10.0),
            Align2::LEFT_CENTER,
            title,
            FontId::proportional(13.0),
            p.text,
        );
        painter.text(
            egui::pos2(left, rect.top() + 25.0),
            Align2::LEFT_CENTER,
            sub,
            FontId::proportional(11.0),
            p.text3,
        );
        let painter = ui.painter();
        if let Some(h) = &save.header {
            let at = egui::pos2(cols[LEVEL].max, rect.center().y);
            painter.text(at, Align2::RIGHT_CENTER, h.level.to_string(), FontId::proportional(12.0), p.text2);
        }
        painter.text(
            egui::pos2(cols[DATE].max, rect.center().y),
            Align2::RIGHT_CENTER,
            moon_core::utc_label(save.modified),
            FontId::proportional(11.0),
            p.text3,
        );
        let path = save.path.clone();
        if response.hovered()
            && save.header.is_some()
            && let Some(texture) = self.screenshot(ui, &path)
        {
            response.clone().on_hover_ui_at_pointer(|ui| {
                let size = texture.resolution_vec2();
                let scale = (320.0 / size.x).min(1.0);
                ui.image((texture.id(), size * scale));
            });
        }
        response.context_menu(|ui| {
            if ui.add(MenuItem::new(t("tree.reveal"))).clicked() {
                ctx.requests.push(Request::Reveal(path.clone()));
                ui.close();
            }
            ui.separator();
            if ui.add(MenuItem::new(t("saves.delete")).danger()).clicked() {
                ctx.requests.push(Request::Trash(vec![path.clone()]));
                self.dir = None; // read the folder again
                ui.close();
            }
        });
    }
}

impl Panel for SavesPanel {
    fn id(&self) -> &'static str {
        "saves"
    }

    fn title(&self) -> &str {
        t("saves.title")
    }

    fn applies(&self, session: &moon_core::Session) -> bool {
        !session.instance.game.saves_dir.is_empty()
    }

    fn ui(&mut self, ui: &mut Ui, ctx: &mut PanelCtx<'_>) {
        let p = Palette::get(ui.ctx());
        let Some(dir) = ctx.session.instance.saves_dir() else {
            ui.label(RichText::new(t("saves.unknown_dir")).color(p.text3));
            return;
        };
        let mut refresh = self.dir.as_ref() != Some(&dir);
        ui.horizontal(|ui| {
            let icon = crate::ui::icons::Icon::Refresh.image();
            refresh |= ui.add(Button::new(t("saves.refresh")).icon(icon, vec2(14.0, 14.0)).small()).clicked();
            if ui.add(Button::new(t("tree.open_folder")).small().ghost()).clicked() {
                ctx.requests.push(Request::OpenPath(dir.clone()));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(moon_i18n::tf("saves.count", &[("n", &self.saves.len().to_string())])).small());
            });
        });
        if refresh {
            self.saves = read_saves(&dir, &ctx.session.instance.game.save_ext);
            self.dir = Some(dir.clone());
        }
        egui_glass::widgets::search_field(ui, &mut self.filter, t("saves.filter"), ui.available_width());
        if self.saves.is_empty() {
            ui.label(RichText::new(moon_i18n::tf("saves.none", &[("dir", &dir.display().to_string())])).color(p.text3));
            return;
        }
        let needle = self.filter.trim().to_lowercase();
        let mut shown: Vec<usize> = (0..self.saves.len())
            .filter(|&i| {
                let s = &self.saves[i];
                needle.is_empty()
                    || s.name.to_lowercase().contains(&needle)
                    || s.header.as_ref().is_some_and(|h| {
                        h.player.to_lowercase().contains(&needle) || h.location.to_lowercase().contains(&needle)
                    })
            })
            .collect();
        let mut sort = self.sort.unwrap_or(SortBy::new(DATE, true));
        let columns = [
            Column::new(t("saves.character"), Width::Fill),
            Column::new(t("saves.level"), Width::Fixed(40.0)),
            Column::new(t("saves.date"), Width::Fixed(150.0)),
        ];
        let (cols, _) = list_header(ui, &columns, &mut sort);
        self.sort = Some(sort);
        let saves = &self.saves;
        let player = |i: usize| {
            saves[i].header.as_ref().map_or_else(|| saves[i].name.to_lowercase(), |h| h.player.to_lowercase())
        };
        match sort.column {
            CHARACTER => shown.sort_by_cached_key(|&i| player(i)),
            LEVEL => shown.sort_by_key(|&i| saves[i].header.as_ref().map_or(0, |h| h.level)),
            _ => shown.sort_by_key(|&i| saves[i].modified),
        }
        if sort.descending {
            shown.reverse();
        }
        ui.spacing_mut().item_spacing.y = 0.0;
        ScrollArea::vertical().auto_shrink(false).show_rows(ui, ROW, shown.len(), |ui, range| {
            for &at in &shown[range] {
                self.row(ui, at, ctx, &cols, &p);
            }
        });
    }
}
