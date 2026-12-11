//! FOMOD installers: the `fomod/ModuleConfig.xml` wizard many mods ship to let the user pick
//! options (texture sizes, patches for other mods) instead of unpacking everything.
//!
//! - [`parse_config`] reads the XML into a [`Config`];
//! - [`Wizard`] walks its pages with the user, keeping each group's rule and the flags and
//!   conditions between pages;
//! - [`apply`] puts the chosen files in place.
//!
//! Written from the FOMOD schema (version 5.x) and the behavior of installers in the wild.
//! C# script installers (`script.cs`) are not supported.

mod apply;
mod model;
mod parse;
mod wizard;

use std::path::PathBuf;

pub use self::{
    apply::apply,
    model::{Choice, ChoiceKind, ChoiceType, Condition, Config, FileEntry, FileState, Group, GroupKind, Step},
    parse::{Info, decode, parse_config, parse_info},
    wizard::{Flags, Wizard},
};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("ModuleConfig.xml: {0}")]
    Xml(String),
    #[error("the installer names `{0}`, which is not in the archive")]
    Missing(String),
    #[error("{0}: {1}")]
    Io(PathBuf, std::io::Error),
}

pub type Result<T, E = Error> = std::result::Result<T, E>;

#[cfg(test)]
mod tests;
