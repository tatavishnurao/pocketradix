# pocketradix

A RadixAttention-style prefix cache for LLM serving, starting with a pure-CPU, zero-dependency tree crate.

Milestone 1 in progress: CPU radix tree

Completed: Phase A, T0–T4 (oracle, arena, match, insert/split, invariant checks).
Phase B: T5 path locks, T6 LRU eviction, T7 fixed page pool, and T8 trace/replay implemented. Next: T9 (model forward pass).

## Layout

- `Cargo.toml`, `rust-toolchain.toml`, `rustfmt.toml`: workspace and tooling
- `.github/workflows/ci.yml`: fmt, clippy, test
- `docs/plan.md`, `docs/invariants.md`: plan and tree rules
- `crates/radix-core/src`: `lib`, `node`, `tree`, `lock`, `evict`, `invariants`
- `crates/radix-core/tests`: `oracle` (reference model), `prop_tree` (proptest)

## Plan

See [docs/plan.md](docs/plan.md).

## License

Apache-2.0. See [LICENSE](LICENSE).

Verification evidence and remaining engine gates: [docs/plan.md](docs/plan.md).

Run `cargo run --example replay` for a JSON-lines trace and verified replay under memory pressure.
