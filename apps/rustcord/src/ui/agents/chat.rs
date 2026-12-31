//! The conversation with an agent: the bubbles.
//!
//! The look is borrowed from Nagram-Qt (Telegram's chat): **my messages on
//! the right, the agent's on the left**, each in a bubble that shrinks to
//! its content, with the corner that points at the speaker a little
//! smaller than the others. Messages from the same side, one after another,
//! are **one group**: they share the space between them and the same width.
//!
//! RustCord's own chat (Discord's) is drawn differently — no bubbles, every
//! message in the same column — so this is a set of its own.

use crate::app::RustCord;
use crate::style::Theme;
use ::agents::Turn;
use eframe::egui::{self, pos2, Align2, Rect, RichText, Sense, Stroke, Vec2};

/// The widest a bubble may be. (Telegram's `msgMaxWidth` is a fixed size,
/// not a share of the window: a long message stops there however wide the
/// window is.)
const MAX_WIDTH: f32 = 360.0;
/// The corner radius of a bubble.
const RADIUS: f32 = 12.0;
/// The radius of the corner that points at the speaker.
const NEAR_RADIUS: f32 = 4.0;
/// The space between two messages of the same group.
const IN_GROUP: f32 = 2.0;
/// The space between two groups.
const BETWEEN_GROUPS: f32 = 10.0;
/// The picture beside the agent's messages.
const AVATAR: f32 = 32.0;
/// The gap between the picture and the bubble.
const AVATAR_GAP: f32 = 8.0;

/// What a message looks like, before it is drawn.
struct Bubble<'a> {
    /// The text.
    text: &'a str,
    /// Whether it is mine (right) or the agent's (left).
    mine: bool,
    /// Whether it is the first of its group.
    first: bool,
    /// Whether it is the last of its group.
    last: bool,
    /// When it was said, in Unix seconds.
    ts: i64,
    /// What went wrong, if anything did.
    error: Option<&'a str>,
    /// Whether the answer is still coming (a cursor blinks at its end).
    streaming: bool,
}

impl RustCord {
    /// The conversation with the node that is open.
    pub(super) fn agent_chat(&mut self, ui: &mut egui::Ui, t: &Theme) {
        let Some(index) = self.prefs.agents.open else {
            self.nothing_open(ui, t);
            return;
        };
        let Some(node) = self.prefs.agents.workspaces.get(index).cloned() else {
            self.nothing_open(ui, t);
            return;
        };
        let agent = self.prefs.agents.agent_of(index).cloned();
        self.chat_header(ui, t, &node, agent.as_ref());
        ui.separator();
        let turns = self.agent_turns(index);
        // The answer that is coming in, as it comes.
        let streaming = self.agent_answer.as_ref().filter(|(node, _)| *node == index).map(|(_, text)| text.clone());
        let failed = self.agent_error.as_ref().filter(|(node, _)| *node == index).map(|(_, error)| error.clone());
        egui::ScrollArea::vertical().id_salt("rustcord-agent-chat").auto_shrink([false, false]).stick_to_bottom(true).show(ui, |ui| {
            if turns.is_empty() && streaming.is_none() && failed.is_none() {
                ui.add_space(24.0);
                ui.label(RichText::new(crate::i18n::tr("Nothing said yet.")).size(14.0).color(t.text_muted));
                return;
            }
            // The turns of the same side, one after another, are one group.
            let mut start = 0;
            while start < turns.len() {
                let mut end = start;
                while end + 1 < turns.len() && turns[end + 1].role == turns[start].role {
                    end += 1;
                }
                let mine = turns[start].role == ::agents::Role::Me;
                for (i, turn) in turns[start..=end].iter().enumerate() {
                    let first = i == 0;
                    let last = i == end - start;
                    let bubble = Bubble { text: &turn.content, mine, first, last, ts: turn.ts, error: turn.error.as_deref(), streaming: false };
                    self.draw_bubble(ui, t, &bubble);
                }
                start = end + 1;
            }
            // The answer as it comes, with a blinking cursor at its end.
            if let Some(text) = &streaming {
                let bubble = Bubble { text, mine: false, first: true, last: true, ts: now(), error: None, streaming: true };
                self.draw_bubble(ui, t, &bubble);
                // The cursor blinks, so the frame is asked for again.
                if (ctx_time() * 2.0) as u64 % 2 == 0 {
                    self.ctx.request_repaint();
                }
            }
            // What went wrong, if anything did.
            if let Some(error) = &failed {
                ui.add_space(BETWEEN_GROUPS);
                ui.label(RichText::new(error).size(13.0).color(t.danger));
            }
        });
        self.chat_input(ui, t);
    }

