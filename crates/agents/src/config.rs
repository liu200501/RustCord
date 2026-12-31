//! What an Agent is, and what may hang under it.
//!
//! An **agent** is a model someone talks to: an OpenAI-compatible service
//! (its address, the model to ask for, and the key that opens it).
//!
//! A **workspace** is a node under an agent. Nodes may be nested without
//! limit, and **every node is its own conversation**: a child does not see
//! what its parent was told, unless the user brings it in by hand. A node
//! may also name a folder on this PC — in this version that path is only
//! remembered, not read.

use serde::{Deserialize, Serialize};

/// An agent: the model someone talks to.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Agent {
    /// What the user calls it.
    pub name: String,
    /// The service's address, with the path of its API (`https://api.openai.com/v1`).
    pub base_url: String,
    /// The model to ask for.
    pub model: String,
    /// What the agent is told before the conversation starts.
    pub system_prompt: String,
    /// Its picture: an emoji, or nothing.
    pub icon: Option<String>,
    /// The key that opens the service. It is **not** here: it is kept in the
    /// operating system's credential store (see `keys`), so it is nowhere
    /// near the preferences, the log, or a crash report.
    #[serde(skip)]
    pub has_key: bool,
}

impl Agent {
    /// A new agent, with the defaults most services want.
    pub fn new(name: &str) -> Self {
        Agent {
            name: name.to_string(),
            base_url: "https://api.openai.com/v1".to_string(),
            model: String::new(),
            system_prompt: String::new(),
            icon: None,
            has_key: false,
        }
    }

    /// What the agent is called, or something to call it by.
    pub fn label(&self) -> &str {
        if self.name.trim().is_empty() {
            "Agent"
        } else {
            self.name.trim()
        }
    }
}

/// A node under an agent: a workspace, and its own conversation.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Workspace {
    /// What the user calls it.
    pub name: String,
    /// The agent it belongs to.
    pub agent: usize,
    /// The node it hangs under, if any. Without one it is at the top of the
    /// agent's tree.
    pub parent: Option<usize>,
    /// A folder on this PC. In this version it is only remembered.
    pub path: Option<String>,
    /// What this node says instead of what its agent says.
    pub overrides: Overrides,
}

impl Workspace {
    /// A new node under an agent.
    pub fn new(name: &str, agent: usize) -> Self {
        Workspace { name: name.to_string(), agent, parent: None, path: None, overrides: Overrides::default() }
    }

    /// What the node is called, or something to call it by.
    pub fn label(&self) -> &str {
        if self.name.trim().is_empty() {
            "Workspace"
        } else {
            self.name.trim()
        }
    }

    /// The node's children, in the order they are in.
    pub fn children_of(workspaces: &[Workspace], parent: Option<usize>) -> Vec<usize> {
        workspaces.iter().enumerate().filter(|(_, w)| w.parent == parent).map(|(i, _)| i).collect()
    }

    /// The node and everything under it.
    pub fn descendants_of(workspaces: &[Workspace], root: usize) -> Vec<usize> {
        let mut all = Vec::new();
        let mut queue = vec![root];
        while let Some(current) = queue.pop() {
            all.push(current);
            queue.extend(Self::children_of(workspaces, Some(current)));
        }
        all
    }

    /// The node's own path in the tree, from the top ("a / b / c").
    pub fn path_of(workspaces: &[Workspace], node: usize) -> String {
        let mut names = vec![workspaces.get(node).map(|w| w.label().to_string()).unwrap_or_default()];
        let mut parent = workspaces.get(node).and_then(|w| w.parent);
        while let Some(p) = parent {
            names.push(workspaces.get(p).map(|w| w.label().to_string()).unwrap_or_default());
            parent = workspaces.get(p).and_then(|w| w.parent);
        }
        names.reverse();
        names.join(" / ")
    }
}

/// What one node says instead of what its agent says.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Overrides {
    /// The model to ask for, if not the agent's.
    pub model: Option<String>,
    /// What to tell it before the conversation, if not the agent's.
    pub system_prompt: Option<String>,
    /// How freely it answers, if not the agent's.
    pub temperature: Option<f32>,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A node's children are the nodes that name it as their parent.
    #[test]
    fn children_are_the_nodes_that_name_their_parent() {
        let mut top = Workspace::new("a", 0);
        top.parent = None;
        let mut child = Workspace::new("b", 0);
        child.parent = Some(0);
        let mut other = Workspace::new("c", 0);
        other.parent = None;
        let workspaces = vec![top, child, other];
        assert_eq!(Workspace::children_of(&workspaces, None), vec![0, 2]);
        assert_eq!(Workspace::children_of(&workspaces, Some(0)), vec![1]);
    }

    /// A node and everything under it.
    #[test]
    fn descendants_include_the_node_itself() {
        let mut a = Workspace::new("a", 0);
        a.parent = None;
        let mut b = Workspace::new("b", 0);
        b.parent = Some(0);
        let mut c = Workspace::new("c", 0);
        c.parent = Some(1);
        let workspaces = vec![a, b, c];
        assert_eq!(Workspace::descendants_of(&workspaces, 0), vec![0, 1, 2]);
    }

    /// The path says where the node hangs, from the top.
    #[test]
    fn a_node_knows_where_it_hangs() {
        let mut a = Workspace::new("a", 0);
        a.parent = None;
        let mut b = Workspace::new("b", 0);
        b.parent = Some(0);
        let mut c = Workspace::new("c", 0);
        c.parent = Some(1);
        let workspaces = vec![a, b, c];
        assert_eq!(Workspace::path_of(&workspaces, 2), "a / b / c");
        assert_eq!(Workspace::path_of(&workspaces, 0), "a");
    }
}
