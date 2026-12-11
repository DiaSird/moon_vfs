# moon_vfs

<div align="center">
  <a href="https://github.com/SARDONYX-sard/moon_vfs/releases">
    <img src="./assets/icon.svg" alt="moon_vfs" width="160"/>
  </a>

  <p>
    <a href="https://github.com/SARDONYX-sard/moon_vfs/releases/latest">
      <img src="https://img.shields.io/github/v/release/SARDONYX-sard/moon_vfs?style=flat-square" alt="Latest Release">
    </a>
    <a href="https://opensource.org/licenses/GPL-3.0">
      <img src="https://img.shields.io/badge/License-GPLv3-blue.svg?style=flat-square" alt="License: GPL v3">
    </a>
  </p>
</div>

A fast, portable mod manager with a virtual file system, in the spirit of
[Mod Organizer 2](https://github.com/ModOrganizer2/modorganizer), written in Rust.

## Features

- **Virtual file system**: mods stay in their own folders; the game sees them merged.
  - Windows: hooks through a usvfs-compatible DLL (no files touched in the game folder).
  - Everywhere: deployment by hard links, symbolic links or copies, undone exactly.
- **MO2-like mod list**: drag rows relative to each other (MO2), or use absolute priorities;
  separators, conflict view, filtering and sorting.
- **Any game without code**: pick an installed Steam app (or any folder), choose the directory to
  virtualize and the programs to start, done. No Python plugin to write.
- **Steam detection**: creates instances for installed supported games automatically.
- **MO2 import/export**: open an MO2 instance's mods in place, or point MO2 at ours.
- **Portable**: the manager's own data lives in `.moon_vfs` next to the executable; mods,
  downloads and overwrite can live on any drive.
- **Glass look**: a macOS-like translucent theme with animations; themes are plain TOML files.

## Data layout

```text
<exe dir>/.moon_vfs/
  moon_vfs.db       instances, profiles, games made in the GUI, settings (SQLite)
  games.toml        hand-written game definitions to share (optional)
  themes/*.toml     hand-written themes (optional)
  instances/<name>/ default place of an instance's mods, overwrite and downloads
```

## Crates

| Crate         | Purpose                                                            |
| ------------- | ------------------------------------------------------------------ |
| `moon_overlay`| Scan mod folders, resolve which mod wins each file, conflicts      |
| `moon_core`   | Games, instances, profiles, mod list edits, MO2 interop            |
| `moon_deploy` | VFS backends (usvfs ABI, links)                                    |
| `moon_steam`  | Steam libraries and installed apps                                 |
| `moon_store`  | Typed key-value store over one SQLite file                         |
| `moon_grid`   | Grid view logic (modes, filter, sort, drop targets, selection)     |
| `moon_plugin` | Column and panel API for the GUI                                   |
| `egui_glass`  | Reusable glass look and widgets for egui                           |
| `moon_gui`    | The application                                                    |
| `xtask`       | Packaging and releases (`cargo xtask …`)                           |

## Build

```sh
cargo run --release
```

Packaging and releases:

```sh
# target/dist/moon_vfs-<version>-dev-<os>-<arch>.zip: the executable, and on Windows the usvfs
# DLLs and proxies of the pinned vfs release (or of a local build with --usvfs-dir <dir>).
# A development build (profile release-no-lto): what untagged commits get.
cargo xtask dist
# The release build (LTO), as tags get it: target/dist/moon_vfs-<version>-<os>-<arch>.zip.
cargo xtask dist --release

# Set the workspace version, test, commit, tag 0.1.0 and pack; pushing stays manual.
cargo xtask release 0.1.0
# Pushing the tag builds Windows, Linux and macOS packages and publishes the release.
git push origin main 0.1.0
```

CI checks formatting, clippy, the tests (nextest) and the packages on every platform.
Actions are pinned in `.github/workflows/actions.lock`: after changing a `uses:`, run
`gh actions-lock` and commit the lockfile.

## License

GPL-3.0-or-later. `egui_glass` and `moon_store` are MIT OR Apache-2.0.

Files written with reference to other projects carry an SPDX header naming them:

- [Mod Organizer 2](https://github.com/ModOrganizer2/modorganizer) (GPL-3.0): MO2 file formats.
- [usvfs](https://github.com/ModOrganizer2/usvfs) (GPL-3.0): the usvfs ABI.
