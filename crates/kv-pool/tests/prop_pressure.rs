use kv_pool::{Owner, PageCache};
use proptest::prelude::*;
proptest! {
 #![proptest_config(ProptestConfig::with_cases(10_000))]
 #[test]
 fn prop_pressure(ops in prop::collection::vec((0u8..5, prop::collection::vec(0u32..4,0..13),0usize..40),1..80)) {
    let mut pool=PageCache::new(32);
    let mut model: Vec<(Vec<u32>,Vec<u32>)>=vec![];
    let mut locks=vec![];
    for (request,(op,key,budget)) in ops.into_iter().enumerate() {
        match op {
            0 => {
                if let Ok(pages)=pool.allocate(request as u64,key.len()) {
                    pool.insert(request as u64,&key,&pages).unwrap();
                    let stored=pool.match_prefix(&key).pages;
                    model.push((key.clone(),stored));
                }
            }
            1 => {
                let result=pool.match_prefix(&key);
                pool.inc_lock(result.last_node).unwrap();
                locks.push((result.last_node,key.clone(),result.pages));
            }
            2 => { if let Some((id,_,_))=locks.pop() { pool.dec_lock(id).unwrap(); } }
            3 => {
                let freed=pool.evict(budget);
                for (tokens,pages) in &mut model {
                    let keep=pages.iter().position(|p| freed.contains(p)).unwrap_or(pages.len());
                    pages.truncate(keep); tokens.truncate(keep);
                }
            }
            _ => {
                if let Ok(pages)=pool.allocate(request as u64,budget) {
                    pool.check().unwrap();
                    pool.free_request(request as u64,&pages).unwrap();
                }
            }
        }
        pool.check().unwrap();
        let expected=model.iter().map(|(s,_)| s.iter().zip(&key).take_while(|(a,b)|a==b).count()).max().unwrap_or(0);
        prop_assert_eq!(pool.match_prefix(&key).matched_tokens,expected);
        for (_,key,pages) in &locks {
            let matched=pool.match_prefix(key);
            prop_assert!(matched.pages.starts_with(pages));
            for &page in pages { prop_assert_eq!(pool.owner(page),Some(Owner::Tree)); }
        }
    }
 }
}
