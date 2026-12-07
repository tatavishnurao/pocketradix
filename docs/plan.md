# Plan

| Problem | File | Test gate | Milestone |
|---|---|---|---|
| radix tree (match, split, insert) | crates/radix-core/src/tree.rs | proptest vs Oracle, 10,000 cases | 1 |
| locks | lock.rs | no locked node is ever evicted | 1 |
| LRU eviction | evict.rs | invariants hold after every op | 1 |
| KV page pool | crates/kv-pool | pool size matches hand computation | 2 |
| model forward | crates/runner (config and flat CPU KV foundation) | greedy tokens match Hugging Face for 50 tokens; pending | 3 |
| scheduler + measurement | crates/scheduler, bench/ (not created yet) | tailbench TTFT/ITL on shared-prefix workload | 4-6 |

## Verification review (2026-12-01)

Run `cargo fmt --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace`.

| Scope | Evidence | Remaining gate |
|---|---|---|
| T0–T4 CPU tree | Oracle hand cases, split/page tests, invariant failure tests, 10,000 generated insert/match cases | Random tests provide evidence, not exhaustive proof |
| T5–T7 ownership under pressure | Fixed 32-page pool, 10,000 generated sequences of up to 79 insert/match/lock/unlock/evict/allocate/free operations; invariants and ownership checked after each operation; oracle tracks surviving prefixes | T8 deterministic trace/replay now passes its pressure scenario |
| Phase A+B exit | Current tests cover cached-prefix agreement, locked-page survival and page conservation under pressure | CPU pressure and trace/replay gates pass; this is test evidence rather than an exhaustive proof |
| T9–T12 engine | Runner config and flat CPU KV layout exist; scheduler and benchmark are absent | Weight loading, GPU forward pass, HF token comparison, cache on/off equivalence, streaming boundaries, concurrency baseline, fairness, TTFT/ITL and memory measurements remain unverified |

## T9 first slice

`crates/runner` reads local Hugging Face model dimensions and calculates the
full-context f32 KV footprint without allocating it. `FlatKv` allocates a chosen
number of positions and indexes separate key and value arrays by layer,
position, KV head, and head dimension. Shape validation and independent
read/write behavior have focused tests. This storage is a CPU layout prototype;
model weights, tokenization, rotary embeddings, attention kernels, generation,
and the five-prompt Hugging Face comparison remain the T9 completion gate.

T7 adds a private cache tree and owner ledger: every page is free, request-owned,
or tree-owned. Insert automatically releases duplicate prefix pages; eviction
returns pages already released. Allocation and invalid ownership operations are
atomic. `check()` compares the ledger against actual tree pages and the free list.
This CPU model assigns one page per token; GPU KV storage and byte sizing are not
implemented. Request IDs must identify allocation lifetimes: callers must not
reuse stale page handles. The raw radix-core API remains a lower-level API whose
callers must enforce ownership; the pool wrapper enforces these transitions.

The pressure suite exposed and fixed an eviction bug: removing all children of
a locked fork must preserve the remaining prefix as terminal so a later
extension satisfies the compression invariant. A deterministic regression and
the generated failing seed are retained.

T6 eviction scans the arena and keeps inactive slots; metadata growth and
scan costs remain engineering limits. No engine throughput or latency benefit
can be claimed from these CPU correctness tests.

## T8 trace and replay

`cargo run --example replay` emits JSON lines and verifies an identical replay.
Opt-in `kv_pool::trace::TracedCache` owns its PageCache and records allocation,
free, insertion, match, lock, unlock and eviction, including rejected operations.
Each split has a separate event line. Each operation includes inputs, outcome,
and pre/post cache state: node IDs, page IDs, timestamps, locks, owner ledger,
clock and free-list order. Eviction is explained by selecting unlocked leaves
in `(last_access, node ID)` order from the recorded state, cascading after each
removal. A header and checked footer detect incomplete traces. Replay checks
all outcomes, split events and states, running ownership/invariant checks after
every operation. It rejects edited, reordered or truncated records.

Snapshots currently use Rust Debug text inside versioned JSON: replay is for
the same implementation, with no compatibility promise across code versions.
Tracing buffers full snapshots in memory and is intended for CPU diagnostics,
not production performance measurement. Calls through bare PageCache/radix-core
are not traced. The replay example covers pressure and lock protection; the
32-page randomized pressure suite remains a separate gate. Model correctness,
GPU memory sizing, serving and latency/throughput remain unverified until T9–T12.
