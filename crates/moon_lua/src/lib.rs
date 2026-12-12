//! Lua plugins (see `docs/plugin.md`): one folder per plugin under the home's `plugins`
//! folder, each in its own sandboxed Lua state on one plugin thread.
//!
//! The GUI holds a [`Host`]: it sends calls (a tool, an event, `before_run`) with a
//! [`Snapshot`] of the open instance and gets [`Message`]s back through the callback given
//! at start. What a plugin asks for comes back as [`Effect`]s the GUI applies itself.

pub mod api;
mod ctx;
mod dialog;
mod game_files;
mod host;
mod json;
mod locale;
mod manifest;
mod paths;
mod privileged;
mod sandbox;
pub mod snapshot;
pub mod testing;
mod tree;

use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
    sync::{Arc, Mutex, PoisonError},
};

use crossbeam_channel::Sender;

use self::host::Job;
pub use self::{
    ctx::{Effect, Level},
    dialog::{Answer, Ask, AskKind},
    host::Event,
    locale::Locales,
    manifest::{Field, FieldKind, Info, Value, Values},
    paths::PATHS,
    privileged::{PERMISSIONS, PRIORITIES},
    snapshot::{Run, Snapshot},
};

/// A plugin folder, as Settings › Plugins lists it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Plugin {
    /// Folder name: what "on" is stored by.
    pub folder: String,
    pub dir: PathBuf,
    pub enabled: bool,
    /// What it says about itself; `None` while it is off (its code has not run) or broken.
    pub info: Option<Info>,
    /// Why it failed to load.
    pub error: Option<String>,
    /// Its translations (empty while it is off): for `@key` labels.
    pub locales: Locales,
}

/// What one call asked for, or why it failed.
#[derive(Debug, Clone, PartialEq)]
pub struct Outcome {
    /// The plugin's id.
    pub plugin: String,
    pub effects: Vec<Effect>,
    pub error: Option<String>,
}

/// What the plugin thread tells the GUI.
#[derive(Debug, PartialEq)]
pub enum Message {
    /// The plugins were (re)loaded: read [`Host::plugins`] again.
    Loaded,
    /// A call ended with effects or an error.
    Done(Outcome),
    /// A plugin waits on a dialog: show it, then answer it (or drop it to cancel).
    Ask(Box<Ask>),
}

/// What the installer plugins made of an archive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstallPlan {
    /// No installer took it: install it the built-in way.
    Builtin,
    /// Installer `plugin` took it and the user cancelled.
    Cancel { plugin: String },
    /// Installer `plugin` took it: `(archive path, path in the mod)` of each file to install.
    Moves { plugin: String, moves: Vec<(String, String)> },
}

/// The GUI's handle on the plugin thread. Cloned into job threads (`before_run` is asked
/// from the launch job).
#[derive(Debug, Clone)]
pub struct Host {
    jobs: Sender<Job>,
    list: Arc<Mutex<Vec<Plugin>>>,
}

impl Host {
    /// Start the plugin thread for the plugins in `dir` and load those in `enabled`
    /// (folder names). `notify` gets every [`Message`]; it runs on the plugin thread.
    pub fn start(
        dir: PathBuf,
        enabled: BTreeSet<String>,
        settings: BTreeMap<String, Values>,
        notify: impl Fn(Message) + Send + 'static,
    ) -> Self {
        let (jobs, rx) = crossbeam_channel::unbounded();
        let list = Arc::new(Mutex::new(Vec::new()));
        let shared = Arc::clone(&list);
        // Without a thread the calls are dropped (`before_run` passes the run through).
        let _ = std::thread::Builder::new()
            .name("lua_plugins".into())
            .spawn(move || host::run(dir, &rx, shared, Box::new(notify)));
        let host = Self { jobs, list };
        host.reload(enabled, settings);
        host
    }

