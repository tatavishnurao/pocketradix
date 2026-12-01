//! Fixed-capacity page ownership for requests and a radix cache.
pub mod trace;
use radix_core::{
    evict::evict_pages,
    invariants,
    lock::{self, LockError},
    node::NodeId,
    tree::{PrefixMatch, RadixTree},
};

/// Exactly one owner exists for every page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Owner {
    Free,
    Request(u64),
    Tree,
}
/// A rejected operation leaves ownership unchanged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PoolError {
    Exhausted,
    InvalidPages,
    Ownership,
    Invariant(String),
}
/// Capacity is measured in page IDs, with one page per token in the CPU model.
#[derive(Debug)]
pub struct PageCache {
    tree: RadixTree,
    owners: Vec<Owner>,
    free: Vec<u32>,
}
impl PageCache {
    pub fn new(capacity: u32) -> Self {
        Self {
            tree: RadixTree::new(),
            owners: vec![Owner::Free; capacity as usize],
            free: (0..capacity).rev().collect(),
        }
    }
    pub fn capacity(&self) -> usize {
        self.owners.len()
    }
    pub fn available(&self) -> usize {
        self.free.len()
    }
    pub fn owner(&self, page: u32) -> Option<Owner> {
        self.owners.get(page as usize).copied()
    }
    pub fn tree(&self) -> &RadixTree {
        &self.tree
    }
    /// Allocates all requested pages or leaves the pool unchanged.
    pub fn allocate(&mut self, request: u64, count: usize) -> Result<Vec<u32>, PoolError> {
        if count > self.free.len() {
            return Err(PoolError::Exhausted);
        }
        let mut pages = Vec::with_capacity(count);
        for _ in 0..count {
            let page = self.free.pop().expect("capacity checked");
            self.owners[page as usize] = Owner::Request(request);
            pages.push(page);
        }
        Ok(pages)
    }
    fn validate(&self, request: u64, pages: &[u32]) -> Result<(), PoolError> {
        let mut seen = std::collections::HashSet::new();
        for &page in pages {
            if !seen.insert(page) {
                return Err(PoolError::InvalidPages);
            }
            if self.owner(page) != Some(Owner::Request(request)) {
                return Err(PoolError::Ownership);
            }
        }
        Ok(())
    }
    fn release(&mut self, pages: &[u32]) {
        for &page in pages {
            self.owners[page as usize] = Owner::Free;
            self.free.push(page);
        }
    }
    pub fn free_request(&mut self, request: u64, pages: &[u32]) -> Result<(), PoolError> {
        self.validate(request, pages)?;
        self.release(pages);
        Ok(())
    }
    /// Transfers suffix ownership to the tree and automatically frees duplicate
    /// incoming prefix pages. Returned IDs are already free, not caller-owned.
    pub fn insert(
        &mut self,
        request: u64,
        key: &[u32],
        pages: &[u32],
    ) -> Result<Vec<u32>, PoolError> {
        if key.len() != pages.len() {
            return Err(PoolError::InvalidPages);
        }
        self.validate(request, pages)?;
        let duplicates = self.tree.insert(key, pages);
        for &page in pages {
            self.owners[page as usize] = Owner::Tree;
        }
        self.release(&duplicates);
        Ok(duplicates)
    }
    pub fn match_prefix(&mut self, key: &[u32]) -> PrefixMatch {
        self.tree.match_prefix(key)
    }
    pub fn inc_lock(&mut self, node: NodeId) -> Result<(), LockError> {
        lock::inc_lock(&mut self.tree, node)
    }
    pub fn dec_lock(&mut self, node: NodeId) -> Result<(), LockError> {
        lock::dec_lock(&mut self.tree, node)
    }
    /// Returns pages already released back to the free list.
    pub fn evict(&mut self, count: usize) -> Vec<u32> {
        let pages = evict_pages(&mut self.tree, count);
        self.release(&pages);
        pages
    }
    /// Checks actual tree ownership and the free list against the owner ledger.
    pub fn check(&self) -> Result<(), PoolError> {
        invariants::check(&self.tree)
            .map_err(|e| PoolError::Invariant(format!("{}: {}", e.rule, e.detail)))?;
        let mut actual = vec![false; self.capacity()];
        for node in &self.tree.nodes {
            if !node.active && !node.pages.is_empty() {
                return Err(PoolError::Ownership);
            }
            for &page in &node.pages {
                let Some(entry) = actual.get_mut(page as usize) else {
                    return Err(PoolError::Ownership);
                };
                if *entry || self.owner(page) != Some(Owner::Tree) {
                    return Err(PoolError::Ownership);
                }
                *entry = true;
            }
        }
        let mut free = std::collections::HashSet::new();
        for &page in &self.free {
            if !free.insert(page) || self.owner(page) != Some(Owner::Free) {
                return Err(PoolError::Ownership);
            }
        }
        for (i, owner) in self.owners.iter().enumerate() {
            if (*owner == Owner::Tree) != actual[i]
                || (*owner == Owner::Free) != free.contains(&(i as u32))
            {
                return Err(PoolError::Ownership);
            }
        }
        Ok(())
    }
}
