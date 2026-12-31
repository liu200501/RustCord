//! The tree of agents and the workspaces under them.
//!
//! The tree is the middle column in Agent mode: the agents, and under each
//! of them the nodes that hang under it. Nodes nest without limit; every
//! node is its own conversation, so a node is also where a conversation is
//! opened.

use crate::app::RustCord;
use crate::style::Theme;
use crate::agents::Setup;
use eframe::egui::{self, pos2, Align2, Rect, RichText, Sense, Vec2};

/// The height of a row.
const ROW: f32 = 28.0;
/// How far a level is indented.
const INDENT: f32 = 14.0;
/// The icons a node may be given.
const ICONS: [&str; 6] = ["🤖", "💬", "📁", "📝", "🧠", "🛠"];

impl RustCord {
    /// The tree: the agents, and under each the nodes.
    pub(super) fn agent_tree(&mut self, ui: &mut egui::Ui, t: &Theme) {
        let setup = self.prefs.agents.clone();
        if setup.agents.is_empty() {
            self.no_agents_yet(ui, t);
            return;
        }
        let mut scroll = egui::ScrollArea::vertical().id_salt("rustcord-agent-tree").auto_shrink([false, false]);
        scroll.show(ui, |ui| {
            for (index, agent) in setup.named_agents() {
                let roots = setup.roots_of(index);
                let open = self.agent_open.contains(&index);
                self.agent_row(ui, t, index, agent, !roots.is_empty(), open);
                if open {
                    for root in roots {
                        self.workspace_row(ui, t, &setup, root, 0);
                    }
                }
            }
            ui.add_space(8.0);
            if super::super::button::Button::secondary("Add an agent").size(super::super::button::Size::Sm).show(ui, t).clicked() {
                self.add_agent();
            }
        });
    }

    /// The row of an agent: its icon, its name, and how many nodes hang
    /// under it.
    fn agent_row(&mut self, ui: &mut egui::Ui, t: &Theme, index: usize, agent: &crate::agents::Agent, has_children: bool, open: bool) {
        let row = ui.allocate_exact_size(Vec2::new(ui.available_width(), ROW), Sense::click());
        let resp = row.response;
        let rect = resp.rect;
        if resp.clicked() {
            if has_children {
                if !self.agent_open.remove(&index) {
                    self.agent_open.insert(index);
                }
            }
        }
        let hovered = resp.hovered();
        if hovered {
            ui.painter().rect_filled(rect, 4.0, t.bg_hover);
        }
        let icon = agent.icon.clone().unwrap_or_else(|| "🤖".to_string());
        ui.painter().text(pos2(rect.left() + 8.0, rect.center().y), Align2::LEFT_CENTER, icon, crate::style::medium(15.0), t.header_primary);
        let name = agent.label().to_string();
        let name_galley = ui.painter().layout_no_wrap(name, crate::style::medium(15.0), t.header_primary);
        let mut x = rect.left() + 8.0 + 20.0;
        // The triangle that says whether the agent's nodes are shown.
        if has_children {
            let arrow = if open { "▾" } else { "▸" };
            ui.painter().text(pos2(x, rect.center().y), Align2::LEFT_CENTER, arrow, crate::style::medium(13.0), t.text_muted);
            x += 16.0;
        }
        ui.painter().galley(pos2(x, rect.center().y - name_galley.size().y / 2.0), name_galley, t.header_primary);
        // The model it asks for, in muted letters, if it is set.
        if !agent.model.is_empty() {
            let model = agent.model.clone();
            let model_galley = ui.painter().layout_no_wrap(model, crate::style::medium(12.0), t.text_muted);
            let model_x = rect.right() - model_galley.size().x - 8.0;
            if model_x > x + name_galley.size().x + 8.0 {
                ui.painter().galley(pos2(model_x, rect.center().y - model_galley.size().y / 2.0), model_galley, t.text_muted);
            }
        }
    }

    /// The row of a node, and (when it is open) the rows under it.
    fn workspace_row(&mut self, ui: &mut egui::Ui, t: &Theme, setup: &Setup, index: usize, depth: usize) {
        let Some(node) = setup.workspaces.get(index) else { return };
        let children = crate::agents::Workspace::children_of(&setup.workspaces, Some(index));
        let open = self.workspace_open.contains(&index);
        let selected = setup.open == Some(index);

        let row = ui.allocate_exact_size(Vec2::new(ui.available_width(), ROW), Sense::click());
        let resp = row.response;
        let rect = resp.rect;
        if resp.clicked() {
            self.prefs.agents.open = Some(index);
            crate::features::save_prefs(self.config_dir.as_deref(), &self.prefs);
            self.open_workspace = Some(index);
        }
        // A little triangle before the name, for a node that has children.
        let mut x = rect.left() + 8.0 + depth as f32 * INDENT;
        if !children.is_empty() {
            let arrow = if open { "▾" } else { "▸" };
            ui.painter().text(pos2(x, rect.center().y), Align2::LEFT_CENTER, arrow, crate::style::medium(13.0), t.text_muted);
            x += 16.0;
        }
        let icon = if node.path.is_some() { "📁" } else { ICONS[(index + 1) % ICONS.len()] };
        ui.painter().text(pos2(x, rect.center().y), Align2::LEFT_CENTER, icon, crate::style::medium(14.0), t.text_muted);
        x += 20.0;
        let name = node.label().to_string();
        let color = if selected { t.header_primary } else { t.interactive_normal };
        let galley = ui.painter().layout_no_wrap(name, crate::style::medium(14.0), color);
        ui.painter().galley(pos2(x, rect.center().y - galley.size().y / 2.0), galley, color);
        if selected {
            // The open node is the one with a bar beside it.
            let bar = Rect::from_min_size(pos2(rect.left() + 2.0, rect.top() + 4.0), Vec2::new(3.0, rect.height() - 8.0));
            ui.painter().rect_filled(bar, 1.5, t.accent);
        }
        if open {
            for child in children {
                self.workspace_row(ui, t, setup, child, depth + 1);
            }
        }
    }

    /// What is said when there is no agent yet.
    fn no_agents_yet(&mut self, ui: &mut egui::Ui, t: &Theme) {
        ui.add_space(16.0);
        ui.label(RichText::new(crate::i18n::tr("No agents yet.")).size(14.0).color(t.text_muted));
        ui.add_space(4.0);
        ui.label(
            RichText::new(crate::i18n::tr("An agent is a model you talk to. Add one in Settings, then give it a workspace to work in."))
                .size(12.0)
                .color(t.text_muted),
        );
        ui.add_space(12.0);
        if super::super::button::Button::primary("Add an agent").size(super::super::button::Size::Sm).show(ui, t).clicked() {
            self.add_agent();
        }
    }
}
