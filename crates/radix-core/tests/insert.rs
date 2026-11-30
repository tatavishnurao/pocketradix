mod common;
use common::Oracle;
use radix_core::{
    invariants::check,
    lock::{dec_lock, inc_lock},
    tree::RadixTree,
};
#[test]
fn insert_splits_prefixes_extensions_and_duplicates() {
    let mut tree = RadixTree::new();
    let mut oracle = Oracle::new();
    let sequences = [
        vec![1, 2, 3, 4],
        vec![1, 2, 5, 6],
        vec![1],
        vec![1, 2, 3, 4],
        vec![1, 2, 3, 4, 7],
        vec![],
    ];
    for (i, seq) in sequences.iter().enumerate() {
        let before = tree.match_prefix(seq);
        let pages: Vec<_> = (0..seq.len()).map(|j| (100 * i + j) as u32).collect();
        let returned = tree.insert(seq, &pages);
        assert_eq!(returned, pages[..before.matched_tokens]);
        oracle.insert(seq);
        check(&tree).unwrap();
        let result = tree.match_prefix(seq);
        assert_eq!(&result.pages[..before.matched_tokens], &before.pages);
        assert_eq!(
            &result.pages[before.matched_tokens..],
            &pages[before.matched_tokens..]
        );
        for stored in &sequences[..=i] {
            for end in 0..=stored.len() {
                assert_eq!(
                    tree.match_prefix(&stored[..end]).matched_tokens,
                    oracle.longest_match(&stored[..end])
                );
            }
        }
    }
}
#[test]
fn insert_split_preserves_locked_ids_children_and_pages() {
    let mut tree = RadixTree::new();
    tree.insert(&[1, 2, 3, 4], &[10, 11, 12, 13]);
    tree.insert(&[1, 2, 3, 4, 5], &[20, 21, 22, 23, 24]);
    let locked = tree.match_prefix(&[1, 2, 3, 4]).last_node;
    inc_lock(&mut tree, locked).unwrap();
    tree.insert(&[1, 2, 9], &[30, 31, 32]);
    tree.insert(&[1], &[40]);
    check(&tree).unwrap();
    assert_eq!(tree.match_prefix(&[1, 2, 3, 4]).last_node, locked);
    assert_eq!(
        tree.match_prefix(&[1, 2, 3, 4, 5]).pages,
        [10, 11, 12, 13, 24]
    );
    dec_lock(&mut tree, locked).unwrap();
    check(&tree).unwrap();
    assert!(tree.nodes.iter().all(|n| n.lock_ref == 0));
}
#[test]
fn insert_rejects_length_mismatch_before_mutation() {
    let mut tree = RadixTree::new();
    let before = format!("{tree:?}");
    assert!(
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| tree.insert(&[1, 2], &[10])))
            .is_err()
    );
    assert_eq!(format!("{tree:?}"), before);
}
