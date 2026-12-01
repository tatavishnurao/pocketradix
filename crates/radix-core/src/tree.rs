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
    clock: u64,
}

impl RadixTree {
    fn tick(&mut self) -> u64 {
        self.clock = self.clock.checked_add(1).expect("access clock exhausted");
        self.clock
    }

    /// Creates an empty tree containing only the root.
    pub fn new() -> Self {
        Self {
            nodes: vec![Node {
                active: true,
                terminal: true,
                key: Vec::new(),
                pages: Vec::new(),
                children: Vec::new(),
                parent: None,
                lock_ref: 0,
                last_access: 0,
            }],
            root: NodeId(0),
            clock: 0,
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
    pub fn match_prefix(&mut self, key: &[u32]) -> PrefixMatch {
        let now = self.tick();
        let mut result = PrefixMatch {
            matched_tokens: 0,
            last_node: self.root,
            pages: Vec::new(),
        };
        while let Some(&token) = key.get(result.matched_tokens) {
            let Some(child) = self.child_for(result.last_node, token) else {
                break;
            };
            self.nodes[child.0 as usize].last_access = now;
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

    /// Inserts a sequence, returning incoming pages already backed by the cache.
    /// Existing cached pages win. One distinct page entry is required per token;
    /// newly retained pages must not already be owned by this tree.
    /// Panics before mutation if key and page lengths differ.
    pub fn insert(&mut self, key: &[u32], pages: &[u32]) -> Vec<u32> {
        assert_eq!(
            key.len(),
            pages.len(),
            "one page entry is required per token"
        );
        let now = self.tick();
        let mut parent = self.root;
        let mut offset = 0;
        let mut duplicate_pages = Vec::new();
        while offset < key.len() {
            let Some(child) = self.child_for(parent, key[offset]) else {
                let id = NodeId(self.nodes.len().try_into().expect("node arena exhausted"));
                self.nodes.push(Node {
                    active: true,
                    terminal: true,
                    key: key[offset..].to_vec(),
                    pages: pages[offset..].to_vec(),
                    children: Vec::new(),
                    parent: Some(parent),
                    lock_ref: 0,
                    last_access: now,
                });
                self.nodes[parent.0 as usize].children.push(id);
                return duplicate_pages;
            };
            let index = child.0 as usize;
            self.nodes[index].last_access = now;
            let matched = self.nodes[index]
                .key
                .iter()
                .zip(&key[offset..])
                .take_while(|(a, b)| a == b)
                .count();
            duplicate_pages.extend_from_slice(&pages[offset..offset + matched]);
            offset += matched;
            if matched < self.nodes[index].key.len() {
                // Keep the original node id on the suffix so active locks remain valid.
                let middle = NodeId(self.nodes.len().try_into().expect("node arena exhausted"));
                let suffix_key = self.nodes[index].key.split_off(matched);
                let suffix_pages = self.nodes[index].pages.split_off(matched);
                let prefix_key = std::mem::replace(&mut self.nodes[index].key, suffix_key);
                let prefix_pages = std::mem::replace(&mut self.nodes[index].pages, suffix_pages);
                self.nodes.push(Node {
                    active: true,
                    terminal: offset == key.len(),
                    key: prefix_key,
                    pages: prefix_pages,
                    children: vec![child],
                    parent: Some(parent),
                    lock_ref: self.nodes[index].lock_ref,
                    last_access: self.nodes[index].last_access,
                });
                self.nodes[index].parent = Some(middle);
                let link = self.nodes[parent.0 as usize]
                    .children
                    .iter_mut()
                    .find(|id| **id == child)
                    .expect("child link exists");
                *link = middle;
                parent = middle;
            } else {
                parent = child;
            }
        }
        self.nodes[parent.0 as usize].terminal = true;
        duplicate_pages
    }
}

impl Default for RadixTree {
    fn default() -> Self {
        Self::new()
    }
}
