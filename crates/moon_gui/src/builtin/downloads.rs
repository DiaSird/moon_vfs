//! The Downloads tab: archives in the instance's downloads directory, installable with one
//! click (MO2's downloads tab, without the Nexus part).
//!
//! The directory is listed when the tab is first shown, after an install, and on Refresh,
//! never every frame.

use std::path::{Path, PathBuf};

use egui::{RichText, ScrollArea, Ui};
use egui_glass::{Button, Palette};
use moon_plugin::{Panel, PanelCtx, Request};
use rustc_hash::FxHashSet;

const ROW: f32 = 24.0;

#[derive(Debug)]
struct Download {
    path: PathBuf,
    name: String,
    size: u64,
    installed: bool,
}

#[derive(Debug, Default)]
pub(super) struct DownloadsPanel {
    /// What the list was read for: directory and session generation.
    key: Option<(PathBuf, u64)>,
    list: Vec<Download>,
    filter: String,
}

impl DownloadsPanel {
    fn refresh(&mut self, dir: &Path, ctx: &PanelCtx<'_>) {
        let session = ctx.session;
        // Archives already installed: by the `installationFile` of each mod's meta.ini.
        let installed: FxHashSet<String> = session
            .mods()
            .entries()
            .iter()
            .filter_map(|e| session.meta(e.id))
            .map(|m| m.installation_file.to_lowercase())
            .filter(|f| !f.is_empty())
            .collect();
        self.list = std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| moon_archive::is_archive(p))
            .map(|path| {
                let name = path.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned());
                Download {
                    size: path.metadata().map_or(0, |m| m.len()),
                    installed: installed.contains(&name.to_lowercase()),
                    name,
                    path,
                }
            })
            .collect();
        self.list.sort_by_cached_key(|d| d.name.to_lowercase());
        self.key = Some((dir.to_path_buf(), ctx.generation));
    }
}

impl Panel for DownloadsPanel {
    fn id(&self) -> &'static str {
        "downloads"
    }

    fn title(&self) -> &str {
        "Downloads"
    }

    fn ui(&mut self, ui: &mut Ui, ctx: &mut PanelCtx<'_>) {
        let p = Palette::get(ui.ctx());
        let dir = ctx.session.instance.downloads_dir();
        let mut refresh = self.key.as_ref().is_none_or(|(d, g)| *d != dir || *g != ctx.generation);
        ui.horizontal(|ui| {
            refresh |= ui
                .add(
                    Button::new("Refresh")
                        .icon(crate::ui::icons::Icon::Refresh.image(), egui::vec2(14.0, 14.0))
                        .small(),
                )
                .clicked();
            if ui.add(Button::new("Open folder").small().ghost()).clicked() {
                ctx.requests.push(Request::OpenPath(dir.clone()));
            }
            if ui.add(Button::new("Install from file…").small()).clicked()
                && let Some(file) =
                    rfd::FileDialog::new().add_filter("Archives", &["zip", "7z", "rar"]).set_directory(&dir).pick_file()
            {
                ctx.requests.push(Request::Install(file));
            }
        });
        if refresh {
            self.refresh(&dir, ctx);
        }
        ui.add(egui::TextEdit::singleline(&mut self.filter).hint_text("Filter").desired_width(f32::INFINITY));
        if self.list.is_empty() {
            ui.label(RichText::new(format!("No archives in {}", dir.display())).color(p.text3));
            return;
        }
        let needle = self.filter.to_lowercase();
        let shown: Vec<&Download> =
            self.list.iter().filter(|d| needle.is_empty() || d.name.to_lowercase().contains(&needle)).collect();
        ScrollArea::vertical().auto_shrink(false).show_rows(ui, ROW, shown.len(), |ui, range| {
            for d in &shown[range] {
                ui.horizontal(|ui| {
                    ui.set_height(ROW);
                    let label = if d.installed { "Reinstall" } else { "Install" };
                    let button =
                        if d.installed { Button::new(label).small().ghost() } else { Button::new(label).small() };
                    if ui.add(button).clicked() {
                        ctx.requests.push(Request::Install(d.path.clone()));
                    }
                    let color = if d.installed { p.text3 } else { p.text };
                    ui.label(RichText::new(format!("{:.1} MB", d.size as f64 / 1_048_576.0)).small().color(p.text3));
                    ui.add(egui::Label::new(RichText::new(&d.name).color(color)).truncate());
                });
            }
        });
    }
}
