use radix_core::{
    evict::{evict, evict_pages},
    invariants::check,
    lock::{dec_lock, inc_lock},
    tree::RadixTree,
};
fn total(t: &RadixTree) -> usize {
    t.nodes
        .iter()
        .filter(|n| n.active)
        .map(|n| n.pages.len())
        .sum()
}
#[test]
fn evict_uses_actual_access_recency() {
    let mut t = RadixTree::new();
    t.insert(&[1, 2], &[10, 11]);
    t.insert(&[3, 4], &[12, 13]);
    t.match_prefix(&[1, 2]);
    assert_eq!(evict(&mut t, 0), 0);
    assert_eq!(evict_pages(&mut t, 1), [12, 13]);
    assert_eq!(t.match_prefix(&[3, 4]).matched_tokens, 0);
    assert_eq!(t.match_prefix(&[1, 2]).pages, [10, 11]);
    check(&t).unwrap();
}
#[test]
fn evict_locked_paths_survive_and_can_be_unlocked() {
    let mut t = RadixTree::new();
    t.insert(&[1, 2, 3], &[10, 11, 12]);
    let id = t.match_prefix(&[1, 2, 3]).last_node;
    inc_lock(&mut t, id).unwrap();
    t.insert(&[1, 2, 4], &[20, 21, 22]);
    assert_eq!(evict_pages(&mut t, usize::MAX), [22]);
    check(&t).unwrap();
    assert_eq!(evict(&mut t, 10), 0);
    assert_eq!(t.match_prefix(&[1, 2, 3]).pages, [10, 11, 12]);
    dec_lock(&mut t, id).unwrap();
    check(&t).unwrap();
    assert_eq!(evict(&mut t, 10), 3);
    assert_eq!(total(&t), 0);
    check(&t).unwrap();
}
#[test]
fn evict_cascades_and_breaks_ties_by_id() {
    let mut t = RadixTree::new();
    t.insert(&[1], &[10]);
    t.insert(&[1, 2], &[20, 21]);
    t.insert(&[1, 2, 3], &[30, 31, 32]);
    assert_eq!(evict_pages(&mut t, 10), [32, 21, 10]);
    check(&t).unwrap();
    t.insert(&[7], &[70]);
    t.insert(&[8], &[80]);
    for n in &mut t.nodes {
        n.last_access = 0;
    }
    assert_eq!(evict_pages(&mut t, 1), [70]);
    check(&t).unwrap();
}
#[test]
fn evict_compresses_unlocked_fork_without_losing_pages() {
    let mut t = RadixTree::new();
    t.insert(&[1, 2, 3], &[10, 11, 12]);
    t.insert(&[1, 2, 4], &[20, 21, 22]);
    let before = total(&t);
    let freed = evict_pages(&mut t, 1);
    assert_eq!(freed, [12]);
    assert_eq!(total(&t) + freed.len(), before);
    check(&t).unwrap();
    assert_eq!(t.match_prefix(&[1, 2, 4]).pages, [10, 11, 22]);
    t.insert(&[1, 2, 5], &[30, 31, 32]);
    check(&t).unwrap();
}
