//! The mod grid's behaviour, without any widget code.
//!
//! The GUI only draws rows and reports clicks and drops; every decision (which rows show, in
//! which order, whether a drag is allowed, where a drop lands, what a Shift-click selects) is
//! made here. That keeps the egui code small and makes the subtle parts testable.
//!
//! Two ordering modes ([`GridMode`]), because both have users:
//!
//! * **Relative** (MO2, freya_extra): a drop means "put the dragged mods before/after that row".
//!   Works while the grid is filtered; hidden rows keep their place.
//! * **Absolute** (d-merge): rows are priorities. Dragging is only allowed on the unfiltered
//!   list in ascending priority, where a row's position *is* its priority; any other view is
//!   read-only except for the checkboxes.

mod columns;
mod drop;
mod list_view;
mod selection;
mod view;

pub use self::{
    columns::{ColumnLayout, ColumnState},
    drop::{DropTarget, can_drag, drop_side},
    list_view::{ListView, ListViews, SortKey},
    selection::Selection,
    view::{EnabledFilter, GridMode, SortBy, SortValue, VersionFilter, ViewState, visible_rows},
};