    /// The line above the conversation: where the node hangs, and who answers.
    fn chat_header(&mut self, ui: &mut egui::Ui, t: &Theme, node: &::agents::Workspace, agent: Option<&::agents::Agent>) {
        ui.horizontal(|ui| {
            let title = ::agents::Workspace::path_of(&self.prefs.agents.workspaces, self.prefs.agents.open.unwrap_or(0));
            ui.label(RichText::new(title).size(15.0).color(t.header_primary));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
                let model = node
                    .overrides
                    .model
                    .clone()
                    .or_else(|| agent.and_then(|a| if a.model.is_empty() { None } else { Some(a.model.clone()) }))
                    .unwrap_or_else(|| crate::i18n::tr("No model").to_string());
                ui.label(RichText::new(model).size(12.0).color(t.text_muted));
            });
        });
    }

    /// One bubble, with the picture beside it when it is the agent's.
    fn draw_bubble(&mut self, ui: &mut egui::Ui, t: &Theme, bubble: &Bubble<'_>) {
        // The space above: between groups it is bigger than within one.
        let above = if bubble.first { BETWEEN_GROUPS } else { IN_GROUP };
        ui.add_space(above);
        let width = ui.available_width();
        // The bubble is as wide as its text, but no wider than the limit.
        // (The text is laid out to wrap, so a long message is several lines
        // inside one bubble.)
        let galley = ui.painter().layout(bubble.text.to_owned(), crate::style::medium(15.0), t.text_normal, MAX_WIDTH - 32.0);
        let mut bubble_width = galley.size().x + 28.0;
        bubble_width = bubble_width.min(MAX_WIDTH).max(56.0);
        let mine = bubble.mine;
        // The picture is on the agent's side only (as in Telegram).
        let avatar = !mine && bubble.first;
        let avatar_space = if avatar { AVATAR + AVATAR_GAP } else { 0.0 };
        let avail = width - avatar_space - 8.0;
        bubble_width = bubble_width.min(avail.max(56.0));

        let height = galley.size().y + 20.0;
        let (_, response) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
        let rect = response.rect;
        let left = rect.left();
        // Mine sits against the right edge; the agent's against the left.
        let bubble_x = if mine { rect.right() - bubble_width - 4.0 } else { left + avatar_space };
        let bubble_rect = Rect::from_min_size(pos2(bubble_x, rect.top()), Vec2::new(bubble_width, height));

        let fill = if mine { t.accent.gamma_multiply(0.22) } else { t.bg_secondary };
        let text_color = if mine { t.header_primary } else { t.text_normal };
        paint_bubble(ui.painter(), bubble_rect, fill, t.bg_secondary, mine, bubble.last);

        if avatar {
            let icon = "🤖";
            let avatar_rect = Rect::from_min_size(pos2(left + 2.0, rect.top() + 2.0), Vec2::splat(AVATAR));
            ui.painter().rect_filled(avatar_rect, 8.0, t.bg_secondary);
            ui.painter().text(avatar_rect.center(), Align2::CENTER_CENTER, icon, crate::style::medium(18.0), t.text_normal);
        }

        // The text, inside the bubble.
        let text_pos = pos2(bubble_rect.left() + 14.0, bubble_rect.top() + 10.0);
        let galley = ui.painter().layout(bubble.text.to_owned(), crate::style::medium(15.0), text_color, bubble_width - 28.0);
        ui.painter().galley(text_pos, galley.clone(), text_color);

        // The cursor that blinks at the end of an answer that is still coming.
        if bubble.streaming && (ctx_time() * 2.0) as u64 % 2 == 0 {
            let at = pos2(text_pos.x + galley.size().x + 2.0, text_pos.y + galley.size().y - 4.0);
            ui.painter().rect_filled(Rect::from_min_size(at, Vec2::new(2.0, 16.0)), 0.0, text_color);
        }

        // The time, in the bubble's lower right corner.
        let when = clock(bubble.ts);
        let when_galley = ui.painter().layout_no_wrap(when, crate::style::medium(11.0), t.text_muted);
        ui.painter().galley(pos2(bubble_rect.right() - when_galley.size().x - 10.0, bubble_rect.bottom() - when_galley.size().y - 4.0), when_galley, t.text_muted);

        // What went wrong, under the bubble.
        if let Some(error) = bubble.error {
            let error_galley = ui.painter().layout(error.to_owned(), crate::style::medium(12.0), t.danger, bubble_width);
            let pos = if mine { pos2(bubble_rect.right() - error_galley.size().x, bubble_rect.bottom() + 2.0) } else { pos2(bubble_rect.left(), bubble_rect.bottom() + 2.0) };
            ui.painter().galley(pos, error_galley, t.danger);
        }
    }

    /// The input at the bottom.
    fn chat_input(&mut self, ui: &mut egui::Ui, t: &Theme) {
        ui.separator();
        ui.horizontal(|ui| {
            // (The text is the app's own, so it is still there next frame.)
            let mut text = std::mem::take(&mut self.agent_input);
            let response = ui.add(egui::TextEdit::singleline(&mut text).desired_width(ui.available_width() - 80.0).hint_text(crate::i18n::tr("Say something…")));
            if response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) && !text.trim().is_empty() {
                self.agent_input = text;
                self.send_to_agent();
                return;
            }
            self.agent_input = text;
            if super::super::button::Button::primary("Send").size(super::super::button::Size::Sm).show(ui, t).clicked() && !self.agent_input.trim().is_empty() {
                self.send_to_agent();
            }
        });
    }

    /// What is said when no node is open.
    fn nothing_open(&mut self, ui: &mut egui::Ui, t: &Theme) {
        ui.vertical_centered(|ui| {
            ui.add_space(40.0);
            ui.label(RichText::new(crate::i18n::tr("Pick a workspace to talk in.")).size(16.0).color(t.header_primary));
            ui.add_space(6.0);
            ui.label(RichText::new(crate::i18n::tr("Every workspace is its own conversation.")).size(13.0).color(t.text_muted));
        });
    }

    /// What was said in a node's conversation, read from disk.
    fn agent_turns(&self, index: usize) -> Vec<Turn> {
        let Some(node) = self.prefs.agents.workspaces.get(index) else { return Vec::new() };
        ::agents::Session::open(self.config_dir.as_deref(), node.agent, index).turns().to_vec()
    }
}

