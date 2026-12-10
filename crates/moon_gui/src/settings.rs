//! GUI settings, stored as `<home>/gui.toml` (portable, next to the executable).

use std::path::PathBuf;

use egui_glass::{Backdrop, WindowControls};
use moon_core::AppHome;
use moon_deploy::link::LinkMode;
use moon_grid::ViewState;
use serde::{Deserialize, Serialize};

const FILE: &str = "gui.toml";

/// Which VFS backend launches games.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum BackendChoice {
    /// usvfs on Windows when its DLL is present, links otherwise.
    #[default]
    Auto,
    Usvfs,
    Link,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct GuiSettings {
    /// Preset name, theme file stem in `<home>/themes`, or `system`.
    pub theme: String,
    pub backdrop: Backdrop,
    /// Transparent OS window: needed for OS backdrops and rounded corners. Takes a restart.
    pub transparent: bool,
    /// Draw our own title bar instead of the OS one. Takes a restart.
    pub custom_title_bar: bool,
    pub window_controls: WindowControls,
    /// Multiplies the glass alpha (0 = clear, 1 = theme, 2 = twice as opaque).
    pub glass_opacity: f32,
    pub view: ViewState,
    pub last_instance: Option<String>,
    pub backend: BackendChoice,
    pub link_mode: LinkMode,
    /// usvfs-compatible DLL; `None` = `usvfs_x64.dll` next to the executable.
    pub usvfs_dll: Option<PathBuf>,
}

impl Default for GuiSettings {
    fn default() -> Self {
        Self {
            theme: "system".into(),
            backdrop: Backdrop::default(),
            // Linux GL drivers often cannot create transparent windows.
            transparent: cfg!(not(target_os = "linux")),
            custom_title_bar: true,
            window_controls: if cfg!(target_os = "macos") { WindowControls::Mac } else { WindowControls::Windows },
            glass_opacity: 1.0,
            view: ViewState::new(),
            last_instance: None,
            backend: BackendChoice::Auto,
            link_mode: LinkMode::default(),
            usvfs_dll: None,
        }
    }
}

impl GuiSettings {
    /// Load the settings; a missing or broken file gives the defaults and an error to show.
    pub(crate) fn load(home: &AppHome) -> (Self, Option<String>) {
        let path = home.settings_file(FILE);
        match std::fs::read_to_string(&path) {
            Ok(text) => match toml::from_str(&text) {
                Ok(settings) => (settings, None),
                Err(e) => (Self::default(), Some(format!("{}: {e}", path.display()))),
            },
            Err(_) => (Self::default(), None),
        }
    }

    /// # Errors
    /// When the file cannot be written.
    pub(crate) fn save(&self, home: &AppHome) -> Result<(), String> {
        let path = home.settings_file(FILE);
        let text = toml::to_string_pretty(self).map_err(|e| e.to_string())?;
        std::fs::create_dir_all(home.root()).map_err(|e| e.to_string())?;
        std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))
    }
}
