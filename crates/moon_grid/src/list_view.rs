//! The layout of a side panel list (plugins, data, saves…): its columns and sort order,
//! kept per list id so each tab looks the way the user left it.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::ColumnLayout;

/// The order a list is sorted in, by column id (indexes change when columns are added).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SortKey {
    pub column: String,
    pub descending: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListView {
    #[serde(default)]
    pub columns: ColumnLayout,
    /// `None`: the list's own default order.
    #[serde(default)]
    pub sort: Option<SortKey>,
    /// A list that can also show its rows as a folder tree shows them flat instead.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub flat: bool,
}

/// Every list's view, by list id.
pub type ListViews = BTreeMap<String, ListView>;
