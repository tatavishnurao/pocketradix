//! Structural checks for the tree. Each rule is listed in `docs/invariants.md`.

use crate::tree::RadixTree;

/// A violated invariant, with the rule name and a human-readable detail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvariantError {
    /// Short name of the rule that failed.
    pub rule: &'static str,
    /// What was observed.
    pub detail: String,
}

/// Checks the current arena's structure and page and lock consistency.
/// Operation history (such as preservation across a split) requires operation tests.
pub fn check(tree: &RadixTree) -> Result<(), InvariantError> {
    let fail = |rule, detail: String| Err(InvariantError { rule, detail });
    let root = tree.root.0 as usize;
    if root >= tree.nodes.len() {
        return fail("root", "root index is outside the arena".into());
    }
    let node = &tree.nodes[root];
    if !node.active || node.parent.is_some() || !node.key.is_empty() || !node.pages.is_empty() {
        return fail("root", "root must have no parent, tokens or pages".into());
    }
    let mut seen = vec![false; tree.nodes.len()];
    let mut pages = std::collections::HashSet::new();
    let mut pending = vec![tree.root];
    while let Some(id) = pending.pop() {
        let index = id.0 as usize;
        if seen[index] {
            return fail(
                "topology",
                format!("node {index} is reached more than once"),
            );
        }
        seen[index] = true;
        let node = &tree.nodes[index];
        if !node.active {
            return fail("topology", format!("inactive node {index} is reachable"));
        }
        if index != root && node.key.is_empty() {
            return fail("edge", format!("node {index} has an empty edge"));
        }
        if node.key.len() != node.pages.len() {
            return fail(
                "pages",
                format!("node {index} needs one page entry per token"),
            );
        }
        if index != root && node.children.len() == 1 && !node.terminal && node.lock_ref == 0 {
            return fail(
                "compression",
                format!("node {index} is an unnecessary unary node"),
            );
        }
        let child_locks: u64 = node
            .children
            .iter()
            .filter_map(|id| tree.nodes.get(id.0 as usize))
            .map(|child| u64::from(child.lock_ref))
            .sum();
        if child_locks > u64::from(node.lock_ref) {
            return fail(
                "locks",
                format!("node {index} cannot account for descendant locks"),
            );
        }
        for page in &node.pages {
            if !pages.insert(*page) {
                return fail(
                    "page_ownership",
                    format!("page {page} is owned more than once"),
                );
            }
        }
        let mut first_tokens = std::collections::HashSet::new();
        for child_id in &node.children {
            let child_index = child_id.0 as usize;
            let Some(child) = tree.nodes.get(child_index) else {
                return fail(
                    "topology",
                    format!("child {child_index} is outside the arena"),
                );
            };
            if child.parent != Some(id) || child_index == root {
                return fail(
                    "topology",
                    format!("child {child_index} has an invalid parent"),
                );
            }
            let Some(token) = child.key.first() else {
                return fail("edge", format!("child {child_index} has an empty edge"));
            };
            if !first_tokens.insert(*token) {
                return fail(
                    "siblings",
                    format!("node {index} repeats first token {token}"),
                );
            }
            if child.lock_ref > node.lock_ref {
                return fail(
                    "locks",
                    format!("child {child_index} is more locked than parent {index}"),
                );
            }
            pending.push(*child_id);
        }
    }
    if let Some(index) = seen
        .iter()
        .enumerate()
        .position(|(i, visited)| !visited && tree.nodes[i].active)
    {
        return fail("topology", format!("node {index} is unreachable"));
    }
    Ok(())
}
