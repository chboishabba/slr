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

    cargo test --release --locked --manifest-path tools/ep-interval-native/Cargo.toml
    cargo build --release --locked --manifest-path tools/ep-interval-native/Cargo.toml
    python tools/ep-interval-native/check_reference.py /path/to/dashi_agda tools/ep-interval-native/target/release/slr-ep-interval

Use the exact specialist revision above for parity. The offline Python
check is test-only, never production execution. Direct dependencies are
exact version pins. Cargo.lock is a registry-index-derived candidate
(including autocfg 1.5.0) and actual cargo --locked acceptance remains pending. The crate is isolated from
the main SLR workspace until its qualification, avoiding unrelated
Cargo.lock changes. Native CLI accepts independent expected q,a,lo,hi
followed by explicit comma-separated leaf partitions. Its stdout is
the existing receipt JSON, and stderr reports arithmetic work counts.

For subsequent formal acceptance feed the output to the existing
specialist check_grh_ep_unconditional.py with all expected query fields.
No local proof or kernel acceptance is claimed by this crate.

## Boundaries and matched-work benchmark

External typed receipts are refused if the rational denominator is not
positive or the numerator/denominator are not reduced. This is needed
because a caller can construct a raw Ratio. Admission also checks the
partition length before cloning it. The port includes the original
bounded geometric search as Engine::search. Query::fixed_width_handoff
returns only the original six arguments for the existing fixed-width
consumer and refuses out-of-width queries, zero target or over-budget
inputs. It does not execute or independently certify the consumer.

    timeout 90 cargo test --release --locked --manifest-path tools/ep-interval-native/Cargo.toml matched_fold_benchmark -- --ignored --nocapture

Warm recomputation versus retained fold is measured on the same
16-rectangle partition; both results are checked against the same
complete Section. Initial admission and formal/prime acceptance are
outside timing. Reports timings and exact number of replayed rectangles.
These are source-written test and benchmark commands; Rust/Cargo are
not available in the current working runtime. No measurements yet.


## Exact pinned vectors

The local reference checker validates the exact Git blob identity of
the scheduler (3772aca09b47ecf09deab3ccf078a3803a60abdf), and SHA256 of
six canonical full JSON vectors. The two-zero fixture also embeds the
exact 340-digit numerator / 335-digit denominator in the Rust unit test.
Reference-only regeneration is deliberately a distinct command:
    
    python tools/ep-interval-native/check_reference.py /path/to/dashi_agda --reference-only

This cannot be reported as native execution. To consume the actual
fixed-width acquisition plan, use the original audited native receiver
with the six values from Query::fixed_width_handoff. The wide journal
is not silently converted to a fixed-width query. It remains separate
original native acquisition authority.


## Existing actual-prime consumer qualification

Use already-existing DASHI receiver sources, not a new primality or
coverage solver. Build the original receivers in the pinned DASHI
checkout with their original documented commands (GMP required).
Run the native-to-consumer regression:

    python tools/ep-interval-native/check_consumer.py /path/to/dashi_agda tools/ep-interval-native/target/release/slr-ep-interval /path/to/ep-handoff /path/to/ep-wide-handoff

It obtains receipts from the native CLI, independently replays them
with the existing reference receiver, and passes only original query,
independent target and budget to the existing fixed and wide programs.
Uses original independent fixed-width and DPR1/DPJ1 proof replay
checkers. Tests INCOMPLETE/FOUND/EXHAUSTED, zero analytic count not
equal to exhaustion, journal resume, zero witness budget, and explicit
wide scope. New harness is source-written; not yet executed against
native binaries. No fabricated receipt or caller-supplied proof flag.

Cargo.lock v3 was constructed from exact published crates.io index
records for the selected versions (all non-yanked); only enabled default
feature dependencies are listed. It is a candidate, not Cargo-generated
evidence. Run cargo --locked to verify dependency resolution.
