mod common;
use common::Oracle;
use radix_core::{
    node::{Node, NodeId},
    tree::RadixTree,
};

fn edge(tree: &mut RadixTree, parent: NodeId, key: &[u32], pages: &[u32]) -> NodeId {
    let id = NodeId(tree.nodes.len() as u32);
    tree.nodes.push(Node {
        active: true,
        terminal: true,
        key: key.to_vec(),
        pages: pages.to_vec(),
        children: vec![],
        parent: Some(parent),
        lock_ref: 0,
        last_access: 0,
    });
    tree.nodes[parent.0 as usize].children.push(id);
    id
}

#[test]
fn match_empty_tree_and_query() {
    let mut tree = RadixTree::new();
    for query in [vec![], vec![1, 2]] {
        let result = tree.match_prefix(&query);
        assert_eq!(result.matched_tokens, 0);
        assert_eq!(result.last_node, tree.root);
        assert!(result.pages.is_empty());
    }
}

#[test]
fn match_walks_edges_and_returns_only_matching_pages() {
    let mut tree = RadixTree::new();
    let root = tree.root;
    let trunk = edge(&mut tree, root, &[1, 2], &[101, 102]);
    let left = edge(&mut tree, trunk, &[3, 4], &[103, 104]);
    let right = edge(&mut tree, trunk, &[5, 6], &[105, 106]);
    let mut oracle = Oracle::new();
    oracle.insert(&[1, 2, 3, 4]);
    oracle.insert(&[1, 2, 5, 6]);
    let cases = [
        (vec![], root, vec![]),
        (vec![9], root, vec![]),
        (vec![1], trunk, vec![101]),
        (vec![1, 9], trunk, vec![101]),
        (vec![1, 2], trunk, vec![101, 102]),
        (vec![1, 2, 9], trunk, vec![101, 102]),
        (vec![1, 2, 3, 9], left, vec![101, 102, 103]),
        (vec![1, 2, 3, 4], left, vec![101, 102, 103, 104]),
        (vec![1, 2, 3, 4, 7], left, vec![101, 102, 103, 104]),
        (vec![1, 2, 5, 6], right, vec![101, 102, 105, 106]),
    ];
    for (query, last, pages) in cases {
        let result = tree.match_prefix(&query);
        assert_eq!(
            result.matched_tokens,
            oracle.longest_match(&query),
            "{query:?}"
        );
        assert_eq!(result.last_node, last, "{query:?}");
        assert_eq!(result.pages, pages, "{query:?}");
    }
}
