//! Settings → Nexus, laid out as MO2's tab: the account and the requests left side by side,
//! then the connection. Logging in is by personal API key only: MO2's browser login needs an
//! application registered with Nexus.

use egui::{Grid, RichText, TextEdit, Ui};
use egui_glass::{Button, Palette, widgets};
use moon_i18n::{k, t, tf};
use moon_nexus::RateLimit;

use crate::app::App;

/// Where a user makes or copies the key.
const KEYS_PAGE: &str = "https://www.nexusmods.com/settings/api-keys";

impl App {
    pub(super) fn nexus_tab(&mut self, ui: &mut Ui) {
        let p = Palette::get(ui.ctx());
        let limit = self.nexus.client.as_ref().map(moon_nexus::Client::rate_limit).unwrap_or_default();
        ui.columns(2, |cols| {
            widgets::section_label(&mut cols[0], t(k::nexus::ACCOUNT_TITLE));
            widgets::card(&mut cols[0], |ui| account(ui, &p, self.nexus.user.as_ref()));
            widgets::section_label(&mut cols[1], t(k::nexus::STATISTICS));
            widgets::card(&mut cols[1], |ui| statistics(ui, limit));
        });
        widgets::section_label(ui, t(k::nexus::CONNECTION));
        widgets::card(ui, |ui| self.connection(ui, &p));
        widgets::section_label(ui, t(k::nexus::HANDLER_TITLE));
        widgets::card(ui, |ui| self.nxm_handler(ui, &p));
    }

    /// Who opens `nxm://` links, and the button to make it us.
    fn nxm_handler(&mut self, ui: &mut Ui, p: &Palette) {
        // Read once per showing of the tab, not every frame (a registry or process call).
        let current = self.nexus.handler.get_or_insert_with(|| moon_nexus::handler::current().ok().flatten());
        let ours = std::env::current_exe().is_ok_and(|exe| moon_nexus::handler::is_registered(&exe));
        ui.horizontal(|ui| {
            let (color, text) = match current {
                _ if ours => (p.ok, tf(k::nexus::HANDLER_OURS, &[("app", crate::APP_NAME)])),
                Some(command) => (p.warn, tf(k::nexus::HANDLER_OTHER, &[("command", command)])),
                None => (p.text3, t(k::nexus::HANDLER_NONE).to_owned()),
            };
            widgets::dot(ui, color, false);
            ui.label(text);
        });
        note(ui, p, t(k::nexus::HANDLER_HINT));
        if !ours
            && ui
                .add(Button::new(tf(k::nexus::HANDLER_BUTTON, &[("app", crate::APP_NAME)])).small().primary())
                .clicked()
        {
            self.register_nxm_handler();
            self.nexus.handler = None;
        }
    }

    fn connection(&mut self, ui: &mut Ui, p: &Palette) {
        if self.nexus.user.is_some() {
            let mut logout = false;
            ui.horizontal(|ui| {
                widgets::dot(ui, p.ok, false);
                ui.label(t(k::nexus::CONNECTED));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    logout = ui.add(Button::new(t(k::nexus::DISCONNECT_FROM_NEXUS)).small()).clicked();
                });
            });
            note(ui, p, t(k::nexus::NEXUS_KEY_NOTE));
            if logout {
                self.nexus_logout();
            }
            return;
        }
        note(ui, p, &tf(k::nexus::PASTE_KEY_NOTE, &[("app", crate::APP_NAME)]));
        ui.add_space(4.0);
        let mut connect = false;
        let mut import = false;
        ui.horizontal(|ui| {
            let edit = TextEdit::singleline(&mut self.nexus.key_input)
                .password(true)
                .hint_text(t(k::nexus::API_KEY))
                .desired_width((ui.available_width() - 190.0).max(120.0));
            let response = ui.add_enabled(!self.nexus.checking, edit);
            connect = response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            let ready = !self.nexus.checking && !self.nexus.key_input.trim().is_empty();
            connect |= ui.add_enabled(ready, Button::new(t(k::nexus::CONNECT)).small().primary()).clicked();
            if ui.add(Button::new(t(k::nexus::GET_A_KEY)).small().ghost()).on_hover_text(KEYS_PAGE).clicked() {
                let _ = open::that_detached(KEYS_PAGE);
            }
        });
        if cfg!(windows) {
            let button = Button::new(t(k::nexus::USE_MO2_S_KEY)).small();
            import = ui
                .add_enabled(!self.nexus.checking, button)
                .on_hover_text(t(k::nexus::COPY_THE_KEY_MO2_KEEPS_IN_THE_CREDENTIAL_MANAGER))
                .clicked();
        }
        if self.nexus.checking {
            ui.horizontal(|ui| {
                ui.add(egui::Spinner::new().size(12.0));
                ui.label(RichText::new(t(k::nexus::CHECKING_THE_KEY)).size(11.5).color(p.text2));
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
        ui.label(RichText::new(t(k::nexus::USER_ID)).color(p.text2));
        ui.label(user.map_or_else(dash, |u| u.user_id.to_string()));
        ui.end_row();
        ui.label(RichText::new(t(k::common::NAME)).color(p.text2));
        ui.label(user.map_or_else(dash, |u| u.name.clone()));
        ui.end_row();
        ui.label(RichText::new(t(k::nexus::ACCOUNT)).color(p.text2));
        match user {
            Some(u) => {
                let (tier, color) = if u.is_premium {
                    (t(k::nexus::TIER_PREMIUM), p.warn)
                } else if u.is_supporter {
                    (t(k::nexus::TIER_SUPPORTER), p.accent)
                } else {
                    (t(k::nexus::TIER_FREE), p.text3)
                };
                widgets::badge(ui, tier, color);
            }
            None => {
                ui.label(RichText::new(t(k::nexus::NOT_CONNECTED)).color(p.text3));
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
        ui.label(RichText::new(t(k::nexus::DAILY_REQUESTS)).color(p.text2));
        ui.label(shown(limit.daily, limit.daily_limit));
        ui.end_row();
        ui.label(RichText::new(t(k::nexus::HOURLY_REQUESTS)).color(p.text2));
        ui.label(shown(limit.hourly, limit.hourly_limit));
        ui.end_row();
        // The same height as the account card beside it.
        ui.label("");
        ui.end_row();
    });
}

fn note(ui: &mut Ui, p: &Palette, text: &str) {
    // Wrapped: the window's sizing pass would otherwise widen it to the longest note.
    ui.add(egui::Label::new(RichText::new(text).size(11.5).color(p.text3)).wrap());
}
