use radix_core::{
    node::{Node, NodeId},
    tree::RadixTree,
};

fn add_child(tree: &mut RadixTree, token: u32) -> NodeId {
    let id = NodeId(tree.nodes.len().try_into().unwrap());
    tree.nodes.push(Node {
        active: true,
        terminal: true,
        key: vec![token, 99],
        pages: vec![token],
        children: vec![],
        parent: Some(tree.root),
        lock_ref: 0,
        last_access: 0,
    });
    tree.nodes[tree.root.0 as usize].children.push(id);
    id
}

#[test]
fn node_root_is_empty_and_unlocked() {
    let tree = RadixTree::new();
    assert_eq!(tree.nodes.len(), 1);
    let root = &tree.nodes[tree.root.0 as usize];
    assert!(root.key.is_empty() && root.pages.is_empty() && root.children.is_empty());
    assert_eq!(root.parent, None);
    assert_eq!((root.lock_ref, root.last_access), (0, 0));
    assert_eq!(tree.child_for(tree.root, 1), None);
}

#[test]
fn node_children_are_selected_by_first_token() {
    let mut tree = RadixTree::new();
    let ids = [
        add_child(&mut tree, 7),
        add_child(&mut tree, 3),
        add_child(&mut tree, 11),
    ];
    for (token, id) in [7, 3, 11].into_iter().zip(ids) {
        assert_eq!(tree.child_for(tree.root, token), Some(id));
    }
    assert_eq!(tree.child_for(tree.root, 99), None);
}

#[test]
fn node_ids_survive_arena_growth() {
    let mut tree = RadixTree::default();
    let first = add_child(&mut tree, 42);
    let original_capacity = tree.nodes.capacity();
    for token in 100..(100 + original_capacity as u32 + 1024) {
        add_child(&mut tree, token);
    }
    assert!(tree.nodes.capacity() > original_capacity);
    assert_eq!(tree.child_for(tree.root, 42), Some(first));
    assert_eq!(tree.nodes[first.0 as usize].key, vec![42, 99]);
    assert_eq!(tree.nodes[first.0 as usize].parent, Some(tree.root));
}