    /// The plugin folders found at the last (re)load.
    pub fn plugins(&self) -> Vec<Plugin> {
        self.list.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// Load the plugins again (their files changed, or one was turned on or off).
    pub fn reload(&self, enabled: BTreeSet<String>, settings: BTreeMap<String, Values>) {
        let _ = self.jobs.send(Job::Reload { enabled, settings });
    }

    /// New settings of plugin `id`, used from the next call.
    pub fn set_settings(&self, id: String, values: Values) {
        let _ = self.jobs.send(Job::Settings { id, values });
    }

    /// The permissions the user allowed plugin `id` (of those it asks for), from the next call.
    pub fn set_granted(&self, id: String, permissions: BTreeSet<String>) {
        let _ = self.jobs.send(Job::Granted { id, permissions });
    }

    /// Run plugin `id`'s tool.
    pub fn run_tool(&self, id: String, snap: Snapshot) {
        let _ = self.jobs.send(Job::Tool { id, snap: Box::new(snap) });
    }

    /// Tell every plugin of the snapshot's game about `event`.
    pub fn event(&self, event: Event, snap: Snapshot) {
        let _ = self.jobs.send(Job::Event { event, snap: Box::new(snap) });
    }

    /// Let the plugins change a launch; blocks until they have. `None`: a plugin cancelled
    /// it. Without a plugin thread the run is returned unchanged.
    pub fn before_run(&self, run: Run, snap: Snapshot) -> Option<Run> {
        let (reply, answer) = crossbeam_channel::bounded(1);
        let job = Job::BeforeRun { run: run.clone(), snap: Box::new(snap), reply };
        if self.jobs.send(job).is_err() {
            return Some(run);
        }
        answer.recv().unwrap_or(Some(run))
    }

    /// Ask the installer plugins about an archive of `files` (paths with `/`); blocks until
    /// they have. `fomod`: the archive has a FOMOD installer. Without a plugin thread the
    /// archive is installed the built-in way.
    pub fn install(&self, files: Vec<String>, fomod: bool, snap: Snapshot) -> InstallPlan {
        let (reply, answer) = crossbeam_channel::bounded(1);
        if self.jobs.send(Job::Install { files, fomod, snap: Box::new(snap), reply }).is_err() {
            return InstallPlan::Builtin;
        }
        answer.recv().unwrap_or(InstallPlan::Builtin)
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    fn write(dir: &std::path::Path, folder: &str, init: &str) {
        std::fs::create_dir_all(dir.join(folder)).unwrap();
        std::fs::write(dir.join(folder).join("init.lua"), init).unwrap();
    }

    #[test]
    fn loads_only_enabled_plugins_and_runs_their_hooks() {
        let tmp = tempfile::tempdir().unwrap();
        write(
            tmp.path(),
            "skip_intro",
            r#"return {
                name = "Skip intro",
                on = {
                    before_run = function(ctx, run) run.args[#run.args + 1] = "-skipintro" end,
                    installed = function(ctx, name) ctx.log.info("installed " .. name) end,
                },
                tool = { title = "Say", run = function(ctx) ctx.ui.notify("hello " .. ctx.game.id) end },
            }"#,
        );
        write(tmp.path(), "off", "error('never runs')");
        write(tmp.path(), "broken", "return 1 +");
        let (tx, rx) = crossbeam_channel::unbounded();
        let enabled = BTreeSet::from(["skip_intro".to_owned(), "broken".to_owned()]);
        let host = Host::start(tmp.path().to_path_buf(), enabled, BTreeMap::new(), move |m| {
            let _ = tx.send(m);
        });
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), Message::Loaded);

        let plugins = host.plugins();
        let by = |f: &str| plugins.iter().find(|p| p.folder == f).unwrap().clone();
        assert_eq!(by("skip_intro").info.unwrap().name, "Skip intro");
        assert!(by("broken").error.is_some());
        assert!(!by("off").enabled && by("off").error.is_none(), "an off plugin's code never runs");

        let mut snap = Snapshot::default();
        "mhrise".clone_into(&mut snap.game.id);
        let run = host.before_run(Run { program: "g.exe".into(), ..Run::default() }, snap.clone()).unwrap();
        assert_eq!(run.args, ["-skipintro"]);

        host.run_tool("skip_intro".into(), snap.clone());
        let Message::Done(outcome) = rx.recv_timeout(Duration::from_secs(5)).unwrap() else { panic!() };
        assert_eq!(outcome.effects, [Effect::Notify("hello mhrise".into())]);

        host.event(Event::Installed { name: "M".into() }, snap);
        let Message::Done(outcome) = rx.recv_timeout(Duration::from_secs(5)).unwrap() else { panic!() };
        assert_eq!(outcome.effects, [Effect::Log(Level::Info, "installed M".into())]);
    }

