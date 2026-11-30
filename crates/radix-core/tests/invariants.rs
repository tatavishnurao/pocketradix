use radix_core::{
    invariants::check,
    node::{Node, NodeId},
    tree::RadixTree,
};
fn valid() -> RadixTree {
    let mut tree = RadixTree::new();
    tree.nodes.push(Node {
        key: vec![1, 2],
        pages: vec![10, 11],
        children: vec![],
        parent: Some(tree.root),
        lock_ref: 0,
        last_access: 0,
    });
    tree.nodes[0].children.push(NodeId(1));
    tree
}
#[test]
fn invariants_accept_valid_trees() {
    assert!(check(&RadixTree::new()).is_ok());
    assert!(check(&valid()).is_ok());
    let mut tree = valid();
    tree.nodes[0].lock_ref = 2;
    tree.nodes[1].lock_ref = 1;
    assert!(check(&tree).is_ok());
}
#[test]
fn invariants_reject_broken_rules() {
    let cases: Vec<(&str, RadixTree)> = vec![
        ("root", {
            let mut t = valid();
            t.root = NodeId(99);
            t
        }),
        ("root", {
            let mut t = valid();
            t.nodes[0].key.push(8);
            t
        }),
        ("edge", {
            let mut t = valid();
            t.nodes[1].key.clear();
            t
        }),
        ("pages", {
            let mut t = valid();
            t.nodes[1].pages.pop();
            t
        }),
        ("page_ownership", {
            let mut t = valid();
            t.nodes[1].pages[1] = 10;
            t
        }),
        ("siblings", {
            let mut t = valid();
            t.nodes[0].children.push(NodeId(1));
            t
        }),
        ("topology", {
            let mut t = valid();
            t.nodes[0].children.push(NodeId(99));
            t
        }),
        ("topology", {
            let mut t = valid();
            t.nodes[1].parent = None;
            t
        }),
        ("topology", {
            let mut t = valid();
            t.nodes[0].children.clear();
            t
        }),
        ("locks", {
            let mut t = valid();
            t.nodes[1].lock_ref = 1;
            t
        }),
    ];
    for (rule, tree) in cases {
        assert_eq!(check(&tree).unwrap_err().rule, rule);
    }
}
