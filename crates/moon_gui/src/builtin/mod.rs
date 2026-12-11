//! The built-in plugin: the grid's columns and the side panel's tabs.
//!
//! Written against `moon_plugin` exactly like a third-party plugin would be, so the plugin
//! API is complete enough for the app's own UI.

mod columns;
mod data;
mod downloads;
mod panels;
mod plugins;
mod saves;

use moon_plugin::{Column, Panel, Plugin};

#[derive(Debug)]
pub(crate) struct Builtin;

impl Plugin for Builtin {
    fn name(&self) -> &str {
        "builtin"
    }

    fn columns(&self) -> Vec<Box<dyn Column>> {
        vec![
            Box::new(columns::Enabled),
            Box::new(columns::Name),
            Box::new(columns::Conflicts),
            Box::new(columns::Files),
            Box::new(columns::Priority),
            Box::new(columns::Version),
        ]
    }

    fn panels(&self) -> Vec<Box<dyn Panel>> {
        // MO2's order (plugins, archives, data, saves, downloads), then this app's
        // per-mod views.
        vec![
            Box::new(plugins::PluginsPanel::default()),
            Box::new(data::DataPanel::default()),
            Box::new(saves::SavesPanel::default()),
            Box::new(downloads::DownloadsPanel::default()),
            Box::new(panels::ConflictsPanel),
            Box::new(panels::FilesPanel),
        ]
    }
}
