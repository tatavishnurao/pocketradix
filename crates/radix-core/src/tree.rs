//! Arena-backed radix tree. Matching and insertion are filled in milestone 1.

use crate::node::{Node, NodeId};

/// Result of a prefix lookup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrefixMatch {
    /// Number of leading query tokens that are cached.
    pub matched_tokens: usize,
    /// Last node reached, including an edge that matched only partially.
    /// The root is returned when no tokens match.
    pub last_node: NodeId,
    /// Pages backing the matched tokens, in order.
    pub pages: Vec<u32>,
}

/// Arena-backed radix tree over `u32` token ids.
#[derive(Debug)]
pub struct RadixTree {
    /// All nodes; `NodeId` indexes into this vector.
    pub nodes: Vec<Node>,
    /// The root node, which has an empty key.
    pub root: NodeId,
}

impl RadixTree {
    /// Creates an empty tree containing only the root.
    pub fn new() -> Self {
        Self {
            nodes: vec![Node {
                key: Vec::new(),
                pages: Vec::new(),
                children: Vec::new(),
                parent: None,
                lock_ref: 0,
                last_access: 0,
            }],
            root: NodeId(0),
        }
    }

    /// Finds a child whose edge starts with `token`.
    pub fn child_for(&self, parent: NodeId, token: u32) -> Option<NodeId> {
        self.nodes[parent.0 as usize]
            .children
            .iter()
            .copied()
            .find(|id| self.nodes[id.0 as usize].key.first() == Some(&token))
    }

    /// Returns the longest cached prefix of `key` and the pages that back it.
    /// Each edge must have one page entry per token.
    pub fn match_prefix(&self, key: &[u32]) -> PrefixMatch {
        let mut result = PrefixMatch {
            matched_tokens: 0,
            last_node: self.root,
            pages: Vec::new(),
        };
        while let Some(&token) = key.get(result.matched_tokens) {
            let Some(child) = self.child_for(result.last_node, token) else {
                break;
            };
            let node = &self.nodes[child.0 as usize];
            let matched = node
                .key
                .iter()
                .zip(&key[result.matched_tokens..])
                .take_while(|(a, b)| a == b)
                .count();
            result.pages.extend_from_slice(&node.pages[..matched]);
            result.matched_tokens += matched;
            result.last_node = child;
            if matched < node.key.len() {
                break;
            }
        }
        result
    }

    /// Inserts `key` with its backing `pages`, splitting edges where needed.
    pub fn insert(&mut self, _key: &[u32], _pages: &[u32]) {
        todo!()
    }
}

impl Default for RadixTree {
    fn default() -> Self {
        Self::new()
    }
}
