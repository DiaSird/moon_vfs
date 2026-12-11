//! Settings → Nexus, laid out as MO2's tab: the account and the requests left side by side,
//! then the connection. Logging in is by personal API key only: MO2's browser login needs an
//! application registered with Nexus.

use egui::{Grid, RichText, TextEdit, Ui};
use egui_glass::{Button, Palette, widgets};
use moon_i18n::t;
use moon_nexus::RateLimit;

use crate::app::App;

/// Where a user makes or copies the key.
const KEYS_PAGE: &str = "https://www.nexusmods.com/settings/api-keys";

impl App {
    pub(super) fn nexus_tab(&mut self, ui: &mut Ui) {
        let p = Palette::get(ui.ctx());
        let limit = self.nexus.client.as_ref().map(moon_nexus::Client::rate_limit).unwrap_or_default();
        ui.columns(2, |cols| {
            widgets::section_label(&mut cols[0], "NEXUS ACCOUNT");
            widgets::card(&mut cols[0], |ui| account(ui, &p, self.nexus.user.as_ref()));
            widgets::section_label(&mut cols[1], "STATISTICS");
            widgets::card(&mut cols[1], |ui| statistics(ui, limit));
        });
        widgets::section_label(ui, t("ui.connection"));
        widgets::card(ui, |ui| self.connection(ui, &p));
    }

    fn connection(&mut self, ui: &mut Ui, p: &Palette) {
        if self.nexus.user.is_some() {
            let mut logout = false;
            ui.horizontal(|ui| {
                widgets::dot(ui, p.ok, false);
                ui.label(t("ui.connected"));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    logout = ui.add(Button::new(t("ui.disconnect_from_nexus")).small()).clicked();
                });
            });
            note(ui, p, "The key is kept in the system's credential store; disconnecting removes it.");
            if logout {
                self.nexus_logout();
            }
            return;
        }
        note(
            ui,
            p,
            "Paste your personal API key. It is kept in the system's credential store \
             (Credential Manager, Keychain, Secret Service), not in moon_vfs' files.",
        );
        ui.add_space(4.0);
        let mut connect = false;
        let mut import = false;
        ui.horizontal(|ui| {
            let edit = TextEdit::singleline(&mut self.nexus.key_input)
                .password(true)
                .hint_text(t("ui.api_key"))
                .desired_width((ui.available_width() - 190.0).max(120.0));
            let response = ui.add_enabled(!self.nexus.checking, edit);
            connect = response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let ready = !self.nexus.checking && !self.nexus.key_input.trim().is_empty();
            connect |= ui.add_enabled(ready, Button::new(t("ui.connect")).small().primary()).clicked();
            if ui.add(Button::new(t("ui.get_a_key")).small().ghost()).on_hover_text(KEYS_PAGE).clicked() {
                let _ = open::that_detached(KEYS_PAGE);
            }
        });
        if cfg!(windows) {
            let button = Button::new(t("ui.use_mo2_s_key")).small();
            import = ui
                .add_enabled(!self.nexus.checking, button)
                .on_hover_text(t("ui.copy_the_key_mo2_keeps_in_the_credential_manager"))
                .clicked();
        }
        if self.nexus.checking {
            ui.horizontal(|ui| {
                ui.add(egui::Spinner::new().size(12.0));
                ui.label(RichText::new(t("ui.checking_the_key")).size(11.5).color(p.text2));
            });
        } else if let Some(error) = &self.nexus.error {
            ui.label(RichText::new(error).size(11.5).color(p.danger));
        }
        if connect {
            self.nexus_connect();
        }
        if import {
            self.nexus_import_mo2();
        }
    }
}

fn account(ui: &mut Ui, p: &Palette, user: Option<&moon_nexus::User>) {
    Grid::new("nexus_account").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
        let dash = || "—".to_owned();
        ui.label(RichText::new(t("ui.user_id")).color(p.text2));
        ui.label(user.map_or_else(dash, |u| u.user_id.to_string()));
        ui.end_row();
        ui.label(RichText::new(t("ui.name")).color(p.text2));
        ui.label(user.map_or_else(dash, |u| u.name.clone()));
        ui.end_row();
        ui.label(RichText::new(t("ui.account")).color(p.text2));
        match user {
            Some(u) => {
                let (tier, color) = if u.is_premium {
                    ("Premium", p.warn)
                } else if u.is_supporter {
                    ("Supporter", p.accent)
                } else {
                    ("Free", p.text3)
                };
                widgets::badge(ui, tier, color);
            }
            None => {
                ui.label(RichText::new(t("ui.not_connected")).color(p.text3));
            }
        }
        ui.end_row();
    });
}

fn statistics(ui: &mut Ui, limit: RateLimit) {
    let p = Palette::get(ui.ctx());
    let shown = |left: Option<u32>, max: Option<u32>| match (left, max) {
        (Some(left), Some(max)) => format!("{left}/{max}"),
        (Some(left), None) => left.to_string(),
        _ => "—".to_owned(),
    };
    Grid::new("nexus_stats").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
        ui.label(RichText::new(t("ui.daily_requests")).color(p.text2));
        ui.label(shown(limit.daily, limit.daily_limit));
        ui.end_row();
        ui.label(RichText::new(t("ui.hourly_requests")).color(p.text2));
        ui.label(shown(limit.hourly, limit.hourly_limit));
        ui.end_row();
        // The same height as the account card beside it.
        ui.label("");
        ui.end_row();
    });
}

fn note(ui: &mut Ui, p: &Palette, text: &str) {
    ui.label(RichText::new(text).size(11.5).color(p.text3));
}
