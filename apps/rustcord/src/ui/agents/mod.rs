//! Agent mode: the tree of agents and their workspaces, and the
//! conversation with one of them.
//!
//! Discord's own side stays where it is (the server rail on the left); the
//! column that holds the channels holds the tree in this mode, and the chat
//! holds the conversation.

pub(crate) mod chat;
pub(crate) mod tree;

use crate::app::{Mode, RustCord};
use crate::style::Theme;
use eframe::egui;

impl RustCord {
    /// The switch at the top of the column: Discord or Agent.
    pub(super) fn mode_switcher(&mut self, ui: &mut egui::Ui, t: &Theme) {
        ui.horizontal(|ui| {
            let discord = self.mode == Mode::Discord;
            let (a, b) = if discord { (Mode::Discord, Mode::Agents) } else { (Mode::Agents, Mode::Discord) };
            let (label_a, label_b) = if discord {
                (crate::i18n::tr("Discord"), crate::i18n::tr("Agent"))
            } else {
                (crate::i18n::tr("Agent"), crate::i18n::tr("Discord"))
            };
            if super::button::Button::primary(label_a).size(super::button::Size::Sm).show(ui, t).clicked() {
                self.mode = a;
            }
            if super::button::Button::secondary(label_b).size(super::button::Size::Sm).show(ui, t).clicked() {
                self.mode = b;
                self.switched_mode();
            }
        });
    }

    /// What changes when the mode is switched.
    pub(super) fn switched_mode(&mut self) {
        // The tree is drawn afresh; what was open in the other mode is kept
        // (each mode has its own), but the scroll of the tree is not.
        log::info!("mode: {}", if self.mode == Mode::Agents { "agent" } else { "discord" });
    }

    /// The column of Agent mode: the tree, with the switcher above it.
    pub(super) fn agent_sidebar(&mut self, ui: &mut egui::Ui, t: &Theme) {
        ui.add_space(4.0);
        self.mode_switcher(ui, t);
        ui.add_space(6.0);
        ui.separator();
        self.agent_tree(ui, t);
    }

    /// The middle of Agent mode: the conversation.
    pub(super) fn agent_main(&mut self, ui: &mut egui::Ui, t: &Theme) {
        self.agent_chat(ui, t);
    }

    /// A new agent, with a name nobody chose yet.
    pub(super) fn add_agent(&mut self) {
        let mut agent = crate::agents::Agent::new("");
        agent.name = crate::i18n::tr("New agent").to_string();
        self.prefs.agents.agents.push(agent);
        crate::features::save_prefs(self.config_dir.as_deref(), &self.prefs);
    }
}
