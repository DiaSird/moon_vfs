//! The built-in grid columns: enabled, name, conflicts, files, priority.
//!
//! Drawn with the painter instead of stock egui widgets, so the grid looks like part of the
//! glass UI, and animated (check fill, collapse arrow) so state changes read as motion.

use egui::{Align2, Color32, CornerRadius, Sense, Stroke, StrokeKind, TextStyle, Ui, pos2, vec2};
use egui_glass::Palette;
use moon_core::ModKind;
use moon_overlay::ConflictState;
use moon_plugin::{Column, RowAction, RowCtx, SortValue};

/// Size of the check box and the collapse arrow.
const MARK: f32 = 15.0;

#[derive(Debug)]
pub(super) struct Enabled;

impl Column for Enabled {
    fn id(&self) -> &'static str {
        "enabled"
    }

    fn title(&self) -> &str {
        ""
    }

    fn width(&self) -> f32 {
        34.0
    }

    fn cell(&self, ui: &mut Ui, row: &RowCtx<'_>) -> Option<RowAction> {
        let entry = row.entry;
        if entry.kind != ModKind::Regular {
            return None;
        }
        let p = Palette::get(ui.ctx());
        let (rect, resp) = ui.allocate_exact_size(vec2(MARK, MARK), Sense::click());
        let rect = rect.translate(vec2(0.0, (ui.available_height() - MARK).max(0.0) / 2.0));
        let t = ui.ctx().animate_bool_with_time(resp.id.with(entry.id.0), entry.enabled, 0.12);
        let painter = ui.painter();
        let fill = egui_glass::paint::lerp(p.fill2, p.accent, t);
        let stroke = if resp.hovered() { p.accent } else { p.line_strong };
        painter.rect(
            rect,
            CornerRadius::same(4),
            fill,
            Stroke::new(1.0, stroke.gamma_multiply(1.0 - t)),
            StrokeKind::Inside,
        );
        if t > 0.0 {
            // The tick grows with the animation instead of popping in.
            let c = rect.center();
            let s = Stroke::new(1.8, p.on_accent().gamma_multiply(t));
            let a = c + vec2(-3.5, 0.2);
            let b = c + vec2(-1.0, 2.8);
            let d = c + vec2(3.8, -2.8);
            painter.line_segment([a, a + (b - a) * t.min(0.5) * 2.0], s);
            if t > 0.5 {
                painter.line_segment([b, b + (d - b) * (t - 0.5) * 2.0], s);
            }
        }
        resp.clicked().then_some(RowAction::ToggleEnabled(entry.id))
    }

    fn sortable(&self) -> bool {
        true
    }

    fn sort_value(&self, row: &RowCtx<'_>) -> Option<SortValue> {
        Some(SortValue::Int(i64::from(row.entry.enabled)))
    }
}

#[derive(Debug)]
pub(super) struct Name;

impl Column for Name {
    fn id(&self) -> &'static str {
        "name"
    }

    fn title(&self) -> &str {
        "MOD"
    }

    fn width(&self) -> f32 {
        360.0
    }

    fn cell(&self, ui: &mut Ui, row: &RowCtx<'_>) -> Option<RowAction> {
        let p = Palette::get(ui.ctx());
        let entry = row.entry;
        let mut action = None;
        if entry.kind == ModKind::Separator {
            let (rect, resp) = ui.allocate_exact_size(vec2(MARK, ui.available_height()), Sense::click());
            // 0 = folded (pointing right), 1 = open (pointing down).
            let t = ui.ctx().animate_bool_with_time(resp.id.with(entry.id.0), !row.collapsed, 0.15);
            let angle = t * std::f32::consts::FRAC_PI_2;
            let c = rect.center();
            let rot = |v: egui::Vec2| {
                c + egui::Vec2::new(v.x * angle.cos() - v.y * angle.sin(), v.x * angle.sin() + v.y * angle.cos())
            };
            let pts = vec![rot(vec2(-2.5, -4.0)), rot(vec2(3.0, 0.0)), rot(vec2(-2.5, 4.0))];
            ui.painter().add(egui::Shape::line(pts, Stroke::new(1.6, p.text2)));
            if resp.clicked() {
                action = Some(RowAction::ToggleCollapsed(entry.id));
            }
            ui.add(
                egui::Label::new(egui::RichText::new(&entry.name).strong().color(p.text)).selectable(false).truncate(),
            );
        } else {
            let color = match (entry.kind, entry.enabled) {
                (ModKind::Foreign, _) => p.text3,
                (_, true) => p.text,
                (_, false) => p.text2,
            };
            ui.add(egui::Label::new(egui::RichText::new(&entry.name).color(color)).selectable(false).truncate());
        }
        action
    }

    fn sortable(&self) -> bool {
        true
    }

    fn sort_value(&self, row: &RowCtx<'_>) -> Option<SortValue> {
        Some(SortValue::Text(row.entry.name.to_lowercase()))
    }
}

