//! Settings → Agents: the agents one talks to.
//!
//! An agent is a model on someone else's service: its address, the model to
//! ask for, and the key that opens it. The key is kept in the preferences
//! (the file belongs to the user, who may move it to another PC), and is
//! never written to the log.

use crate::app::RustCord;
use crate::style::Theme;
use ::agents::Agent;
use eframe::egui::{self, RichText};

impl RustCord {
    /// The page: the agents that are there, and how to add one.
    pub(crate) fn agents_tab(&mut self, ui: &mut egui::Ui, t: &Theme) {
        super::super::settings::heading(ui, t, "Agents");
        ui.label(
            RichText::new(crate::i18n::tr(
                "An agent is a model you talk to. It is asked the way OpenAI's own API is asked, so most services that call themselves \"compatible\" work.",
            ))
            .color(t.text_muted),
        );
        ui.add_space(12.0);

        if self.prefs.agents.agents.is_empty() {
            ui.label(RichText::new(crate::i18n::tr("No agents yet.")).size(14.0).color(t.text_muted));
            ui.add_space(8.0);
        }

        // Each agent, with its own fields.
        //
        // (The list is worked on in a copy, so the borrow of it doesn't last
        // while the app is being asked to save it.)
        let mut remove = None;
        let mut edited_any = false;
        let mut agents = self.prefs.agents.agents.clone();
        for (index, agent) in agents.iter_mut().enumerate() {
            let mut edited = false;
            ui.group(|ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.label(RichText::new(crate::i18n::tr("Name")).size(13.0).color(t.text_muted));
                    let mut name = agent.name.clone();
                    let response = ui.add(egui::TextEdit::singleline(&mut name).desired_width(200.0));
                    if response.changed() {
                        agent.name = name;
                        edited = true;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                        if super::super::button::Button::critical("Remove").size(super::super::button::Size::Sm).show(ui, t).clicked() {
                            remove = Some(index);
                        }
                    });
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new(crate::i18n::tr("Address")).size(13.0).color(t.text_muted));
                    let mut base = agent.base_url.clone();
                    let response = ui.add(egui::TextEdit::singleline(&mut base).desired_width(280.0).hint_text("https://api.openai.com/v1"));
                    if response.changed() {
                        agent.base_url = base;
                        edited = true;
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new(crate::i18n::tr("Model")).size(13.0).color(t.text_muted));
                    let mut model = agent.model.clone();
                    let response = ui.add(egui::TextEdit::singleline(&mut model).desired_width(280.0).hint_text("gpt-4o"));
                    if response.changed() {
                        agent.model = model;
                        edited = true;
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new(crate::i18n::tr("Key")).size(13.0).color(t.text_muted));
                    let mut key = agent.api_key.clone();
                    // The key is a secret: it is shown as dots until it is
                    // asked for.
                    let response = ui.add(
                        egui::TextEdit::singleline(&mut key)
                            .desired_width(280.0)
                            .password(true)
                            .hint_text("sk-…"),
                    );
                    if response.changed() {
                        agent.api_key = key;
                        edited = true;
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(RichText::new(crate::i18n::tr("Instructions")).size(13.0).color(t.text_muted));
                    let mut prompt = agent.system_prompt.clone();
                    let response = ui.add(egui::TextEdit::multiline(&mut prompt).desired_rows(2).desired_width(280.0));
                    if response.changed() {
                        agent.system_prompt = prompt;
                        edited = true;
                    }
                });
            });
            if edited {
                // (What was typed is kept; it is written back when the list
                // is done, so the borrow of the list doesn't last.)
                edited_any = true;
            }
            ui.add_space(8.0);
        }
        if edited_any || remove.is_some() {
            if let Some(index) = remove {
                agents.remove(index);
            }
            self.prefs.agents.agents.clone_from(&agents);
            self.agents_changed();
        }

        ui.horizontal(|ui| {
            if super::super::button::Button::primary("Add an agent").size(super::super::button::Size::Sm).show(ui, t).clicked() {
                let agent = Agent::new(crate::i18n::tr("New agent"));
                self.prefs.agents.agents.push(agent);
                self.agents_changed();
            }
        });

        // The workspaces of each agent: a node is a conversation, and a
        // conversation begins with a node.
        ui.add_space(16.0);
        super::super::settings::subheading(ui, t, crate::i18n::tr("Workspaces"));
        super::super::settings::note(
            ui,
            t,
            crate::i18n::tr("A workspace is a conversation of its own. It may be nested as deep as you like; a child does not see what its parent was told."),
        );
        // (The list is read in a copy, so the borrow of it doesn't last while
        // the app is being asked to change it.)
        let setup = self.prefs.agents.clone();
        for (index, agent) in setup.agents.iter().enumerate() {
            let roots = setup.roots_of(index);
            if roots.is_empty() {
                continue;
            }
            ui.label(RichText::new(agent.label()).size(14.0).color(t.header_primary));
            for root in roots {
                self.workspace_setting(ui, t, root);
            }
            ui.add_space(6.0);
        }
        ui.horizontal(|ui| {
            if super::super::button::Button::secondary("Add a workspace").size(super::super::button::Size::Sm).show(ui, t).clicked() {
                // Under the first agent that has one, or under the first.
                let agent = self.prefs.agents.agents.len().saturating_sub(1);
                self.prefs.agents.workspaces.push(::agents::Workspace::new(crate::i18n::tr("New workspace"), agent));
                self.agents_changed();
            }
        });
    }

    /// One workspace, with its name and where it hangs.
    fn workspace_setting(&mut self, ui: &mut egui::Ui, t: &Theme, index: usize) {
        // (Read in a copy, so the borrow of it doesn't last while the app is
        // being asked to change it.)
        let Some(node) = self.prefs.agents.workspaces.get(index).cloned() else { return };
        let mut name = node.name.clone();
        let mut path = node.path.clone().unwrap_or_default();
        let depth = self.workspace_depth(index);
        let theme = t.clone();
        ui.horizontal(|ui| {
            ui.add_space(depth as f32 * 16.0);
            ui.label(RichText::new(crate::i18n::tr("Name")).size(12.0).color(theme.text_muted));
            let response = ui.add(egui::TextEdit::singleline(&mut name).desired_width(160.0));
            if response.changed() {
                if let Some(node) = self.prefs.agents.workspaces.get_mut(index) {
                    node.name = name.clone();
                }
                self.agents_changed();
            }
            ui.label(RichText::new(crate::i18n::tr("Folder")).size(12.0).color(theme.text_muted));
            let response = ui.add(egui::TextEdit::singleline(&mut path).desired_width(220.0).hint_text(crate::i18n::tr("(a folder on this PC)")));
            if response.changed() {
                if let Some(node) = self.prefs.agents.workspaces.get_mut(index) {
                    node.path = if path.trim().is_empty() { None } else { Some(path.clone()) };
                }
                self.agents_changed();
            }
        });
        // Its children.
        let children = ::agents::Workspace::children_of(&self.prefs.agents.workspaces, Some(index));
        for child in children {
            self.workspace_setting(ui, t, child);
        }
    }

    /// How deep a node hangs.
    fn workspace_depth(&self, index: usize) -> usize {
        let mut depth = 0;
        let mut parent = self.prefs.agents.workspaces.get(index).and_then(|w| w.parent);
        while let Some(p) = parent {
            depth += 1;
            parent = self.prefs.agents.workspaces.get(p).and_then(|w| w.parent);
            if depth > 32 {
                break;
            }
        }
        depth
    }
}
