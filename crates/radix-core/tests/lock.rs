use radix_core::{
    invariants::check,
    lock::{LockError, dec_lock, inc_lock},
    node::{Node, NodeId},
    tree::RadixTree,
};
fn tree() -> RadixTree {
    let mut t = RadixTree::new();
    for (parent, token) in [(0, 1), (1, 2), (1, 3)] {
        let id = NodeId(t.nodes.len() as u32);
        t.nodes.push(Node {
            active: true,
            terminal: true,
            key: vec![token],
            pages: vec![token],
            children: vec![],
            parent: Some(NodeId(parent)),
            lock_ref: 0,
            last_access: 0,
        });
        t.nodes[parent as usize].children.push(id);
    }
    t
}
fn counts(t: &RadixTree) -> Vec<u32> {
    t.nodes.iter().map(|n| n.lock_ref).collect()
}
#[test]
fn lock_shared_paths_and_release_in_any_order() {
    let mut t = tree();
    for id in [2, 3, 2, 1] {
        inc_lock(&mut t, NodeId(id)).unwrap();
        check(&t).unwrap();
    }
    assert_eq!(counts(&t), [4, 4, 2, 1]);
    for id in [2, 1, 3, 2] {
        dec_lock(&mut t, NodeId(id)).unwrap();
        check(&t).unwrap();
    }
    assert_eq!(counts(&t), [0, 0, 0, 0]);
}
#[test]
fn lock_rejects_unmatched_unlock_without_changes() {
    let mut t = tree();
    assert_eq!(
        dec_lock(&mut t, NodeId(2)),
        Err(LockError::NotLocked(NodeId(2)))
    );
    inc_lock(&mut t, NodeId(2)).unwrap();
    let before = counts(&t);
    assert_eq!(
        dec_lock(&mut t, NodeId(1)),
        Err(LockError::NotLocked(NodeId(1)))
    );
    assert_eq!(counts(&t), before);
    dec_lock(&mut t, NodeId(2)).unwrap();
    assert!(dec_lock(&mut t, NodeId(2)).is_err());
    assert_eq!(counts(&t), [0, 0, 0, 0]);
}
#[test]
fn lock_errors_are_atomic() {
    let mut t = tree();
    t.nodes[0].lock_ref = u32::MAX;
    let before = counts(&t);
    assert_eq!(
        inc_lock(&mut t, NodeId(2)),
        Err(LockError::Overflow(NodeId(0)))
    );
    assert_eq!(counts(&t), before);
    assert_eq!(inc_lock(&mut t, NodeId(99)), Err(LockError::InvalidPath));
    t.nodes[1].parent = Some(NodeId(2));
    assert_eq!(inc_lock(&mut t, NodeId(2)), Err(LockError::InvalidPath));
    assert_eq!(counts(&t), before);
}
#[test]
fn lock_root_can_be_acquired_directly() {
    let mut t = tree();
    let root = t.root;
    inc_lock(&mut t, root).unwrap();
    assert_eq!(counts(&t), [1, 0, 0, 0]);
    dec_lock(&mut t, root).unwrap();
    check(&t).unwrap();
}
