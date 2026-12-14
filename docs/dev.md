# Development

Run Cargo commands from the workspace root. See [Cargo.toml](../Cargo.toml) for the Rust version and [CI setup](../.github/actions/setup-rust/action.yaml) for platform dependencies.

## Build and run

| Command | Result |
| --- | --- |
| `cargo run` | Run the GUI in debug mode |
| `cargo run --release` | Run the optimized GUI with LTO |
| `cargo install-bin <destination>` | Build with `release-no-lto` and install the executable |
| `cargo install-bin -f <destination>` | Also stop processes running that exact executable before replacing it |

Pass a file path, including the executable name. For example, `cargo install-bin "D:\GAME\moon_vfs\moon_vfs.exe"`. Both `-f` and `--force` wait until the build and staging copy succeed before stopping the running app.

On Windows, `install-bin` fills in missing usvfs DLLs and proxies from the same pinned release as `cargo xtask dist`. Existing usvfs files are preserved even with `--force`. If all four binaries are present, no download is needed.

## Checks

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo nextest run --workspace --locked
cargo test --workspace --doc --locked
cargo xtask test-plugin
```

Use `cargo test --workspace --locked` for Rust tests if you don't have Nextest.
See [Lua plugins](plugin.md) for individual plugin tests and LuaLS type generation.

[CI](../.github/workflows/ci.yaml) checks Windows, Linux and macOS. After changing a GitHub Actions `uses:` entry, run `gh actions-lock` and commit [actions.lock](../.github/workflows/actions.lock).

## Packages

| Command | Profile | Output under `target/dist/` |
| --- | --- | --- |
| `cargo xtask dist` | `release-no-lto` | `moon_vfs-<version>-dev-<os>-<arch>.zip` |
| `cargo xtask dist --release` | `release` | `moon_vfs-<version>-<os>-<arch>.zip` |

Windows packages include the pinned usvfs DLLs and proxies. Append `--usvfs-dir <dir>` to use a local build.

## Releases

Run the checks above and start with a clean working tree. **`cargo xtask release <version>` pushes the commit and tag to origin.** It updates the workspace version and lockfile, commits any version change, and creates the annotated tag `v<version>`. The [release workflow](../.github/workflows/release.yaml) builds and publishes the packages.

`moon_gui` and `moon_lua` use the workspace version for the app and generated LuaLS header. Other local crates stay at `0.0.0`.

## Workspace

| Area | Main crates |
| --- | --- |
| GUI, widgets, mod list and translations | `moon_gui`, `egui_glass`, `moon_grid`, `moon_i18n` |
| Instances, profiles, MO2 import and SQLite storage | `moon_core`, `moon_store` |
| File conflicts and deployment | `moon_overlay`, `moon_deploy` |
| Lua plugin runtime and bindings | `moon_lua` |
| Build and release tasks | `xtask` |

See [crates](../crates) for all packages and [MO2 parity](mo2-parity.md) for feature coverage.
