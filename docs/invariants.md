# Invariants

Rules the tree must hold after every operation. `invariants::check` enforces them.

- Evictable tokens + protected tokens == total tokens stored in the tree.
  Why: the accounting that decides how much memory can be freed must add up.
- A node with `lock_ref > 0` is never evicted, and neither is any ancestor of it.
  Why: a running request depends on its whole prefix path staying in memory.
- Splitting an edge never changes the token sequence of any path from the root.
  Why: a split is a representation change; it must not change what is cached.
- Every internal node has at least 2 children or is a locked/valid terminal (no unary chains left uncompressed).
  Why: a radix tree is only compact if single-child chains are merged.
- `lock_ref` of a parent >= max `lock_ref` of its children.
  Why: locking a child locks its path, so a parent can never look less pinned than a child.
- Matching a prompt never returns pages for tokens that were not an exact prefix.
  Why: returning KV pages for a non-matching prefix would silently produce wrong output.

## Current checker scope

`check` validates root shape, nonempty edges, parent/child links, reachability,
unique sibling first tokens, one page entry per token, unique page ownership,
and parent lock counts. Evicted slots are marked inactive and IDs are never reused. All active nodes must be reachable; inactive slots must not be reachable.

Split preservation, eviction safety and matching correctness require operation
history and are verified by operation tests, rather than a single snapshot.
Token accounting currently has no independent counters to compare. Every live
node owns one distinct page entry per token. Non-root unary nodes must be
terminal or locked. Terminal metadata records inserted sequence endpoints.
Parent counters must cover the sum of immediate child lock counts.

Insertion preserves the existing suffix node ID and children when splitting,
and copies its lock count into the new prefix node. Active locks can therefore
be released using their original node IDs. Duplicate incoming prefix pages are
returned to the caller; only pages for the uncached suffix become tree-owned.
Incoming pages must be distinct allocations not already owned by the tree.

Eviction scans unlocked leaves by `(last_access, NodeId)`, removing whole edges.
Matching updates recency and now requires mutable access. Insertion also updates
recency. `evict_pages` returns released page IDs; `evict` returns their count.
Redundant unlocked unary nodes are compressed after eviction and unlock.
Inactive arena slots retain no pages and are not reused; arena metadata can grow
with repeated insertion/eviction until a future reclamation strategy is added.
