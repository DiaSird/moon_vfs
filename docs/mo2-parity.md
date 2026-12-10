# MO2 parity checklist

What Mod Organizer 2 offers, where it sits in its UI, and where moon_vfs stands. Taken
from MO2's `mainwindow.ui`, its dialogs (`settingsdialog.ui`, `modinfodialog.ui`,
`profilesdialog.ui`, `editexecutablesdialog.ui`, `instancemanagerdialog.ui`,
`createinstancedialog.ui`) and its context menus (`modlistcontextmenu.cpp`,
`pluginlistcontextmenu.cpp`, `filetree.cpp`, `savestab.cpp`, `downloadlistview.cpp`).

Left out on purpose: Nexus endorsements and MO2's own endorsement prompts, tutorials, MOTD,
the instance-change confirmation.

Legend: `[x]` done, `[~]` partial, `[ ]` missing.

## Main window

### Menu bar
- [x] File: manage instances (Change instance), install mod, exit
- [~] File › Visit Nexus (no Nexus support yet)
- [x] Tools: profiles, executables, settings
- [ ] Tools › Tool plugins (INI editor, …)
- [ ] View: menu bar, tool bar, status bar toggles; icon sizes; icons/text/both
- [ ] View › Log (log dock)
- [x] Run: the executables
- [x] Help: project page

### Tool bar
- [x] Change instance, refresh, executables, settings
- [ ] Install mod button
- [ ] Profiles button
- [x] Executables pinned to the tool bar (icon, click runs, right-click removes)

### Mod list pane (left)
- [x] Profile combo
- [~] List options button (menu: backups, collapse/expand, enable/disable visible, refresh;
      export CSV missing)
- [x] Open folder button: game, data, My Games, instance, mods, profile, downloads,
      overwrite, home folders
- [x] Mod list backup: save, restore (choose backup), delete
- [x] Active mod counter
- [ ] Overwrite pseudo-row at the bottom (open, clear, move content to a mod)
- [ ] Category filters panel (tree, And/Or, separators filter, clear, edit categories)
- [ ] Group combo (none, by category, by Nexus id)
- [x] Filter text box
- [~] Columns: enabled, name, conflicts, files, priority, version done; flags, content,
      category, Nexus id, source game, installation date, notes missing
- [ ] Separator colors on the scroll bar; conflict markers on the scroll bar

### Mod list context menu
- [x] Create empty mod / separator above
- [x] Create empty mod below, separator below
- [ ] Create empty mod inside (a separator)
- [ ] Install mod above / below / inside
- [x] Rename, remove (mods and separators), select / reset color
- [x] Enable / disable selected, enable / disable all (visible)
- [ ] Enable / disable all matching mods (filter)
- [x] Send to: top, bottom, priority…, separator…
- [ ] Send to: first / last conflict
- [x] Expand all, collapse all
- [ ] Collapse others
- [ ] Information… (mod info dialog)
- [ ] Reinstall mod
- [ ] Create backup, restore backup, remove backup (`<mod>_backup1`)
- [ ] Restore hidden files
- [ ] Move content to mod (overwrite)
- [ ] Clear overwrite
- [ ] Change categories, primary category
- [x] Open in Explorer
- [ ] Export to CSV
- [ ] Ignore missing data, mark as converted
- [ ] Visit on Nexus, check for updates (needs Nexus)

### Run area (right, top)
- [x] Executables combo with icons, `<Edit...>` entry
- [x] Run button
- [x] Shortcut button: tool bar, desktop, Start menu (`--instance`, `--run` arguments)

### Plugins tab
- [x] List: enabled, name, origin mod, ESM/ESL flags, index, missing masters
- [ ] Sort button (LOOT)
- [x] Load order backup: save, restore
- [x] Active plugin counter
- [x] Context menu: enable / disable selected and all, send to top / bottom, open origin
      in Explorer, select origin mod
- [ ] Context menu: priority…, open origin info, lock / unlock load order
- [ ] Columns: flags (has INI, has BSA, …), mod index, priority

### Archives tab
- [ ] BSA / BA2 per mod, with the ones the game INI enables

### Data tab
- [ ] Virtual file tree with the origin of each file, refresh, filter
- [ ] Show only conflicts, show files from archives, show hidden files
- [ ] Context menu: open, open with VFS, execute, execute with VFS, add as executable,
      preview, reveal in Explorer, open mod info, hide / un-hide, save tree to text file,
      expand / collapse all

### Saves tab
- [ ] Save list (character, level, location, date, screenshot tooltip)
- [ ] Missing plugins of a save; "Fix enabled mods…"
- [ ] Open in Explorer, delete

### Downloads tab
- [x] List, install / reinstall, refresh, filter, open folder, install from file
- [ ] Show hidden checkbox; query info
- [ ] Context menu: install, query info, visit on Nexus, open file, open meta file,
      reveal in Explorer, delete (one / installed / uninstalled / all), hide / un-hide
- [ ] Columns: name, size, status, date

### Status bar and log
- [x] Status line
- [ ] Log dock with levels

## Dialogs

### Settings (MO2 tabs)
- [~] General: confirmations, download notifications, center dialogs …
- [x] Theme (look)
- [ ] Mod list: separator colors on scroll bar, display mods installed outside,
      remember filters, collapse on drag, icons on separators, profile-specific collapse
- [x] Paths (instance settings): base, downloads, mods, profiles, overwrite, game
- [ ] Paths: caches directory
- [ ] Nexus
- [ ] Plugins: enable / configure tool plugins
- [ ] Workarounds: force load libraries, lock GUI while running, archive invalidation …
- [ ] Diagnostics: log level, crash dumps

### Executables (editor)
- [x] Add, remove, up, down
- [x] Title, binary, start in, arguments, Steam App ID, create files in mod, hide
- [ ] Reset to the game's defaults
- [ ] Force load libraries
- [ ] Minimize while running

### Profiles
- [x] Create, copy, rename, remove, select
- [ ] Profile-specific save games, profile-specific game INI files
- [ ] Automatic archive invalidation
- [ ] Transfer saves

### Mod information
- [ ] Tabs: text files, INI files, images, optional plugins, conflicts, general (meta),
      categories, Nexus info, notes, file tree; previous / next mod

### Instances
- [x] Create (game, paths, MO2 import)
- [x] MO2 global instances (`%LOCALAPPDATA%/ModOrganizer`) listed for one-click import;
      games known only to MO2 plugins get a guessed definition to check
- [ ] Instance manager: list, rename, game / base locations, delete, explore, open INI

### Install
- [x] Archive install with name guess, replace
- [ ] FOMOD installer
- [ ] Merge / replace / rename choice when the mod exists
