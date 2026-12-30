//! The proxy RustCord's connections go through, and where it is set.
//!
//! Two places offer it, and both write the same thing (the preferences, see
//! `crate::features::LocalPrefs`):
//!
//! - here, above the login page, so the proxy can be given **before** the
//!   program reaches Discord at all. A proxy that is only in the settings
//!   would leave the user stuck: the page that says "you need a proxy" is
//!   behind the proxy that isn't set yet.
//! - Settings → Network, for changing it later.
//!
//! Everything RustCord sends goes through the proxy: Discord's API, the
//! pictures and themes, the plugin registry, the translations, the updates,
//! and the login page's own files (the embedded browser fetches those by
//! itself, so it is told the proxy too).
//!
//! The login page is a window of its own, so nothing can be drawn over it:
//! the gear and the panel take a band at the top of the window, and the page
//! starts below it.

use super::button::{Button, Size};
use crate::app::RustCord;
use crate::style::Theme;
use eframe::egui::{self, Rect, RichText, UiBuilder};

/// The gear's row.
pub(super) const GEAR_H: f32 = 30.0;
/// The panel, when it is open.
pub(super) const PANEL_H: f32 = 214.0;

/// Whether the proxy is on and has an address to use.
pub(super) fn in_use(prefs: &crate::features::LocalPrefs) -> bool {
    prefs.proxy_enabled && !prefs.proxy_url.trim().is_empty()
}

impl RustCord {
    /// The panel: a switch, the address, and what to do with it.
    ///
    /// `message` says what happened when the user last pressed a button
    /// there (the address was refused, the proxy was tried).
    pub(super) fn network_panel(&mut self, ui: &mut egui::Ui, t: &Theme, message: &mut Option<String>) {
        ui.horizontal(|ui| {
            let mut on = self.prefs.proxy_enabled;
            let mut changed = false;
            ui.label(RichText::new(crate::i18n::tr("Use a proxy")).size(14.0).color(t.header_primary));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                if super::toggle_switch(ui, &mut on, t) {
                    changed = true;
                }
            });
            if changed {
                self.prefs.proxy_enabled = on;
            }
        });
        ui.add_space(6.0);
        let mut url = self.prefs.proxy_url.clone();
        ui.add(egui::TextEdit::singleline(&mut url).desired_width(ui.available_width().min(520.0)).hint_text("http://127.0.0.1:7890"));
        ui.add_space(2.0);
        ui.label(
            RichText::new(crate::i18n::tr("The address, with its scheme: http://127.0.0.1:7890 or socks5://127.0.0.1:1080"))
                .size(12.0)
                .color(t.text_muted),
        );
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if Button::primary(crate::i18n::tr("Save")).size(Size::Sm).show(ui, t).clicked() {
                let wanted = if self.prefs.proxy_enabled && !url.trim().is_empty() { Some(url.trim().to_string()) } else { None };
                match discord::proxy::set(wanted.as_deref()) {
                    Ok(()) => {
                        self.prefs.proxy_url = url.trim().to_string();
                        *message = None;
                        crate::features::apply_proxy(&self.prefs);
                        self.save_prefs();
                        // The login page was made with the old proxy (or
                        // without one): it is made again with the new one.
                        self.retire_login_view();
                    }
                    Err(e) => *message = Some(e),
                }
            }
            ui.add_space(8.0);
            if Button::secondary(crate::i18n::tr("Test")).size(Size::Sm).show(ui, t).clicked() {
                *message = Some(self.test_proxy());
            }
        });
        if let Some(text) = message {
            ui.add_space(6.0);
            ui.label(RichText::new(text).size(13.0).color(t.text_muted));
        }
    }

    /// The little gear, in the band above the login page, and the panel it
    /// opens below it.
    ///
    /// The band is a band: the login page starts below it (the page is a
    /// window of its own, and nothing can be drawn over it).
    pub(super) fn network_band(&mut self, ui: &mut egui::Ui, t: &Theme, rect: Rect, open: bool, message: &mut Option<String>) {
        let gear = Rect::from_min_size(rect.min, egui::vec2(rect.width(), GEAR_H));
        ui.allocate_new_ui(UiBuilder::new().max_rect(gear), |ui| {
            ui.horizontal(|ui| {
                ui.add_space(6.0);
                let resp = super::button::icon_button(ui, t, crate::style::icon::SETTINGS, Size::Sm, "Network settings");
                if resp.clicked() {
                    self.login.network_open = !open;
                }
                if in_use(&self.prefs) {
                    // (A proxy is on: the gear says so, so it is seen at a glance.)
                    ui.label(RichText::new(crate::i18n::tr("Proxy on")).size(12.0).color(t.text_muted));
                }
            });
        });
        if !open {
            return;
        }
        let panel = Rect::from_min_size(gear.max, egui::vec2(rect.width(), PANEL_H));
        ui.allocate_new_ui(UiBuilder::new().max_rect(panel), |ui| {
            egui::ScrollArea::vertical().id_salt("rustcord-network-panel").auto_shrink([false, false]).show(ui, |ui| {
                self.network_panel(ui, t, message);
            });
        });
    }

    /// Whether the proxy can be reached: a request to Discord's API through
    /// it, and what it answered.
    fn test_proxy(&self) -> String {
        let client = discord::http::plain_client();
        let url = discord::http::API_BASE.to_string() + "/users/@me";
        // (A request without a login answers 401, which still means the
        // proxy carried it there and back.)
        let answer = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .ok()
            .and_then(|rt| rt.block_on(async { client.get(url).timeout(std::time::Duration::from_secs(20)).send().await.ok() }));
        match answer {
            Some(resp) => {
                let status = resp.status();
                if status.is_success() || status.as_u16() == 401 {
                    crate::i18n::trf("The proxy works (Discord answered {status}).", &[("status", &status.to_string())])
                } else {
                    crate::i18n::trf("The proxy answered {status}.", &[("status", &status.to_string())])
                }
            }
            None => crate::i18n::tr("The proxy couldn't be reached.").to_string(),
        }
    }
}
