//! Lock reference counting along a node's path to the root.

use crate::node::NodeId;
use crate::tree::RadixTree;

/// A lock update failed; the tree is left unchanged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LockError {
    /// An index, parent link or cycle prevents reaching the root.
    InvalidPath,
    /// A path counter cannot be incremented.
    Overflow(NodeId),
    /// No lock was acquired directly on the requested node.
    NotLocked(NodeId),
}

fn path(tree: &RadixTree, node: NodeId) -> Result<Vec<NodeId>, LockError> {
    let mut result = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut current = node;
    loop {
        let entry = tree
            .nodes
            .get(current.0 as usize)
            .ok_or(LockError::InvalidPath)?;
        if !entry.active || !seen.insert(current) {
            return Err(LockError::InvalidPath);
        }
        result.push(current);
        if current == tree.root {
            if entry.parent.is_some() {
                return Err(LockError::InvalidPath);
            }
            return Ok(result);
        }
        let parent = entry.parent.ok_or(LockError::InvalidPath)?;
        let parent_entry = tree
            .nodes
            .get(parent.0 as usize)
            .ok_or(LockError::InvalidPath)?;
        if parent_entry
            .children
            .iter()
            .filter(|&&child| child == current)
            .count()
            != 1
        {
            return Err(LockError::InvalidPath);
        }
        current = parent;
    }
}

/// Acquires a lock on `node`, incrementing it and every ancestor atomically.
pub fn inc_lock(tree: &mut RadixTree, node: NodeId) -> Result<(), LockError> {
    let path = path(tree, node)?;
    for &id in &path {
        if tree.nodes[id.0 as usize].lock_ref == u32::MAX {
            return Err(LockError::Overflow(id));
        }
    }
    for id in path {
        tree.nodes[id.0 as usize].lock_ref += 1;
    }
    Ok(())
}

/// Releases a lock acquired directly on `node`, decrementing the whole path.
/// Locks contributed by descendants cannot be released through an ancestor.
pub fn dec_lock(tree: &mut RadixTree, node: NodeId) -> Result<(), LockError> {
    let path = path(tree, node)?;
    let entry = &tree.nodes[node.0 as usize];
    let mut descendants = 0u64;
    for child in &entry.children {
        let child = tree
            .nodes
            .get(child.0 as usize)
            .ok_or(LockError::InvalidPath)?;
        descendants += u64::from(child.lock_ref);
    }
    if u64::from(entry.lock_ref) <= descendants {
        return Err(LockError::NotLocked(node));
    }
    for &id in &path {
        if tree.nodes[id.0 as usize].lock_ref == 0 {
            return Err(LockError::NotLocked(id));
        }
    }
    for id in path {
        tree.nodes[id.0 as usize].lock_ref -= 1;
    }
    crate::evict::compact(tree);
    Ok(())
}
