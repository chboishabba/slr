# EP interval sections — SLR native numerical lowering

Original source: [specialist #1559 at 52988934](https://github.com/chboishabba/dashi_agda/tree/529889348f7927b8e414465911bd5c5d85e4e2c6).
Original EP1: Ernvall-Hytonen–Palojarvi, DOI 10.1090/MCOM/3691.
The Python scheduler and Lean emitter remain the reference and formal
acceptance owners. This Rust crate is a numerical candidate producer,
not a new prime-distribution theorem, prime certificate, or actual
prime coverage solver. Actual prime acquisition stays with existing
native consumers; the only emitted handoff is the original query plus
the exact EP analytical receipt.

Private Section retains the exact partition, main term and outer caps.
Admission replays external typed receipts against an independent query.
Composition uses exact rational addition, cap equality and partition
concatenation, without invoking Engine. Fresh integer count is computed
at the consumer boundary. The 4096-bit / 32-rectangle scope is retained;
signed residue input is limited to 4096 bits before canonicalization.
Caches are bounded to 256 entries each (clear on full); cache eviction
does not change arithmetic. Costs include arbitrary-precision rational
arithmetic and point copying; no measured speedup is claimed.

## Local qualification (no CI)

From SLR repository root, with Rust/Cargo available:

    cargo generate-lockfile --manifest-path tools/ep-interval-native/Cargo.toml
    cargo test --release --locked --manifest-path tools/ep-interval-native/Cargo.toml
    cargo build --release --locked --manifest-path tools/ep-interval-native/Cargo.toml
    python tools/ep-interval-native/check_reference.py /path/to/dashi_agda tools/ep-interval-native/target/release/slr-ep-interval

Use the exact specialist revision above for parity. The offline Python
check is test-only, never production execution. Direct dependencies are
exact version pins; generated Cargo.lock and actual transitive
dependency/build acceptance are pending. The crate is isolated from
the main SLR workspace until its qualification, avoiding unrelated
Cargo.lock changes. Native CLI accepts independent expected q,a,lo,hi
followed by explicit comma-separated leaf partitions. Its stdout is
the existing receipt JSON, and stderr reports arithmetic work counts.

For subsequent formal acceptance feed the output to the existing
specialist check_grh_ep_unconditional.py with all expected query fields.
No local proof or kernel acceptance is claimed by this crate.
