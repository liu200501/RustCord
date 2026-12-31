//! What was said in a conversation, and where it is kept.
//!
//! Every node has its own conversation. It is kept as a **jsonl** file (one
//! turn per line), so that a conversation that is being written can be read
//! at any moment, and so that a broken write loses one turn, not all of them.
//!
//! The files live under the program's own folder:
//! `agents/<agent>/<workspace>.jsonl`.

use crate::config::Workspace;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Who said a turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    /// The user.
    Me,
    /// The agent.
    It,
}

impl Role {
    /// The name it is written under.
    pub fn as_str(self) -> &'static str {
        match self {
            Role::Me => "me",
            Role::It => "it",
        }
    }
}

/// One turn of a conversation.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Turn {
    /// Who said it.
    pub role: Role,
    /// What was said.
    pub content: String,
    /// When, in Unix seconds.
    pub ts: i64,
    /// What went wrong, if anything did.
    pub error: Option<String>,
}

impl Turn {
    /// A turn that went well.
    pub fn new(role: Role, content: &str) -> Self {
        Turn { role, content: content.to_string(), ts: now(), error: None }
    }

    /// A turn that failed.
    pub fn failed(role: Role, content: &str, error: &str) -> Self {
        Turn { role, content: content.to_string(), ts: now(), error: Some(error.to_string()) }
    }
}

/// The seconds since the epoch.
fn now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

/// Where the conversations are kept.
pub fn root(config_dir: Option<&Path>) -> Option<PathBuf> {
    Some(config_dir?.join("agents"))
}

/// The file one node's conversation is kept in.
pub fn file(config_dir: Option<&Path>, agent: usize, workspace: usize) -> Option<PathBuf> {
    Some(root(config_dir)?.join(format!("agent-{agent}")).join(format!("workspace-{workspace}.jsonl")))
}

/// A conversation being read or written.
pub struct Session {
    path: Option<PathBuf>,
    turns: Vec<Turn>,
}

impl Session {
    /// The conversation of a node, read from disk (what isn't there yet is
    /// an empty conversation).
    pub fn open(config_dir: Option<&Path>, agent: usize, workspace: usize) -> Self {
        let path = file(config_dir, agent, workspace);
        let turns = path.as_ref().and_then(|p| std::fs::read_to_string(p).ok()).map(|text| read_turns(&text)).unwrap_or_default();
        Session { path, turns }
    }

    /// An empty conversation that isn't kept anywhere (for a node whose
    /// folder isn't there yet).
    pub fn empty() -> Self {
        Session { path: None, turns: Vec::new() }
    }

    /// What was said, oldest first.
    pub fn turns(&self) -> &[Turn] {
        &self.turns
    }

    /// Whether anything was said.
    pub fn is_empty(&self) -> bool {
        self.turns.is_empty()
    }

    /// Adds a turn, and keeps it.
    pub fn push(&mut self, turn: Turn) {
        self.turns.push(turn.clone());
        self.append(&turn);
    }

    /// Adds a turn to the file, without touching the turns in memory.
    pub fn append(&self, turn: &Turn) {
        let Some(path) = &self.path else { return };
        let Ok(line) = serde_json::to_string(turn) else { return };
        if let Some(folder) = path.parent() {
            let _ = std::fs::create_dir_all(folder);
        }
        // Appended, so a conversation being written can be read at any moment.
        if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
            use std::io::Write;
            let _ = writeln!(file, "{line}");
        }
    }

    /// The conversation as Markdown, for keeping or sharing.
    pub fn to_markdown(&self, title: &str) -> String {
        let mut out = format!("# {title}\n\n");
        for turn in &self.turns {
            let who = match turn.role {
                Role::Me => "Me",
                Role::It => "Agent",
            };
            out.push_str(&format!("## {who}\n\n{}\n\n", turn.content.trim()));
            if let Some(error) = &turn.error {
                out.push_str(&format!("> {error}\n\n"));
            }
        }
        out
    }

    /// The conversation as JSON, for keeping or sharing.
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(&self.turns).unwrap_or_else(|_| "[]".to_string())
    }
}

/// Reads the turns out of a jsonl text. A line that isn't one is skipped:
/// a half-written last line (the program was closed mid-write) must not
/// cost the whole conversation.
fn read_turns(text: &str) -> Vec<Turn> {
    text.lines().filter_map(|line| serde_json::from_str::<Turn>(line).ok()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A conversation that is written and read back is the same.
    #[test]
    fn a_conversation_survives_the_disk() {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path();
        let mut session = Session::open(Some(config), 0, 0);
        session.push(Turn::new(Role::Me, "hello"));
        session.push(Turn::new(Role::It, "hi"));
        let again = Session::open(Some(config), 0, 0);
        assert_eq!(again.turns().len(), 2);
        assert_eq!(again.turns()[0].content, "hello");
        assert_eq!(again.turns()[1].role, Role::It);
    }

    /// A conversation of one node is not another's.
    #[test]
    fn each_node_has_its_own_conversation() {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path();
        Session::open(Some(config), 0, 0).push(Turn::new(Role::Me, "mine"));
        assert!(Session::open(Some(config), 0, 1).is_empty());
    }

    /// A line that isn't a turn doesn't cost the conversation.
    #[test]
    fn a_broken_line_is_skipped() {
        let turns = read_turns("{\"role\":\"me\",\"content\":\"a\",\"ts\":1}\nnot json\n{\"role\":\"it\",\"content\":\"b\",\"ts\":2}\n");
        assert_eq!(turns.len(), 2);
        assert_eq!(turns[1].content, "b");
    }

    /// The Markdown keeps what was said and who said it.
    #[test]
    fn the_markdown_says_who_said_what() {
        let dir = tempfile::tempdir().unwrap();
        let mut session = Session::open(Some(dir.path()), 0, 0);
        session.push(Turn::new(Role::Me, "hello"));
        session.push(Turn::new(Role::It, "hi"));
        let text = session.to_markdown("rustcord");
        assert!(text.contains("# rustcord"));
        assert!(text.contains("## Me"));
        assert!(text.contains("## Agent"));
        assert!(text.contains("hello"));
    }
}
