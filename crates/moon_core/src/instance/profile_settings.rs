//! Per-profile options beside the mod list (MO2's `settings.ini` of a profile and its small
//! files), one row per profile in the store.

use serde::{Deserialize, Serialize};

use super::Instance;
use crate::error::Result;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ProfileSettings {
    /// Saves live in the profile folder (MO2's "local savegames").
    pub local_saves: bool,
    /// Game INIs live in the profile folder (MO2's "local game settings").
    pub local_inis: bool,
    /// MO2's automatic archive invalidation.
    pub archive_invalidation: bool,
    /// Names of the folded separators, kept between sessions.
    pub collapsed: Vec<String>,
    /// Plugins locked to a load order index (MO2's `lockedorder.txt`).
    pub locked_plugins: Vec<(String, u32)>,
    /// Archive order (MO2's `archives.txt`).
    pub archives: Vec<String>,
}

fn ns(instance: &str) -> String {
    format!("profile_settings/{instance}")
}

impl Instance {
    /// The settings of a profile; defaults when it has none.
    ///
    /// # Errors
    /// Fails on a store error.
    pub fn profile_settings(&self, profile: &str) -> Result<ProfileSettings> {
        Ok(self.store().get(&ns(self.name()), profile)?.unwrap_or_default())
    }

    /// # Errors
    /// Fails on a store error.
    pub fn save_profile_settings(&self, profile: &str, settings: &ProfileSettings) -> Result<()> {
        Ok(self.store().put(&ns(self.name()), profile, settings)?)
    }
}
