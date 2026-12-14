//! Stable command IDs and the built-in order for each MOD menu.

use moon_core::{InstanceConfig, ModMenuItem};
use moon_i18n::{Key, k, t};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Menu {
    #[default]
    Mod,
    Separator,
    Foreign,
    Overwrite,
    AllMods,
    RowAllMods,
    Actions,
}

impl Menu {
    pub(crate) const ALL: [Self; 7] =
        [Self::Mod, Self::Separator, Self::Foreign, Self::Overwrite, Self::AllMods, Self::RowAllMods, Self::Actions];

    pub(crate) const fn key(self) -> &'static str {
        match self {
            Self::Mod => "mod",
            Self::Separator => "separator",
            Self::Foreign => "foreign",
            Self::Overwrite => "overwrite",
            Self::AllMods => "all_mods",
            Self::RowAllMods => "row_all_mods",
            Self::Actions => "actions",
        }
    }

    pub(crate) fn title(self) -> &'static str {
        t(match self {
            Self::Mod => k::mod_menu::MOD_ROW,
            Self::Separator => k::mod_menu::SEPARATOR_ROW,
            Self::Foreign => k::mod_menu::FOREIGN_ROW,
            Self::Overwrite => k::mods::OVERWRITE,
            Self::AllMods => k::mods::ALL_MODS,
            Self::RowAllMods => k::mod_menu::ROW_ALL_MODS,
            Self::Actions => k::mods::ACTIONS,
        })
    }

    pub(crate) fn items(self, config: &InstanceConfig, actions: &[(String, String)]) -> Vec<ModMenuItem> {
        if let Some(items) = config.mod_menu_layout(self.key()) {
            return items.to_vec();
        }

        if self == Self::Actions {
            return actions
                .iter()
                .filter(|(id, _)| config.mod_action_visible(id))
                .map(|(id, _)| ModMenuItem::command(lua_key(id)))
                .collect();
        }

        self.defaults().iter().map(|command| ModMenuItem::command(command.key())).collect()
    }

    pub(crate) fn command(self, key: &str) -> Option<Command> {
        if key == Command::Divider.key() {
            return Some(Command::Divider);
        }
        self.defaults().iter().copied().find(|command| command.key() == key)
    }

    pub(crate) fn item_title<'a>(self, key: &'a str, actions: &'a [(String, String)]) -> &'a str {
        if let Some(command) = self.command(key) {
            return command.title();
        }

        lua_id(key).map_or(key, |id| lua_action(actions, key).map_or(id, |(_, title)| title.as_str()))
    }

    pub(crate) fn catalog(self, actions: &[(String, String)]) -> Vec<String> {
        let mut keys = vec![Command::Divider.key().to_owned()];
        keys.extend(self.defaults().iter().filter(|&&c| c != Command::Divider).map(|c| c.key().to_owned()));
        if self == Self::Actions {
            keys.extend(actions.iter().map(|(id, _)| lua_key(id)));
        }
        keys
    }

    fn defaults(self) -> &'static [Command] {
        use Command::*;

        match self {
            Self::Mod => &[
                AllMods,
                NewSeparatorAbove,
                Divider,
                Actions,
                Divider,
                Enable,
                Disable,
                Divider,
                SortSelected,
                SendTo,
                Divider,
                Rename,
                Reinstall,
                Remove,
                Backup,
                RestoreHidden,
                Divider,
                OpenFolder,
                Information,
                CheckSelected,
                Website,
                Nexus,
                QueryInfo,
            ],
            Self::Separator => &[
                AllMods,
                NewSeparatorAbove,
                Divider,
                InstallInside,
                NewModInside,
                Divider,
                CollapseAll,
                CollapseOthers,
                ExpandAll,
                Divider,
                RenameSeparator,
                RemoveSeparator,
                Divider,
                SortSelected,
                SendTo,
                Divider,
                Color,
                ResetColor,
            ],
            Self::Foreign => &[AllMods, NewSeparatorAbove, Divider, SortSelected, SendTo, Divider, OpenFolder],
            Self::Overwrite => &[OpenFolder, Divider, NewModFromOverwrite, MoveOverwrite, Divider, ClearOverwrite],
            Self::AllMods => &[
                Install,
                NewMod,
                NewSeparator,
                Divider,
                CollapseAll,
                ExpandAll,
                Divider,
                EnableAll,
                DisableAll,
                Divider,
                Refresh,
                CheckUpdates,
                Export,
            ],
            Self::RowAllMods => &[
                InstallAbove,
                InstallBelow,
                NewModAbove,
                Divider,
                CollapseAll,
                ExpandAll,
                Divider,
                EnableAll,
                DisableAll,
                Divider,
                Refresh,
                CheckUpdates,
                Export,
            ],
            Self::Actions => &[],
        }
    }
}

pub(super) fn lua_id(key: &str) -> Option<&str> {
    key.strip_prefix("lua:")
}

fn lua_key(id: &str) -> String {
    format!("lua:{id}")
}

