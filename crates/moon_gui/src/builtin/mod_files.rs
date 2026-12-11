//! The Files tab: every file of the selected mod with its conflict state, the mods on the
//! other side, and the per-path menu of the mod information window (open, reveal, hide,
//! unhide, open the winning copy, go to the winner). Replaces separate "conflicts" and
//! "files" tabs: both answered the same question, which file of this mod is used.
//!
//! The list is computed when the selection or the session changes, not per frame.

use std::{path::PathBuf, sync::Arc};

use egui::{Align2, Rect, RichText, ScrollArea, Sense, TextStyle, Ui, pos2, vec2};
use egui_glass::{
    MenuItem, Palette,
    widgets::{Column, SortBy, Width, list_header},
};
use moon_core::{ModId, Session};
use moon_i18n::t;
use moon_plugin::{Panel, PanelCtx, Request};

const ROW: f32 = 20.0;
const PATH: usize = 0;
const STATE: usize = 1;
const OTHERS: usize = 2;

/// A file's part in the overlay, in the order "most interesting first".
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum State {
    Loses,
    Wins,
    Unique,
    /// Renamed to `.mohidden`: not in the game.
    Hidden,
    /// The mod is disabled: no part in the overlay.
    Inactive,
}

impl State {
    const fn label(self) -> &'static str {
        match self {
            Self::Loses => "Overwritten",
            Self::Wins => "Overwrites",
            Self::Unique => "",
            Self::Hidden => "Hidden",
            Self::Inactive => "Inactive",
        }
    }
}

#[derive(Debug)]
struct Line {
    path: Arc<str>,
    state: State,
    /// The mods on the other side (the winner for a lost file); `None` is the overwrite dir.
    others: Vec<Option<ModId>>,
    /// Joined names of `others`, for painting and sorting.
    names: String,
}

#[derive(Debug, Default)]
pub(super) struct ModFilesPanel {
    /// The mod and generation the lines are for.
    key: Option<(ModId, u64)>,
    lines: Vec<Line>,
    filter: String,
    sort: SortBy,
}

fn name_of(session: &Session, id: Option<ModId>) -> &str {
    id.and_then(|id| session.mods().get(id)).map_or("Overwrite", |e| e.name.as_str())
}

fn dir_of(session: &Session, id: Option<ModId>) -> PathBuf {
    match id.and_then(|id| session.mods().get(id)) {
        Some(entry) => session.mod_dir(&entry.dir_name()),
        None => session.instance.overwrite_dir(),
    }
}

impl ModFilesPanel {
    fn read(&mut self, session: &Session, id: ModId) {
        let line = |path: Arc<str>, state, others: Vec<Option<ModId>>| {
            let names = others.iter().map(|o| name_of(session, *o)).collect::<Vec<_>>().join(", ");
            Line { path, state, others, names }
        };
        let c = session.file_conflicts(id);
        let mut lines: Vec<Line> = Vec::new();
        if session.layer_of(id).is_some() {
            lines.extend(c.winning.into_iter().map(|(p, losers)| line(p, State::Wins, losers)));
            lines.extend(c.losing.into_iter().map(|(p, winner)| line(p, State::Loses, vec![winner])));
            lines.extend(c.unique.into_iter().map(|p| line(p, State::Unique, Vec::new())));
        } else if let Some(files) = session.files(id) {
            lines.extend(files.as_slice().iter().map(|f| line(Arc::clone(&f.rel), State::Inactive, Vec::new())));
        }
        if let Some(files) = session.files(id) {
            lines.extend(files.hidden().iter().map(|h| line(Arc::clone(h), State::Hidden, Vec::new())));
        }
        self.lines = lines;
        self.sort_lines();
    }

    fn sort_lines(&mut self) {
        match self.sort.column {
            STATE => self.lines.sort_by(|a, b| a.state.cmp(&b.state).then_with(|| a.path.cmp(&b.path))),
            OTHERS => self.lines.sort_by_cached_key(|l| (l.names.to_lowercase(), l.path.to_lowercase())),
            _ => self.lines.sort_by_cached_key(|l| l.path.to_lowercase()),
        }
        if self.sort.descending {
            self.lines.reverse();
        }
    }

    fn summary(ui: &mut Ui, session: &Session, id: ModId, p: &Palette) {
        let Some(c) = session.conflicts(id) else { return };
        let name = |layer: &u32| name_of(session, session.mod_of_layer(*layer));
        ui.label(
            RichText::new(format!("{} files · overwrites {} · overwritten {}", c.files, c.overwrites, c.overwritten))
                .small(),
        );
        for (title, layers, color) in [("Wins over", &c.wins_over, p.ok), ("Loses to", &c.loses_to, p.danger)] {
            if layers.is_empty() {
                continue;
            }
            let names: Vec<&str> = layers.iter().map(name).collect();
            let text = format!("{title}: {}", names.join(", "));
            ui.add(egui::Label::new(RichText::new(text).small().color(color)).truncate());
        }
    }
}