#[derive(Debug)]
pub(super) struct Conflicts;

impl Conflicts {
    fn state(row: &RowCtx<'_>) -> ConflictState {
        row.session.conflicts(row.entry.id).map_or(ConflictState::None, |c| c.state)
    }
}

impl Column for Conflicts {
    fn id(&self) -> &'static str {
        "conflicts"
    }

    fn title(&self) -> &str {
        "CONFLICTS"
    }

    fn width(&self) -> f32 {
        110.0
    }

    fn cell(&self, ui: &mut Ui, row: &RowCtx<'_>) -> Option<RowAction> {
        let p = Palette::get(ui.ctx());
        let (text, color) = match Self::state(row) {
            ConflictState::None => return None,
            ConflictState::Overwrite => ("+ wins", p.ok),
            ConflictState::Overwritten => ("− loses", p.danger),
            ConflictState::Mixed => ("± mixed", p.warn),
            ConflictState::Redundant => ("redundant", p.text3),
        };
        egui_glass::widgets::badge(ui, text, color);
        None
    }

    fn sortable(&self) -> bool {
        true
    }

    fn sort_value(&self, row: &RowCtx<'_>) -> Option<SortValue> {
        let rank = match Self::state(row) {
            ConflictState::None => 0,
            ConflictState::Overwrite => 1,
            ConflictState::Mixed => 2,
            ConflictState::Overwritten => 3,
            ConflictState::Redundant => 4,
        };
        Some(SortValue::Int(rank))
    }
}

#[derive(Debug)]
pub(super) struct Files;

impl Column for Files {
    fn id(&self) -> &'static str {
        "files"
    }

    fn title(&self) -> &str {
        "FILES"
    }

    fn width(&self) -> f32 {
        70.0
    }

    fn cell(&self, ui: &mut Ui, row: &RowCtx<'_>) -> Option<RowAction> {
        let count = row.session.files(row.entry.id).map_or(0, moon_overlay::ModFiles::len);
        if count > 0 {
            right_aligned(ui, &count.to_string(), Palette::get(ui.ctx()).text2);
        }
        None
    }

    fn sortable(&self) -> bool {
        true
    }

    fn sort_value(&self, row: &RowCtx<'_>) -> Option<SortValue> {
        Some(SortValue::Int(row.session.files(row.entry.id).map_or(0, |f| f.len() as i64)))
    }
}

#[derive(Debug)]
pub(super) struct Priority;

impl Column for Priority {
    fn id(&self) -> &'static str {
        "priority"
    }

    fn title(&self) -> &str {
        "PRIORITY"
    }

    fn width(&self) -> f32 {
        70.0
    }

    fn cell(&self, ui: &mut Ui, row: &RowCtx<'_>) -> Option<RowAction> {
        right_aligned(ui, &row.priority.to_string(), Palette::get(ui.ctx()).text3);
        None
    }
}

/// Text at the right edge of the cell, vertically centred (numbers line up).
fn right_aligned(ui: &mut Ui, text: &str, color: Color32) {
    let rect = ui.max_rect();
    let font = TextStyle::Small.resolve(ui.style());
    ui.painter().text(pos2(rect.right() - 8.0, rect.center().y), Align2::RIGHT_CENTER, text, font, color);
}