pub(super) fn lua_action<'a>(actions: &'a [(String, String)], key: &str) -> Option<&'a (String, String)> {
    let id = lua_id(key)?;
    actions.iter().find(|(plugin, _)| plugin == id)
}

macro_rules! commands {
    ($($name:ident => $key:literal, $title:path;)+) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub(in crate::ui) enum Command { $($name,)+ }

        impl Command {
            const fn key(self) -> &'static str {
                match self { $(Self::$name => $key,)+ }
            }

            pub(in crate::ui) fn title(self) -> &'static str {
                let key: Key = match self { $(Self::$name => $title,)+ };
                t(key)
            }
        }
    };
}

commands! {
    Divider => "divider", k::mod_menu::DIVIDER;
    AllMods => "all_mods", k::mods::ALL_MODS;
    Actions => "actions", k::mods::ACTIONS;
    NewSeparatorAbove => "new_separator_above", k::mods::CREATE_SEPARATOR_ABOVE;
    Enable => "enable", k::common::ENABLE_SELECTED;
    Disable => "disable", k::common::DISABLE_SELECTED;
    SortSelected => "sort_selected", k::mods::SORT_SELECTED;
    SendTo => "send_to", k::common::SEND_TO;
    Rename => "rename", k::mods::RENAME_MOD;
    Reinstall => "reinstall", k::mods::REINSTALL_MOD;
    Remove => "remove", k::mods::REMOVE_MOD;
    Backup => "backup", k::mods::CREATE_BACKUP;
    RestoreHidden => "restore_hidden", k::mods::RESTORE_HIDDEN_FILES;
    OpenFolder => "open_folder", k::mods::OPEN_IN_EXPLORER;
    Information => "information", k::mods::INFORMATION;
    CheckSelected => "check_selected", k::mods::CHECK_UPDATE_SELECTED;
    Website => "website", k::mods::VISIT_WEB_PAGE;
    Nexus => "nexus", k::mods::VISIT_ON_NEXUS;
    QueryInfo => "query_info", k::nexus::QUERY_INFO;
    InstallInside => "install_inside", k::mods::INSTALL_MOD_INSIDE;
    NewModInside => "new_mod_inside", k::mods::CREATE_EMPTY_MOD_INSIDE;
    CollapseAll => "collapse_all", k::mods::COLLAPSE_ALL;
    CollapseOthers => "collapse_others", k::mods::COLLAPSE_OTHERS;
    ExpandAll => "expand_all", k::mods::EXPAND_ALL;
    RenameSeparator => "rename_separator", k::mods::RENAME_SEPARATOR;
    RemoveSeparator => "remove_separator", k::mods::REMOVE_SEPARATOR;
    Color => "color", k::mods::SELECT_COLOR;
    ResetColor => "reset_color", k::mods::RESET_COLOR;
    Install => "install", k::mods::INSTALL_MOD_ELLIPSIS;
    InstallAbove => "install_above", k::mods::INSTALL_MOD_ABOVE;
    InstallBelow => "install_below", k::mods::INSTALL_MOD_BELOW;
    NewMod => "new_mod", k::menu::tools::NEW_MOD;
    NewModAbove => "new_mod_above", k::mods::CREATE_EMPTY_MOD_ABOVE;
    NewSeparator => "new_separator", k::menu::tools::NEW_SEPARATOR;
    EnableAll => "enable_all", k::mods::ENABLE_ALL_VISIBLE;
    DisableAll => "disable_all", k::mods::DISABLE_ALL_VISIBLE;
    Refresh => "refresh", k::common::REFRESH;
    CheckUpdates => "check_updates", k::mods::CHECK_UPDATES;
    Export => "export", k::mods::EXPORT_TO_CSV;
    NewModFromOverwrite => "new_mod_from_overwrite", k::mods::CREATE_MOD_FROM_OVERWRITE_MENU;
    MoveOverwrite => "move_overwrite", k::mods::MOVE_OVERWRITE_TO_MOD;
    ClearOverwrite => "clear_overwrite", k::mods::CLEAR_OVERWRITE_MENU;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_order_and_action_visibility_take_precedence_over_defaults() {
        let config: InstanceConfig = serde_json::from_str(
            r#"{
            "game": "example",
            "game_dir": "game",
            "hidden_mod_actions": ["first"],
            "mod_menu_layouts": {"mod": ["information", "divider", "open_folder"]}
        }"#,
        )
        .unwrap();
        let actions = [("first".to_owned(), "First".to_owned()), ("second".to_owned(), "Second".to_owned())];

        assert_eq!(
            Menu::Mod.items(&config, &actions),
            [ModMenuItem::command("information"), ModMenuItem::command("divider"), ModMenuItem::command("open_folder")]
        );
        assert_eq!(Menu::Actions.items(&config, &actions), [ModMenuItem::command("lua:second")]);
        assert_eq!(Menu::Actions.catalog(&actions), ["divider", "lua:first", "lua:second"]);
        assert_eq!(Menu::Foreign.command("remove"), None);
    }
}
