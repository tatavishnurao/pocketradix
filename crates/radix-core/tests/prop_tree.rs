//! Property tests: `RadixTree` must agree with the `Oracle` model.

mod common;

use common::Oracle;
use proptest::prelude::*;
use radix_core::tree::RadixTree;

proptest! {
    #![proptest_config(ProptestConfig::with_cases(10_000))]

    #[test]
    fn match_prefix_agrees_with_oracle(
        seqs in prop::collection::vec(prop::collection::vec(0u32..4, 0..13), 0..20),
        query in prop::collection::vec(0u32..4, 0..13),
    ) {
        let mut oracle = Oracle::new();
        let mut tree = RadixTree::new();
        let mut next_page = 0u32;
        for s in &seqs {
            oracle.insert(s);
            let pages: Vec<_> = (next_page..next_page + s.len() as u32).collect();
            next_page += s.len() as u32;
            let before = tree.match_prefix(s);
            let returned = tree.insert(s, &pages);
            prop_assert_eq!(returned, pages[..before.matched_tokens].to_vec());
            prop_assert!(radix_core::invariants::check(&tree).is_ok());
            for cached in &seqs {
                for end in 0..=cached.len() {
                    prop_assert_eq!(tree.match_prefix(&cached[..end]).matched_tokens, oracle.longest_match(&cached[..end]));
                }
            }
        }
        prop_assert_eq!(
            tree.match_prefix(&query).matched_tokens,
            oracle.longest_match(&query)
        );
    }
}
