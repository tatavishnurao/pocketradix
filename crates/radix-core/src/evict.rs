//! LRU eviction of unlocked leaves. Arena IDs remain stable and are never reused.
use crate::{node::NodeId, tree::RadixTree};

/// Evicts whole leaf edges until at least `n_tokens` are freed or none are eligible.
/// May exceed the requested budget by one edge. Returns the freed token count.
pub fn evict(tree: &mut RadixTree, n_tokens: usize) -> usize {
    evict_pages(tree, n_tokens).len()
}

/// As `evict`, returning page IDs for the caller to release to its page pool.
pub fn evict_pages(tree: &mut RadixTree, n_tokens: usize) -> Vec<u32> {
    let mut freed = Vec::new();
    while freed.len() < n_tokens {
        let candidate = tree
            .nodes
            .iter()
            .enumerate()
            .filter(|(i, n)| {
                n.active
                    && NodeId(*i as u32) != tree.root
                    && n.children.is_empty()
                    && n.lock_ref == 0
            })
            .min_by_key(|(i, n)| (n.last_access, *i))
            .map(|(i, _)| i);
        let Some(index) = candidate else {
            break;
        };
        let parent = tree.nodes[index].parent.expect("leaf has parent");
        tree.nodes[parent.0 as usize]
            .children
            .retain(|id| id.0 as usize != index);
        if tree.nodes[parent.0 as usize].children.is_empty() {
            tree.nodes[parent.0 as usize].terminal = true;
        }
        freed.append(&mut tree.nodes[index].pages);
        tree.nodes[index].key.clear();
        tree.nodes[index].parent = None;
        tree.nodes[index].active = false;
        compact(tree);
    }
    freed
}

/// Compress unlocked unary edges after eviction or release of a path lock.
pub(crate) fn compact(tree: &mut RadixTree) {
    loop {
        let mut changed = false;
        for p in 0..tree.nodes.len() {
            if !tree.nodes[p].active {
                continue;
            }
            let parent = NodeId(p as u32);
            if parent != tree.root
                && !tree.nodes[p].terminal
                && tree.nodes[p].lock_ref == 0
                && tree.nodes[p].children.len() == 1
            {
                let child = tree.nodes[p].children[0];
                let c = child.0 as usize;
                let grand = tree.nodes[p].parent.expect("non-root parent");
                let mut key = std::mem::take(&mut tree.nodes[p].key);
                key.append(&mut tree.nodes[c].key);
                tree.nodes[c].key = key;
                let mut pages = std::mem::take(&mut tree.nodes[p].pages);
                pages.append(&mut tree.nodes[c].pages);
                tree.nodes[c].pages = pages;
                tree.nodes[c].last_access =
                    tree.nodes[c].last_access.max(tree.nodes[p].last_access);
                tree.nodes[c].parent = Some(grand);
                let link = tree.nodes[grand.0 as usize]
                    .children
                    .iter_mut()
                    .find(|id| **id == parent)
                    .expect("parent link");
                *link = child;
                tree.nodes[p].children.clear();
                tree.nodes[p].parent = None;
                tree.nodes[p].active = false;
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
}
