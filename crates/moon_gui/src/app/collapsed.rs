//! Folded separators are kept per profile (by separator name), as MO2 keeps them in the
//! profile's `settings.ini`, so a profile opens the way it was left.

use moon_core::ModKind;

use super::App;

impl App {
    /// Fold the separators the profile had folded.
    pub(super) fn restore_collapsed(&mut self) {
        let Some(session) = &self.session else { return };
        let names = session.instance.profile_settings(&session.profile.name).map(|s| s.collapsed).unwrap_or_default();
        let view = &mut self.settings.view;
        view.collapsed.clear();
        view.collapsed.extend(
            session
                .mods()
                .entries()
                .iter()
                .filter(|e| e.kind == ModKind::Separator && names.contains(&e.name))
                .map(|e| e.id),
        );
    }

    /// Store the folded separators of the open profile.
    pub(super) fn save_collapsed(&mut self) {
        let Some(session) = &self.session else { return };
        let (instance, profile) = (&session.instance, &session.profile.name);
        let collapsed: Vec<String> = session
            .mods()
            .entries()
            .iter()
            .filter(|e| self.settings.view.collapsed.contains(&e.id))
            .map(|e| e.name.clone())
            .collect();
        let result = instance.profile_settings(profile).and_then(|mut settings| {
            if settings.collapsed == collapsed {
                return Ok(());
            }
            settings.collapsed = collapsed;
            instance.save_profile_settings(profile, &settings)
        });
        if let Err(e) = result {
            self.error(e.to_string());
        }
    }
}