/// The bubble, with its corners: the corner that points at the speaker is
/// smaller than the others (Telegram draws a tail there; a small corner
/// says the same without the fuss).
///
/// In a group, only the **last** bubble of the group has that small
/// corner: the ones above it are cut square, so the group reads as one.
fn paint_bubble(painter: &egui::Painter, rect: Rect, fill: egui::Color32, edge: egui::Color32, mine: bool, last: bool) {
    // egui draws rounded rectangles; the small corner is drawn over the
    // big one afterwards.
    painter.rect_filled(rect, RADIUS, fill);
    if last {
        // The corner that points at the speaker: the lower one on the
        // speaker's side (mine: the left; the agent's: the right).
        let near = if mine { rect.left_bottom() } else { rect.right_bottom() };
        let near_rect = Rect::from_center_size(near, Vec2::splat(NEAR_RADIUS * 2.0));
        painter.rect_filled(near_rect, NEAR_RADIUS, fill);
    }
    // A hairline, so the bubble is seen against a background of the same
    // colour.
    painter.rect_stroke(rect, RADIUS, Stroke::new(1.0_f32, edge.gamma_multiply(0.6)));
}

/// The time of a turn, as `HH:MM` (in this PC's time zone).
fn clock(ts: i64) -> String {
    use chrono::{DateTime, Local};
    let Some(time) = DateTime::from_timestamp(ts, 0) else { return String::new() };
    time.with_timezone(&Local).format("%H:%M").to_string()
}

/// This moment, in Unix seconds.
fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// The time since the program started, in seconds: what the cursor blinks by.
fn ctx_time() -> f32 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f32()).unwrap_or(0.0)
}
