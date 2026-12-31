//! RustCord's Agent mode: the agents themselves, the workspaces under them,
//! and what was said in each.
//!
//! An **agent** is a model someone talks to (an OpenAI-compatible service).
//! A **workspace** is a node under it; nodes nest without limit, and every
//! node is its own conversation.

pub mod client;
pub mod config;
pub mod session;

pub use client::Message;
pub use config::{Agent, Overrides, Workspace};
pub use session::{Role, Session, Turn};

/// The agents and the workspaces, as they are kept in the preferences.
#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Setup {
    /// The agents, in the order they are shown.
    pub agents: Vec<Agent>,
    /// The workspaces. Which agent each belongs to is said in the node
    /// itself (`Workspace::agent`).
    pub workspaces: Vec<Workspace>,
    /// The node whose conversation is open.
    pub open: Option<usize>,
}

impl Setup {
    /// The agents that have a name (the ones the user gave).
    pub fn named_agents(&self) -> Vec<(usize, &Agent)> {
        self.agents.iter().enumerate().filter(|(_, a)| !a.name.trim().is_empty()).collect()
    }

    /// The node whose conversation is open.
    pub fn open_workspace(&self) -> Option<&Workspace> {
        self.open.and_then(|i| self.workspaces.get(i))
    }

    /// The agent of a node.
    pub fn agent_of(&self, workspace: usize) -> Option<&Agent> {
        let agent = self.workspaces.get(workspace)?.agent;
        self.agents.get(agent)
    }

    /// The nodes under an agent, at the top of its tree.
    pub fn roots_of(&self, agent: usize) -> Vec<usize> {
        self.workspaces
            .iter()
            .enumerate()
            .filter(|(_, w)| w.agent == agent && w.parent.is_none())
            .map(|(i, _)| i)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The nodes at the top of an agent's tree are the ones without a parent.
    #[test]
    fn the_roots_are_the_nodes_without_a_parent() {
        let mut setup = Setup::default();
        setup.agents.push(Agent::new("a"));
        setup.workspaces.push(Workspace::new("top", 0));
        let mut child = Workspace::new("child", 0);
        child.parent = Some(0);
        setup.workspaces.push(child);
        assert_eq!(setup.roots_of(0), vec![0]);
    }

    /// A node knows its agent.
    #[test]
    fn a_node_knows_its_agent() {
        let mut setup = Setup::default();
        setup.agents.push(Agent::new("a"));
        setup.agents.push(Agent::new("b"));
        setup.workspaces.push(Workspace::new("x", 1));
        assert_eq!(setup.agent_of(0).map(|a| a.name.as_str()), Some("b"));
    }
}
