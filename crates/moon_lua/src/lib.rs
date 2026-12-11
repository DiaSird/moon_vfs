//! Lua plugins (see `docs/plugin.md`): one folder per plugin under the home's `plugins`
//! folder, each in its own sandboxed Lua state on one plugin thread.
//!
//! The GUI holds a [`Host`]: it sends calls (a tool, an event, `before_run`) with a
//! [`Snapshot`] of the open instance and gets [`Message`]s back through the callback given
//! at start. What a plugin asks for comes back as [`Effect`]s the GUI applies itself.

mod ctx;
mod host;
mod manifest;
mod sandbox;
pub mod snapshot;

use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
    sync::{Arc, Mutex, PoisonError},
};

use crossbeam_channel::Sender;

use self::host::Job;
pub use self::{
    ctx::{Effect, Level},
    host::Event,
    manifest::{Field, FieldKind, Info, Value, Values},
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
#[derive(Debug, Clone, PartialEq)]
pub enum Message {
    /// The plugins were (re)loaded: read [`Host::plugins`] again.
    Loaded,
    /// A call ended with effects or an error.
    Done(Outcome),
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
}