/// The per-path menu, as in the mod information window.
fn path_menu(ui: &mut Ui, ctx: &mut PanelCtx<'_>, id: ModId, line: &Line) {
    let session = ctx.session;
    let mine = moon_overlay::path::join(&dir_of(session, Some(id)), &line.path);
    let mut item = |ui: &mut Ui, label: &str, request: Request| {
        if ui.add(MenuItem::new(label)).clicked() {
            ctx.requests.push(request);
            ui.close();
        }
    };
    item(ui, t("tree.open"), Request::OpenPath(mine.clone()));
    item(ui, t("tree.reveal"), Request::Reveal(mine.clone()));
    let files = vec![line.path.to_string()];
    if line.state == State::Hidden {
        item(ui, t("tree.unhide"), Request::UnhideFiles(id, files));
    } else {
        item(ui, t("tree.hide"), Request::HideFiles(id, files));
    }
    if line.state == State::Loses
        && let Some(&winner) = line.others.first()
    {
        ui.separator();
        let theirs = moon_overlay::path::join(&dir_of(session, winner), &line.path);
        let name = name_of(session, winner);
        item(ui, &format!("Open the winning file ({name})"), Request::OpenPath(theirs.clone()));
        item(ui, "Reveal the winning file", Request::Reveal(theirs));
        if let Some(winner) = winner {
            item(ui, &format!("Go to {name}"), Request::Select(winner));
        }
    }
    ui.separator();
    if ui.add(MenuItem::new(t("tree.copy_path"))).clicked() {
        ui.ctx().copy_text(mine.display().to_string());
        ui.close();
    }
}

impl Panel for ModFilesPanel {
    fn id(&self) -> &'static str {
        "files"
    }

    fn title(&self) -> &str {
        "Files"
    }

    fn ui(&mut self, ui: &mut Ui, ctx: &mut PanelCtx<'_>) {
        let p = Palette::get(ui.ctx());
        let Some(&id) = ctx.selection.first() else {
            ui.label(RichText::new("Select a mod.").color(p.text3));
            return;
        };
        if self.key != Some((id, ctx.generation)) {
            self.read(ctx.session, id);
            self.key = Some((id, ctx.generation));
        }
        Self::summary(ui, ctx.session, id, &p);
        egui_glass::widgets::search_field(ui, &mut self.filter, "Filter", ui.available_width());
        let columns = [
            Column::new("Path", Width::Fill),
            Column::new("State", Width::Fixed(76.0)),
            Column::new("Other mods", Width::Share(0.3)),
        ];
        let (cols, sorted) = list_header(ui, &columns, &mut self.sort);
        if sorted {
            self.sort_lines();
        }
        let needle = self.filter.trim().to_lowercase();
        let shown: Vec<&Line> =
            self.lines.iter().filter(|l| needle.is_empty() || l.path.to_lowercase().contains(&needle)).collect();
        if shown.is_empty() {
            ui.label(RichText::new("No files.").color(p.text3));
            return;
        }
        ui.spacing_mut().item_spacing.y = 0.0;
        ScrollArea::vertical().auto_shrink(false).show_rows(ui, ROW, shown.len(), |ui, range| {
            for line in &shown[range] {
                let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
                if response.hovered() {
                    ui.painter().rect_filled(rect, 4.0, p.fill2);
                }
                let cell = |c: usize| Rect::from_x_y_ranges(cols[c], rect.y_range());
                let (color, state_color) = match line.state {
                    State::Loses => (p.text3, p.danger),
                    State::Wins => (p.text, p.ok),
                    State::Hidden | State::Inactive => (p.text3, p.text3),
                    State::Unique => (p.text, p.text3),
                };
                let paint = |ui: &Ui, c: usize, text: &str, style: TextStyle, color| {
                    let mut job =
                        egui::text::LayoutJob::simple_singleline(text.to_owned(), style.resolve(ui.style()), color);
                    job.wrap = egui::text::TextWrapping::truncate_at_width(cell(c).width());
                    let galley = ui.painter().layout_job(job);
                    ui.painter().galley(pos2(cell(c).left(), rect.center().y - galley.size().y / 2.0), galley, color);
                };
                paint(ui, PATH, &line.path, TextStyle::Body, color);
                let font = TextStyle::Small.resolve(ui.style());
                ui.painter().text(
                    cell(STATE).left_center(),
                    Align2::LEFT_CENTER,
                    line.state.label(),
                    font,
                    state_color,
                );
                paint(ui, OTHERS, &line.names, TextStyle::Small, p.text3);
                let response = response.on_hover_ui(|ui| {
                    ui.label(&*line.path);
                    if !line.names.is_empty() {
                        ui.label(RichText::new(&line.names).color(p.text3));
                    }
                });
                if response.double_clicked() {
                    let path = moon_overlay::path::join(&dir_of(ctx.session, Some(id)), &line.path);
                    ctx.requests.push(Request::OpenPath(path));
                }
                response.context_menu(|ui| path_menu(ui, ctx, id, line));
            }
        });
    }
}
