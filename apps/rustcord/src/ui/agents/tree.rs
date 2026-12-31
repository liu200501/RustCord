//! The tree of agents and the workspaces under them.
//!
//! The tree is the middle column in Agent mode: the agents, and under each
//! of them the nodes that hang under it. Nodes nest without limit; every
//! node is its own conversation, so a node is also where a conversation is
//! opened.
//!
//! A node may be **dragged** onto another one, and becomes its child. The
//! pointer's place is shown while it is dragged, so it is clear where it
//! will land. (egui has no way of dropping things onto each other, so this
//! is done here: the node that is dragged is remembered, and the row under
//! the pointer is the one it will hang under.)

use crate::app::RustCord;
use crate::style::Theme;
use ::agents::Setup;
use eframe::egui::{self, pos2, vec2, Align2, Rect, RichText, Sense, Vec2};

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
        // The row under the pointer, while a node is dragged.
        let mut over: Option<usize> = None;
        egui::ScrollArea::vertical().id_salt("rustcord-agent-tree").auto_shrink([false, false]).show(ui, |ui| {
            for (index, agent) in setup.named_agents() {
                let roots = setup.roots_of(index);
                let open = self.agent_open.contains(&index);
                self.agent_row(ui, t, index, agent, !roots.is_empty(), open);
                if open {
                    for root in roots {
                        over = self.workspace_row(ui, t, &setup, root, 0, over);
                    }
                }
            }
            ui.add_space(8.0);
            if super::super::button::Button::secondary("Add an agent").size(super::super::button::Size::Sm).show(ui, t).clicked() {
                self.add_agent();
            }
        });
        // Where a dragged node lands.
        self.finish_drag(over);
        self.agent_menu_ui(ui, t);
    }

    /// The row of an agent: its icon, its name, and how many nodes hang
    /// under it.
    fn agent_row(&mut self, ui: &mut egui::Ui, t: &Theme, index: usize, agent: &::agents::Agent, has_children: bool, open: bool) {
        let (_, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), ROW), Sense::click());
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
        let name_width = name_galley.size().x;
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
            if model_x > x + name_width + 8.0 {
                ui.painter().galley(pos2(model_x, rect.center().y - model_galley.size().y / 2.0), model_galley, t.text_muted);
            }
        }
    }

    /// The row of a node, and (when it is open) the rows under it.
    ///
    /// Returns the node the pointer is on, if a node is being dragged.
    fn workspace_row(&mut self, ui: &mut egui::Ui, t: &Theme, setup: &Setup, index: usize, depth: usize, mut over: Option<usize>) -> Option<usize> {
        let Some(node) = setup.workspaces.get(index) else { return over };
        let children = ::agents::Workspace::children_of(&setup.workspaces, Some(index));
        let open = self.workspace_open.contains(&index);
        let selected = setup.open == Some(index);

        let (_, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), ROW), Sense::click_and_drag());
        let rect = resp.rect;
        if resp.clicked() {
            self.prefs.agents.open = Some(index);
            crate::features::save_prefs(self.config_dir.as_deref(), &self.prefs);
            self.open_workspace = Some(index);
        }
        if resp.drag_started() {
            self.agent_drag = Some(index);
        }
        // The node the pointer is on, while something is dragged.
        let under = if self.agent_drag.is_some() && rect.contains(pointer_at(ui)) { Some(index) } else { over };

        // The row that is being dragged on: it follows the pointer.
        if self.agent_drag == Some(index) {
            let pointer = pointer_at(ui);
            let name = node.label().to_string();
            let galley = ui.painter().layout_no_wrap(name, crate::style::medium(14.0), t.header_primary);
            let at = pos2(pointer.x + 12.0, pointer.y + 8.0);
            ui.painter().rect_filled(Rect::from_min_size(at, galley.size() + vec2(16.0, 8.0)), 4.0, t.bg_floating);
            ui.painter().galley(at + vec2(8.0, 4.0), galley, t.header_primary);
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
        // The row a dragged node would land on: a line above it.
        if under == Some(index) && self.agent_drag != Some(index) {
            let line = Rect::from_min_size(pos2(rect.left() + 8.0 + depth as f32 * INDENT, rect.top()), vec2(rect.width() - 24.0, 2.0));
            ui.painter().rect_filled(line, 1.0, t.accent);
        }
        // The menu of the node (right click).
        if resp.context_menu_opened() {
            self.agent_menu = Some((index, pointer_at(ui)));
        }
        if open {
            for child in children {
                over = self.workspace_row(ui, t, setup, child, depth + 1, over);
            }
        }
        over
    }
    /// Where a dragged node lands: it hangs under the node the pointer was
    /// on (or at the top of its agent, if it was let go on nothing).
    fn finish_drag(&mut self, over: Option<usize>) {
        let Some(dragged) = self.agent_drag.take() else { return };
        // Still being dragged: it is put back, to be looked at again.
        let ctx = self.ctx.clone();
        if !ui_released(&ctx) {
            self.agent_drag = Some(dragged);
            return;
        }
        let Some(target) = over else { return };
        // A node cannot hang under itself, nor under one of its own
        // children (that would be a loop).
        if target == dragged || ::agents::Workspace::descendants_of(&self.prefs.agents.workspaces, dragged).contains(&target) {
            return;
        }
        if let Some(node) = self.prefs.agents.workspaces.get_mut(dragged) {
            node.parent = Some(target);
        }
        // The node's own children come with it.
        self.agents_changed();
    }

    /// The menu of a node: what may be done with it.
    fn agent_menu_ui(&mut self, ui: &mut egui::Ui, t: &Theme) {
        let Some((index, at)) = self.agent_menu else { return };
        let popup = egui::Id::new(("rustcord-agent-menu", index));
        let mut rename = false;
        let mut remove = false;
        let mut export = false;
        // The popup hangs from the place the menu was opened at, so it is
        // The popup hangs where the menu was opened, so it is drawn as a
        // little window there (egui has no way of dropping things onto each
        // other, so the menu is a window of its own).
        let ctx = ui.ctx().clone();
        let theme = t.clone();
        egui::Area::new(popup).fixed_pos(at).order(egui::Order::Foreground).show(&ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                ui.set_min_width(180.0);
                if super::super::button::Button::secondary("Rename").size(super::super::button::Size::Sm).show(ui, &theme).clicked() {
                    rename = true;
                }
                if super::super::button::Button::secondary("Export as Markdown").size(super::super::button::Size::Sm).show(ui, &theme).clicked() {
                    export = true;
                }
                if super::super::button::Button::critical("Remove").size(super::super::button::Size::Sm).show(ui, &theme).clicked() {
                    remove = true;
                }
            });
        });
        if rename {
            self.agent_menu = None;
            self.rename_workspace(index);
        }
        if export {
            self.agent_menu = None;
            self.export_workspace(index);
        }
        if remove {
            self.agent_menu = None;
            self.remove_workspace(index);
        }
    }

    /// A new name for a node, asked for in a small window.
    fn rename_workspace(&mut self, index: usize) {
        let Some(node) = self.prefs.agents.workspaces.get(index) else { return };
        // The window stays open while it is being typed in, so what is typed
        // is kept here, not in a local.
        let mut name = self.agent_rename.as_ref().filter(|(node, _)| *node == index).map(|(_, name)| name.clone()).unwrap_or_else(|| node.name.clone());
        self.agent_rename = Some((index, name.clone()));
        let theme = self.theme.clone();
        let ctx = self.ctx.clone();
        let mut done = false;
        let mut cancel = false;
        let mut open = true;
        egui::Window::new(crate::i18n::tr("Rename")).open(&mut open).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0]).show(&ctx, |ui| {
            ui.add(egui::TextEdit::singleline(&mut name).desired_width(240.0));
            ui.horizontal(|ui| {
                if super::super::button::Button::primary("Save").size(super::super::button::Size::Sm).show(ui, &theme).clicked() {
                    done = true;
                }
                if super::super::button::Button::secondary("Cancel").size(super::super::button::Size::Sm).show(ui, &theme).clicked() {
                    cancel = true;
                }
            });
        });
        // What was typed is kept, so it is still there next frame.
        self.agent_rename = Some((index, name.clone()));
        if done {
            if let Some(node) = self.prefs.agents.workspaces.get_mut(index) {
                node.name = name;
            }
            self.agent_rename = None;
            self.agents_changed();
        }
        if cancel {
            self.agent_rename = None;
        }
    }

    /// Keeps a node's conversation as a Markdown file, where the user says.
    fn export_workspace(&mut self, index: usize) {
        let Some(node) = self.prefs.agents.workspaces.get(index) else { return };
        let title = node.label().to_string();
        let session = ::agents::Session::open(self.config_dir.as_deref(), node.agent, index);
        if session.is_empty() {
            self.toast(crate::i18n::tr("Nothing to export yet.").to_string(), true);
            return;
        }
        let text = session.to_markdown(&title);
        let name = format!("{}.md", title.replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], "-"));
        let Some(path) = crate::file_dialog::new().set_title(crate::i18n::tr("Export the conversation")).set_file_name(&name).save_file() else { return };
        match std::fs::write(&path, text) {
            Ok(()) => self.toast(crate::i18n::trf("Saved to {path}.", &[("path", &path.to_string_lossy())]), false),
            Err(e) => {
                log::warn!("agent: couldn't write the conversation: {e}");
                self.toast(crate::i18n::trf("Couldn't write that file: {e}", &[("e", &e)]), true);
            }
        }
    }

    /// A node and everything under it, gone.
    fn remove_workspace(&mut self, index: usize) {
        let gone = ::agents::Workspace::descendants_of(&self.prefs.agents.workspaces, index);
        let mut kept = Vec::new();
        for (i, node) in self.prefs.agents.workspaces.iter().enumerate() {
            // A node whose parent is gone goes with it.
            let orphaned = node.parent.is_some_and(|p| gone.contains(&p));
            if !gone.contains(&i) && !orphaned {
                kept.push(node.clone());
            }
        }
        self.prefs.agents.workspaces = kept;
        self.agents_changed();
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

/// Where the pointer is.
fn pointer_at(ui: &egui::Ui) -> egui::Pos2 {
    ui.input(|i| i.pointer.hover_pos()).unwrap_or(egui::Pos2::ZERO)
}

/// Whether the pointer has just been let go.
fn ui_released(ctx: &egui::Context) -> bool {
    ctx.input(|i| i.pointer.any_released())
}