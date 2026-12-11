//! The Files tab: every file of the selected mod with its conflict state, the mods on the
//! other side, and the per-path menu of the mod information window (open, reveal, hide,
//! unhide, open the winning copy, go to the winner). Replaces separate "conflicts" and
//! "files" tabs: both answered the same question, which file of this mod is used.
//!
//! The list is computed when the selection or the session changes, not per frame.

use std::{path::PathBuf, sync::Arc};

use egui::{RichText, ScrollArea, Sense, Ui, vec2};
use egui_glass::{MenuItem, Palette, widgets::SortBy};
use moon_core::{ModId, Session};
use moon_i18n::{k, t, tf};
use moon_plugin::{Panel, PanelCtx, Request};

use super::list::{self, Cells, Col, Width};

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
    fn label(self) -> &'static str {
        match self {
            Self::Loses => t(k::mod_files::STATE_OVERWRITTEN),
            Self::Wins => t(k::mod_files::STATE_OVERWRITES),
            Self::Unique => "",
            Self::Hidden => t(k::mod_files::STATE_HIDDEN),
            Self::Inactive => t(k::mod_files::STATE_INACTIVE),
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
        for (title, layers, color) in
            [(t(k::mod_files::WINS_OVER), &c.wins_over, p.ok), (t(k::mod_files::LOSES_TO), &c.loses_to, p.danger)]
        {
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
    item(ui, t(k::tree::OPEN), Request::OpenPath(mine.clone()));
    item(ui, t(k::tree::REVEAL), Request::Reveal(mine.clone()));
    let files = vec![line.path.to_string()];
    if line.state == State::Hidden {
        item(ui, t(k::tree::UNHIDE), Request::UnhideFiles(id, files));
    } else {
        item(ui, t(k::tree::HIDE), Request::HideFiles(id, files));
    }
    if line.state == State::Loses
        && let Some(&winner) = line.others.first()
    {
        ui.separator();
        let theirs = moon_overlay::path::join(&dir_of(session, winner), &line.path);
        let name = name_of(session, winner);
        item(ui, &tf(k::common::OPEN_WINNING_FILE, &[("name", name)]), Request::OpenPath(theirs.clone()));
        item(ui, t(k::common::REVEAL_THE_WINNING_FILE), Request::Reveal(theirs));
        if let Some(winner) = winner {
            item(ui, &tf(k::common::GO_TO, &[("name", name)]), Request::Select(winner));
        }
    }
    ui.separator();
    if ui.add(MenuItem::new(t(k::tree::COPY_PATH))).clicked() {
        ui.ctx().copy_text(mine.display().to_string());
        ui.close();
    }
}

impl Panel for ModFilesPanel {
    fn id(&self) -> &'static str {
        "files"
    }

    fn title(&self) -> &str {
        t(k::common::COL_FILES)
    }

    fn ui(&mut self, ui: &mut Ui, ctx: &mut PanelCtx<'_>) {
        let p = Palette::get(ui.ctx());
        let Some(&id) = ctx.selection.first() else {
            ui.label(RichText::new(t(k::mod_files::SELECT_A_MOD)).color(p.text3));
            return;
        };
        if self.key != Some((id, ctx.generation)) {
            self.read(ctx.session, id);
            self.key = Some((id, ctx.generation));
        }
        Self::summary(ui, ctx.session, id, &p);
        egui_glass::widgets::search_field(ui, &mut self.filter, t(k::common::FILTER), ui.available_width());
        let columns = [
            Col::new("path", t(k::mod_files::COL_PATH), Width::Fill),
            Col::new("state", t(k::mod_files::COL_STATE), Width::Fixed(76.0)),
            Col::new("others", t(k::mod_files::COL_OTHER_MODS), Width::Share(0.3)),
        ];
        let view = ctx.lists.entry("files".to_owned()).or_default();
        let head = list::header(ui, &columns, view, SortBy::new(PATH, false));
        if head.sort != self.sort {
            self.sort = head.sort;
            self.sort_lines();
        }
        let needle = self.filter.trim().to_lowercase();
        let shown: Vec<&Line> =
            self.lines.iter().filter(|l| needle.is_empty() || l.path.to_lowercase().contains(&needle)).collect();
        if shown.is_empty() {
            ui.label(RichText::new(t(k::mod_files::NO_FILES)).color(p.text3));
            return;
        }
        ui.spacing_mut().item_spacing.y = 0.0;
        ScrollArea::vertical().auto_shrink(false).show_rows(ui, ROW, shown.len(), |ui, range| {
            for line in &shown[range] {
                let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
                if response.hovered() {
                    ui.painter().rect_filled(rect, 4.0, p.fill2);
                }
                let (color, state_color) = match line.state {
                    State::Loses => (p.text3, p.danger),
                    State::Wins => (p.text, p.ok),
                    State::Hidden | State::Inactive => (p.text3, p.text3),
                    State::Unique => (p.text, p.text3),
                };
                let mut cells = Cells::new();
                cells.body(ui, head.cell(PATH, rect), &line.path, color);
                cells.small(ui, head.cell(STATE, rect), line.state.label(), state_color, false);
                cells.small(ui, head.cell(OTHERS, rect), &line.names, p.text3, false);
                let response = cells.tooltip(response, false, |_| {});
                if response.double_clicked() {
                    let path = moon_overlay::path::join(&dir_of(ctx.session, Some(id)), &line.path);
                    ctx.requests.push(Request::OpenPath(path));
                }
                response.context_menu(|ui| path_menu(ui, ctx, id, line));
            }
        });
    }
}