    #[test]
    fn installers_go_by_priority_and_a_failing_one_is_skipped() {
        let tmp = tempfile::tempdir().unwrap();
        write(tmp.path(), "broken", "return { installer = { priority = 90, install = function() error('x') end } }");
        write(
            tmp.path(),
            "paks",
            r#"return { installer = {
                priority = 60,
                supported = function(tree) return #tree:glob("**/*.pak") > 0 end,
                install = function(tree)
                    for _, pak in ipairs(tree:glob("**/*.pak")) do pak:move_to("paks/" .. pak:name()) end
                    return tree
                end,
            } }"#,
        );
        write(tmp.path(), "cancel", "return { installer = { priority = 10, install = function() return nil end } }");
        let (tx, rx) = crossbeam_channel::unbounded();
        let enabled = ["broken", "paks", "cancel"].map(str::to_owned).into();
        let host = Host::start(tmp.path().to_path_buf(), enabled, BTreeMap::new(), move |m| {
            let _ = tx.send(m);
        });
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), Message::Loaded);

        let plan = host.install(vec!["W/a.pak".into()], false, Snapshot::default());
        let moves = vec![("W/a.pak".to_owned(), "paks/a.pak".to_owned())];
        assert_eq!(plan, InstallPlan::Moves { plugin: "paks".into(), moves });
        let plan = host.install(vec!["a.esp".into()], false, Snapshot::default());
        assert_eq!(plan, InstallPlan::Cancel { plugin: "cancel".into() });
        assert_eq!(host.install(vec!["a.pak".into()], true, Snapshot::default()), InstallPlan::Builtin);
    }

    #[test]
    fn the_example_plugins_load() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/plugins");
        let enabled: BTreeSet<String> = host::folders(&dir).into_iter().map(|(f, _)| f).collect();
        assert!(enabled.len() >= 3);
        let (tx, rx) = crossbeam_channel::unbounded();
        let host = Host::start(dir, enabled, BTreeMap::new(), move |m| {
            let _ = tx.send(m);
        });
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), Message::Loaded);
        for plugin in host.plugins() {
            assert!(plugin.error.is_none() && plugin.info.is_some(), "{}: {:?}", plugin.folder, plugin.error);
        }
        host.run_tool("hello_tool".into(), Snapshot::default());
        let Message::Done(outcome) = rx.recv_timeout(Duration::from_secs(5)).unwrap() else { panic!() };
        assert!(matches!(&outcome.effects[..], [Effect::Notify(t)] if t.starts_with("Hello! ")), "{outcome:?}");
        let run = host.before_run(Run::default(), Snapshot::default()).unwrap();
        assert!(run.args.is_empty(), "empty arguments change nothing");
    }

    #[test]
    fn a_tool_waits_on_its_dialogs() {
        let tmp = tempfile::tempdir().unwrap();
        write(
            tmp.path(),
            "asks",
            r#"return { tool = { title = "Ask", run = function(ctx)
                local a = ctx.ui.ask { title = "T", fields = { { id = "n", kind = "number", default = 1 } } }
                local i, choice = ctx.ui.choose { choices = { "x", "y" } }
                local yes = ctx.ui.confirm("sure?")
                ctx.ui.notify(("%s %s %s %s"):format(a.n, i, choice, tostring(yes)))
            end } }"#,
        );
        let (tx, rx) = crossbeam_channel::unbounded();
        let host = Host::start(tmp.path().to_path_buf(), ["asks".to_owned()].into(), BTreeMap::new(), move |m| {
            let _ = tx.send(m);
        });
        assert_eq!(rx.recv_timeout(Duration::from_secs(5)).unwrap(), Message::Loaded);
        host.run_tool("asks".into(), Snapshot::default());
        let next = || match rx.recv_timeout(Duration::from_secs(5)).unwrap() {
            Message::Ask(ask) => ask,
            other => panic!("{other:?}"),
        };
        let ask = next();
        assert!(matches!(&ask.kind, AskKind::Fields(f) if f[0].id == "n") && ask.title == "T");
        ask.answer(Some(Answer::Values(Values::from([("n".into(), Value::Number(7.0))]))));
        next().answer(Some(Answer::Choice(1)));
        drop(next()); // a dialog closed without an answer is a cancel
        let Message::Done(outcome) = rx.recv_timeout(Duration::from_secs(5)).unwrap() else { panic!() };
        assert_eq!(outcome.effects, [Effect::Notify("7.0 2 y false".into())]);
    }

    #[test]
    fn the_example_plugins_pass_their_tests() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/plugins");
        for (folder, path) in host::folders(&dir) {
            let summary = testing::run(&path);
            assert!(summary.failed == 0 && summary.passed > 0, "{folder}:\n{}", summary.report);
        }
    }
}
