//! Agent mode: the tree of agents and their workspaces, and the
//! conversation with one of them.
//!
//! Discord's own side stays where it is (the server rail on the left); the
//! column that holds the channels holds the tree in this mode, and the chat
//! holds the conversation.

pub(crate) mod chat;
pub(crate) mod settings;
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

    /// The agents changed: the preferences are saved, and the network thread
    /// is told (it asks on the agents' behalf).
    pub(crate) fn agents_changed(&mut self) {
        crate::features::save_prefs(self.config_dir.as_deref(), &self.prefs);
        self.backend.set_agents(self.prefs.agents.clone(), self.config_dir.clone());
    }

    /// A piece of an agent's answer, as it arrives.
    pub(crate) fn agent_piece(&mut self, workspace: usize, text: &str) {
        match &mut self.agent_answer {
            Some((node, answer)) if *node == workspace => answer.push_str(text),
            _ => self.agent_answer = Some((workspace, text.to_string())),
        }
        self.ctx.request_repaint();
    }

    /// The agent's answer is over.
    pub(crate) fn agent_done(&mut self, workspace: usize, error: Option<String>) {
        let answer = self.agent_answer.take().filter(|(node, _)| *node == workspace).map(|(_, text)| text);
        let node = self.prefs.agents.workspaces.get(workspace).map(|w| (w.agent, workspace));
        if let Some((agent, workspace)) = node {
            let mut session = crate::agents::Session::open(self.config_dir.as_deref(), agent, workspace);
            if let Some(text) = answer.filter(|t| !t.trim().is_empty()) {
                session.push(crate::agents::Turn::new(crate::agents::Role::It, &text));
            }
            if let Some(error) = &error {
                session.push(crate::agents::Turn::failed(crate::agents::Role::It, "", error));
                self.agent_error = Some((workspace, error.clone()));
                log::warn!("agent: the answer failed: {error}");
            }
        }
        self.ctx.request_repaint();
    }

    /// Sends what was written to the agent.
    pub(crate) fn send_to_agent(&mut self) {
        let Some(workspace) = self.prefs.agents.open else { return };
        let text = std::mem::take(&mut self.agent_input);
        if text.trim().is_empty() {
            return;
        }
        // What was said is kept, so the thread is there next time.
        let mut session = crate::agents::Session::open(self.config_dir.as_deref(), self.prefs.agents.workspaces[workspace].agent, workspace);
        session.push(crate::agents::Turn::new(crate::agents::Role::Me, &text));
        self.agent_error = None;
        self.agent_answer = None;
        // The network thread does the asking.
        self.backend.send(crate::backend::Command::AgentSend { workspace, text });
        self.ctx.request_repaint();
    }
}
