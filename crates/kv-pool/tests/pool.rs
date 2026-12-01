use kv_pool::{Owner, PageCache, PoolError};
#[test]
fn pool_full_free_and_reallocate() {
    let mut p = PageCache::new(3);
    let pages = p.allocate(1, 3).unwrap();
    assert_eq!(p.allocate(2, 1), Err(PoolError::Exhausted));
    assert_eq!(p.available(), 0);
    p.free_request(1, &pages).unwrap();
    assert_eq!(p.available(), 3);
    let again = p.allocate(2, 3).unwrap();
    assert!(again.iter().all(|id| pages.contains(id)));
    p.check().unwrap();
    let mut empty = PageCache::new(0);
    assert!(empty.allocate(1, 0).unwrap().is_empty());
    assert_eq!(empty.allocate(1, 1), Err(PoolError::Exhausted));
    empty.check().unwrap();
}
#[test]
fn pool_duplicate_insert_and_eviction_account_exactly() {
    let mut p = PageCache::new(8);
    let first = p.allocate(1, 3).unwrap();
    p.insert(1, &[1, 2, 3], &first).unwrap();
    let second = p.allocate(2, 3).unwrap();
    assert_eq!(p.insert(2, &[1, 2, 4], &second).unwrap(), second[..2]);
    assert_eq!(p.available(), 4);
    for page in &second[..2] {
        assert_eq!(p.owner(*page), Some(Owner::Free));
    }
    let id = p.match_prefix(&[1, 2, 3]).last_node;
    p.inc_lock(id).unwrap();
    assert_eq!(p.evict(8), vec![second[2]]);
    assert_eq!(p.available(), 5);
    assert_eq!(p.match_prefix(&[1, 2, 3]).pages, first);
    p.check().unwrap();
    p.dec_lock(id).unwrap();
    assert_eq!(p.evict(8).len(), 3);
    assert_eq!(p.available(), 8);
    p.check().unwrap();
}
#[test]
fn pool_rejects_double_free_wrong_owner_and_invalid_insert_atomically() {
    let mut p = PageCache::new(4);
    let pages = p.allocate(1, 2).unwrap();
    assert_eq!(p.free_request(2, &pages), Err(PoolError::Ownership));
    assert_eq!(
        p.free_request(1, &[pages[0], pages[0]]),
        Err(PoolError::InvalidPages)
    );
    assert_eq!(p.insert(1, &[1], &pages), Err(PoolError::InvalidPages));
    assert_eq!(
        p.insert(1, &[1, 2], &[pages[0], 99]),
        Err(PoolError::Ownership)
    );
    assert_eq!(p.available(), 2);
    p.insert(1, &[1, 2], &pages).unwrap();
    assert_eq!(p.free_request(1, &pages), Err(PoolError::Ownership));
    p.evict(4);
    assert_eq!(p.free_request(1, &pages), Err(PoolError::Ownership));
    p.check().unwrap();
}

#[test]
fn pool_reinsert_after_locked_fork_loses_both_children() {
    let mut p = PageCache::new(32);
    for key in [[2, 1], [2, 0]] {
        let pages = p.allocate(1, 2).unwrap();
        p.insert(1, &key, &pages).unwrap();
    }
    let node = p.match_prefix(&[2, 2]).last_node;
    p.inc_lock(node).unwrap();
    assert_eq!(p.evict(2).len(), 2);
    p.dec_lock(node).unwrap();
    let pages = p.allocate(2, 2).unwrap();
    p.insert(2, &[2, 0], &pages).unwrap();
    p.check().unwrap();
    assert_eq!(p.match_prefix(&[2, 0]).matched_tokens, 2);
}
