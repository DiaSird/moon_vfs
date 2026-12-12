//! Who follows whose mod order, kept for the labels in the status bar and the profile
//! manager. Read from the store when the instance opens and after a profile change: the
//! labels are drawn every frame, the store is not.

use super::App;

/// `(follower, source)` pairs of the open instance.
#[derive(Debug, Default)]
pub(crate) struct Follows(Vec<(String, String)>);

impl Follows {
    /// The profile `name` follows, if any.
    pub(crate) fn source_of(&self, name: &str) -> Option<&str> {
        self.0.iter().find(|(f, _)| f == name).map(|(_, s)| s.as_str())
    }

    /// The profiles that follow `name`.
    pub(crate) fn followers_of<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a str> {
        self.0.iter().filter(move |(_, s)| s == name).map(|(f, _)| f.as_str())
    }
}

impl App {
    pub(super) fn refresh_follows(&mut self) {
        let Some(session) = &self.session else {
            self.follows = Follows::default();
            return;
        };
        let all = session.instance.all_profile_settings().unwrap_or_default();
        let mut pairs: Vec<(String, String)> = all
            .into_iter()
            // A row left behind by a profile no longer listed is not shown.
            .filter(|(name, _)| self.profiles.contains(name))
            .filter_map(|(name, s)| s.follows().map(|from| (name, from.to_owned())))
            .collect();
        pairs.sort_by_cached_key(|(f, _)| f.to_lowercase());
        self.follows = Follows(pairs);
    }
}
