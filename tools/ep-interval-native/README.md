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


## EP3 weighted interval lane

Use the same arithmetic engine and original EP3 reference, not EP1
with a widened scope. The `weighted` module has its own query and
receipt type (permits lo < q), the original three R1 branches, five
weighted endpoint terms, exact integer kth-root brackets, and the
sign-dependent log division. Source-specific proof owner in DASHI
PR #1559: GRHEPLocalPowerBudgetExact.powerBudget_potential and
powerBudget_glue. Endpoint potential P(x)=sum_{k>=2}(iroot(x,k)-1)/k,
with every omitted exponent contributing zero. The private section
retains outer caps, potentials and right log bracket; composition
adds the main term, checks both seam coordinates, and retains only
outer endpoints. The power budget is P(hi)-P(lo). No root/cap/log
evaluation or projected-count addition during composition.

    cargo test --release --locked --manifest-path tools/ep-interval-native/Cargo.toml
    cargo build --release --locked --manifest-path tools/ep-interval-native/Cargo.toml
    python tools/ep-interval-native/check_weighted_reference.py /path/to/dashi_agda tools/ep-interval-native/target/release/ep3

Source-written native qualification. The exact pinned original EP1
and EP3 Python scheduler blobs were locally reconstructed and EP3
original self-test passed 108 root brackets, 44 power intervals, 28
endpoint comparisons, 7 schedules, 42 mutations, 2 bounded census,
4 domain refusals. New reference checker blob
15517bcc4f2e06021d12a2ac8d7d11445287de65 passed --reference-only:
36 independent all-integer-power controls, 11 full rational vectors
(5 negative and 6 nonnegative weighted numerators), 5 parenthesizations,
3 seam refusals. Includes all R1 branch boundaries and 4096-bit high
endpoint. Both two- and four-zero children recover 7345 on (3,786435]
for q=3,a=1. Exact conditional/adopted-route numerical lower bound,
not an actual prime enumeration. Native Rust parity/benchmark,
toolchain and formal kernel acceptance remain outstanding.

### Ordered public proof replay and Fourier input admission

`replay-journal dpr1|dpj1 q a lo hi min_checked < proof` independently
checks immutable original DASHI bytes. It never publishes a journal.
Complete count is available only at exhaustion. Cached Pocklington
descriptors include prime labels, exponents and witnesses; local child
references are still checked. Compaction to original DPR1 is optional,
bounded by its original limits, and independently replayed before return.
This is semantic proof preservation, not byte identity, crash recovery
or measured acceleration. The C durable writer remains the persistence
owner. The rollback floor is an independent caller obligation.

`histogram::Histogram` admits an exhausted modulus-one interval or
one exhausted prefix for every distinct residue of the independently
specified modulus (including nonunits). Its modulus cap is 4096.
It is not a V3 field/FFT certificate. The original Fourier owner must
still verify field/order/phase and transform correspondence.

Local commands after obtaining the pinned DASHI checkout:
```sh
cargo build --locked --release --manifest-path tools/ep-interval-native/Cargo.toml
cargo test --locked --release --manifest-path tools/ep-interval-native/Cargo.toml
python tools/ep-interval-native/check_journal_reference.py /path/to/dashi \
  --binary tools/ep-interval-native/target/release/replay-journal
```

A reference diagnostic of the extracted original Python replay functions
checked the literal 7,9,11 fixture: 287 torn prefixes refused, four valid
boundaries, 290 journal bytes and 165 compact snapshot bytes, same two
actual primes and exact exhaustion. Full pinned checker and Rust native
parity remain to be run; these are not native measurements.


### EP3 and exact-census commuting squares

The actual EP3 Section readout now uses a private Ledger
(numerator, power budget, final log bracket). The diagnostic lower
path combines the two child ledgers by W1+W2+2E(m), B1+B2, retaining
the right child's log bracket. Both paths observe the sign afresh.
The corrected merge is test-only, never a new receipt admission API.
The existing weighted reference checker was extended and exact blob
c2258fc07747ba79498ce032bafcc2cc6fe44ca1 executed reference-only:
8 direct/corrected squares, 3 negative-child/positive-join cases,
11 full vectors, 36 independent power controls and 5 parenthesizations.
Using either the left endpoint log or a negative-child denominator
after the positive join produces a different rational result.
The original 0+0 -> 7345 fixture is preserved. This does not make
projected analytical counts additive, and does not establish an
end-to-end speedup: the canonical single EP3 query can be evaluated
directly without splitting.

For exhausted actual-prime histograms (not EP bounds), adjacent
same-modulus sections compose by exact checked bin addition. Scope
is checked independently at chain readout; overlaps, gaps and modulus
changes refuse. The producer's underlying proof bytes remain separate
from this private admitted census. New native tests compare a
literal complete census to two replayed child censuses and fixed-field
linear readouts modulo 17, not an actual V3 FFT. No new prime producer,
field admission or transform implementation. Rust compilation,
native parity and integrated Fourier qualification remain pending.


### Resident exact census -> original V3 (opt-in)

DASHI specialist reference backend at ae1ccaf2a6e4a1a50a53acd1c8042180df2bc469:
the original DynamicGraph now retains immutable section-local CT inputs,
one certified field/chart, shared convolution kernels, original append-only
signed builder and Paid table. ResidentModes caches each coordinate's root
and generation, requests only its missing suffix, and uses existing plus
edges. Old copied root IDs remain valid; a borrow of forwardRoots' vector
does not survive append. Divisor projection has the same fold with separate
immutable inverse CT plans per section, original inflated modes and
separately retained nonunit bins. No stale inverse-cache inputs. Current
total integer mass must be <= the initial bound < field prime; refuses
rather than silently reselecting the field. At most 32 appended sections;
cell/table/trit guards of original V3 remain in force. Refusal during
lazy graph compilation may retain valid compiled subnodes, but publishes
no claimed readout; admitted histogram scope remains current.

The Rust `resident` owner is gated by `v3-resident`, not enabled by
default. Safe construction consumes only independently exhausted private
Histogram. Append independently checks same modulus, adjacency, checked
bin sum and total mass before local ABI publication. Observation owns
interval/generation/chart/mode values; no public foreign spectrum merge.
Projection compares actual original V3 reconstruction against exact
Rust bin folding. Optional signed replay invokes original ScopedDynamicRead
on the actual selected graph bytes/roots; returned scalars are not a
portable semantic certificate. All 15 actual C/C++ source blobs are
checked by build.rs (no fetch), separate C11/C++20 objects linked with
GMP and stdc++. Linux LP64 host-only local feature. No Cargo dependency
additions. The existing full V3 and Rust wrapper tests remain unexecuted
here. New local qualification CLI `resident-v3` accepts explicitly
scoped exhausted DPR1/DPJ1 files and compares each resident read and
projection to the fresh whole-interval backend in the same chart.

```sh
# DASHI checkout containing the pinned source blobs, SLR PR #91 checkout.
export DASHI_V3_ROOT=/path/to/dashi_agda
cargo test --locked --release --manifest-path tools/ep-interval-native/Cargo.toml --features v3-resident
cargo build --locked --release --manifest-path tools/ep-interval-native/Cargo.toml --features v3-resident
# Q bound lo hi mode-list projection-q, followed by triples:
# wire format, independently supplied upper endpoint, proof filename.
tools/ep-interval-native/target/release/resident-v3 49 500 1 500 0,1,41 7 \
  dpr1 100 prefix.dpr1 dpj1 500 suffix.dpj1
```

The example assumes actual exhausted modulus-one proofs for (1,100]
and (100,500]; no proof files fabricated. For the two focused standalone
C++ tests (committed blobs e399bae0, 8c14508f, 7592783f, 0ea364cd
all byte-exact local), optimized and UBSan executed:
```
PASS modes=172 repeated=120 suffix=32 refusals=16 evaluated_cells=3025
PASS comparisons=1102 selected_cells=29345 full_cells=49386 repeat_batches=32 kernel_loads=16 resident_modes=48 resident_repeats=16
```
These exercise actual CT/Paid/ResidentModes and original ConvolutionRows
on bounded independently constructed field/DFT fixtures, not the full
GMP-backed DynamicGraph, Rust link, Pocklington source or signed V3 wire.
No native end-to-end timing claim.

### Independent character qualification

The original resident adapter at DASHI fd251ae3 exports its actual
mixed-radix axes, generators and ordered unit residues. SLR's private
character_witness validates exact phase order, generator closure, full
unit enumeration and exact chart ordering. Signed replay additionally
compares each selected coefficient to the literal character sum over the
independently exhausted histogram, using u128 modular products. This
is not a second FFT or field selector. Field primality remains the
original certificate authority. Nonunits are retained for divisor
projection, not inserted into unit-character coefficients. Direct
qualification is opt-in through the existing signed replay flag, not
charged as paid graph work. Ordinary resident reads still use V3 only.
The direct checker has standalone Rust tests, but Rust/Cargo and the
full V3 include closure were unavailable in the editing environment.


### Explicit capacity renewal and divisor rechart

Inspired by DASHI #1590 source-preserving rechart and trace
non-descent (not a claim that its Eisenstein action is this CRT
chart). Histogram::coarsen folds all admitted integer bins at a
divisor, retaining nonunits and interval identity; rejects finer or
unrelated moduli. Resident::reopen and reopen_with stage a NEW
backend from this exact integer carrier, optionally after adjacent
composition at the old modulus. The caller explicitly chooses target
divisor, bound and target-chart modes. Before returning the new
handle, signed replay and independent character comparison qualify
the requested modes, and original projection(1) verifies total
integer mass. The old handle is untouched even on failure; the new
handle begins at local generation zero. No paid roots, old modular
coefficients or cross-field cache authority transferred. Ordinary
append and original capacity/32-delta refusal unchanged. A full
new-field/chart admission and re-evaluation is charged, not claimed
free. Native regression covers exact divisor fold, nested fold, seam
commutation, failed renewal and old paid-state survival. Rust/V3
compilation remains pending.


### Selected cubic character: field-independent pleccative carrier

Reuse the same-source synthesisChart and conjugateSwaps in DASHI
#1590 PleccativeTrialecticDivisionExact (50fbcea2), not its
Eisenstein lattice/path identity. A validated actual mixed-radix
unit character of exact order three induces residue-indexed phase
labels 0,1,2 and nonunit label 3. CubicSection retains interval,
modulus, literal labels and the checked integer ledger
(M,u,v,N)=(b0+b1+b2,b0-b1,b0-b2,b3). Reconstruction uses
b0=(M+u+v)/3, b1=b0-u, b2=b0-v. Integer divisibility,
nonnegative bins and total u64 capacity enforced at construction
and composition. Conjugation swaps u,v and labels 1,2. Adjacent
sections require identical labels and modulus. Target readout
v+(v-u)*z mod p uses the target's already certified order-three
root and exact same residue partition; inverse character uses
explicit conjugation. No assumption mode indices survive rechart.
The target handle's exact interval and modulus must match.
No serialized admission, new field authority or V3 graph receipt
claimed by evaluate_cubic. Initial acquisition scans histogram
and chart; target matching currently scans labels, so only the
scalar arithmetic is constant-size. No measured speedup. This
carrier cannot recover within-fibre detail, arbitrary characters
or individual nonunit residue bins; preserve the full source for
those consumers. Existing native ABI, pins and dependency graph
unchanged. Source tests cover integer limits, invalid coordinates,
same-field and target-field comparison, conjugation, seam and
original exhausted receipts. Rust/V3 compilation pending.

Independent check_cubic_reference.py blob
e09df99189b09cb52f6ffee9ace42f56d33fc115 executed under timeout90:
6561 coordinate round trips, 48 field observations, 384 seam
squares, 16 conjugates, 16 chart transports, 56 noncubic
refusals. Actual finite unit-group charts Q=7,9,13,21,63,
three auxiliary fields 37,73,109 and bounded independent prime
census through 101. Counterexamples: diagonal mass non-descent,
old-field scalar collision, and nonunit mass not sufficient to
distinguish prime 3 from prime 7 modulo 21. Reference only.


### Joint rank-two cubic carrier / 369 to E8

Two genuinely independent order-three characters (surjectivity onto
all nine labels checked even if some bins are empty) give the exact
joint quotient. JointLedger retains mass, four oriented pleccative
pairs and nonunit mass. Four projective lines (1,0),(0,1),(1,1),(1,2)
recover the nine joint bins by line inversion: sum of the four
incident line populations = mass + 3 times the bin. Composition
reconstructs and checks the bounded nine-bin carrier; same literal
residue labels and adjacent interval required. Any of nine characters
evaluates at an independently admitted target root; no original graph
receipt or arbitrary character sufficiency claimed.

The actual original E8 module decodeZ from T5E8DirectionalLatticeExact
at 50fbcea2 is used on the four coefficient pairs (v,v-u). This is an
integral coordinate bridge, not yet metric equality to that donor.
ramified_blocks is guarded by mass=0 mod 3 and exact divisibility by
1-w, then checks the actual ternary tetracode (s,t,s+t,s+2t) residues.
No forced ramification on incompatible masses. The mathematical
zero-mean A8 plus index-three glue construction has the induced
metric (2/3) sum |F/(1-w)|^2; reference verifies all 240 norm-two
vectors, separate from native prime count and signed graph admission.
check_joint_cubic_reference.py blob 87f353da35628af1c46e3d417dedfa534099e9de
executed locally: 19683 joint round trips, 36 field checks, 32 seam
squares, 9 codewords, 240 roots, determinant 2187, Smith diagonal
1,1,1,3,3,3,3,3,9. SymPy reference only; native Rust and Lean/Agda
kernel still pending. Full histogram retained for other consumers.


### Original E8 metric and normalizer crosswalk

The earlier literal decodeZ map is an integral module chart but
not the census metric or tetracode intertwiner. Repaired using the
actual original E8 Gram and four orthogonal root/phase pairs P,
as in check_joint_normalizer_reference.py. D=I-W, C=P D^-1
maps the ramified tetracode lattice isometrically and bijectively
to the original simple-root basis (C^T Q C=G/3).
K=3P D^-2 maps raw Fourier coefficient F to original coordinates
K F/3; metric_e8_coordinates checks the existing M=0 mod3 glue
admission before returning that integer coordinate vector. Old
e8_coordinates remains the explicitly non-isometric module chart.
Exact original phase equivariance; actual A/B/N and inverse
actors preserve the glued metric lattice. Their signed rational
population transport U has denominator dividing 9 and can be
negative/fractional even at mass 3. normalizer_observation returns
nine numerators of denominator 9, NEVER a new admitted census.
Inverse uses transpose of orthogonal U. GL2(F3) rechart instead
permutes actual phase labels and bins together, so it remains an
admitted consumer of the same original source. New actual-wire
Q=63 native tests all 48 independent pairs and basis changes,
same seam, character parity and metric guard; uncompiled.
Reference script f4d545ab7fc324ff9b89e7166977425d294f96c8
executed 240 actual donor root images, six actors with root set,
glue, metric, phase and no-census checks, all 432 affine relabels.
Only linear relabels are implemented as character basis changes.
No new ABI/pins/dependencies or actual Rust/Lean/Agda execution.


### Original E8 Smith history and carry-aware normalizer (10 December)

Consume metric_e8_coordinates only on the admitted M=0 mod 3 fibre.
The original unimodular Smith chart S and inverse are taken from
T5E8RamifiedHistoryExact 88b4128f, and actors from
T5E8NormalizerHistoryExact 2990316f. In that chart L=S D S^-1 is
four copies of [[0,1],[-3,3]]. Digit split uses the original
GeometricFourierRamifiedDigitInductionExact cb1d0586 convention:
t=y mod 3, tail=(x-t-floor(y/3), x-t), lift=(t,t).
Every depth retains four ternary digits and a signed integer tail;
81^n is quotient cardinality, NOT prime count or physical history.

For a central actor X, X L=L X; for a reversing actor X,
X L=L T X where T=2I-L, T^6=I. At level i apply X_i=T^i X
(for central actors X_i=X). Starting with carry 0, split
carry_i+X_i lift(digit_i) to obtain the next transformed digit and
carry. At depth n the new tail is carry_n+X_n tail. This gives
prefix equivariance and exact signed reconstruction without
enumerating the quotient. transport_prefix omits the tail and
cannot reopen the original lattice point. The signed history API
is deliberately separate from any histogram or receipt admission.

Native source commits cd0bc7fb, b095bc06, df8250e4, 4161d2b1.
ramified is independent of the V3 feature; JointCubicSection
ramified_history borrows the source and uses the guarded metric
crosswalk. Scope, augmentation and nonunit mass remain on source.
Fixed depth cap 64, checked i128 arithmetic, no new dependency.
Source tests include all six actors, inverse and prefix checks,
81-state image permutations, malformed digit and overflow
refusals, and direct comparison to the previous signed 9U path.
Local independent SymPy/Python reference checked the literal
Smith matrices, twist and phase identities; 486 depth-one images
and 1536 signed carry/roundtrip/inverse/prefix cases through depth64.
The local reference was not a Rust compile or kernel run.

Next priority is a locked local build, actual V3 resident parity,
proof-byte refinement, crash recovery and measured cost. This
history is not ordered prime history, no signed observation is
promoted to census, no RH/GRH proof or speedup claim.


### All augmentation fibres and sharp compatibility depth (10 December)

See [source-boundary component diagram](ramified-source-boundary.puml),
[reference checker](check_scaled_census_reference.py),
[native history](src/ramified.rs), and [literal-wire regression](src/journal.rs).

The original integer-root condition M=0 mod 3 remains correct.
But scale root coordinates by three to obtain a complete integer
chart for every mass: z=A h, M=sum h, h=(M*1+B*z)/9. Here A=3J F_coeff,
B=3 F_full^-1[:,1:] J^-1 from the already repaired metric frame.
AB=9I8, BA=9I9-11^T, A1=0, 1^TB=0. All columns of A agree
mod3 at a nonzero vector, so z divisible by3 iff source mass
divisible by3. The inverse on arbitrary signed candidates requires
all nine numerators divisible by9. Nonnegative bins require the
additional sign/capacity test; neither supplies a prime receipt.

D^2=-3W0 and D^4=9W0^2. An integral root r uses z=3r:
compatibility is constant on D^2 cosets and not D cosets.
For arbitrary scaled root z it is constant on D^4 cosets, not
D^3 cosets. These sharp bounds are on unrestricted signed
candidates; do not claim nonnegativity from a prefix without a
separate bound or tail. For one original actor on an admitted
source, every entry of its old 9U numerator is 1 mod3. Mass
not divisible by3 therefore refuses immediately; otherwise use
the integral root's first two layers. Do not apply the one-actor
shortcut to an already transformed signed observation or arbitrary
actor word (an actor followed by its inverse recovers the source).

Same-mass nonnegative abstract fixtures (1,1,1,1,1,1,1,1,1) and
(1,0,2,0,2,1,2,1,0) have equal depth-one root prefix, but actor A
returns numerator vectors (9,...,9) and (12,3,12,12,12,3,12,21,-6).
Not asserted to be literal realizations on the same prime interval.

ScaledCensusObservation keeps mass, nonunit mass, and the full
scaled signed history, with private source constructor, inverse
numerators, algebraic nonnegative bins and reversible actor
transport. JointCubicSection retains source scope and labels;
normalizer_integer_compatible is the source-only shortcut.
census_prefix_integral refuses short/malformed prefixes. No new
field, graph or census authority, no dependencies or ABI changes.

Exact independent reference script blob
1728f24a9ae18bbfa28de2f29d3bdaca133f5c80 executed locally under
timeout90; 19683 roundtrips, 118098 actor congruences, 96 literal
source CRT basis pairs, 864 field readouts and sharp depth controls.
Native source matrix literals separately compared with the old
signed numerator and original Smith actor paths for all six actors.
Native V3 journal regression extends the original exhausted
interval (1,5] (primes 2,3,5) at Q63 (unit mass2, nonunit1) and
Q91 (unit mass3, nonunit0); tests fresh, composed, renewed,
all six signed actors, integral/scaled history and source retention.
Rust/Cargo unavailable here: these native test bodies are not
compiled or executed. No CI, merge or performance claim.


### Exact source anchor and restart boundary (10 December)

See [anchored store](src/journal_store.rs), [native regression](src/journal.rs),
and [independent publication reference](check_anchored_journal_reference.py).

The original DPJ1 format remains unchanged. A decision-count rollback
floor is not exact proof identity: two valid original frames for 9
can use strong rejection by 2 or divisor 3. Both yield the same
composite bit and public count, but differ in the proof bytes.

AnchoredJournal::attach replays the independently supplied exact
DPJ1 anchor at the expected scope and floor, checks the current
regular file begins with the same bytes, and replays that file.
Only complete unrestricted coverage can create a Histogram.
A compacted DPR1 export has separately verified semantics but
cannot replace an anchored DPJ1 byte history.

append_many stages a nonempty batch of original DPR1 frames,
checks all record/byte caps and that the live path still matches
the attached image, independently replays the entire candidate
DPJ1 image, then writes a same-directory create-new pending file,
syncs it, atomically renames, and syncs the parent directory.
append delegates to the one-frame batch. No valid earlier frame
is published if a later frame fails. Stale handles refuse.
A pre-existing pending file is never removed automatically.
A post-rename directory-sync error is PublicationUncertain:
reattach against the independent anchor; do not blindly retry.

Preconditions: local Unix filesystem with the required rename
and sync semantics, trusted directory, externally serialized
writer, independent caller-owned anchor. Not an authentication
protocol, hostile-directory defense, concurrent writer lock or
power-loss certification. Anchor advancement/durability is an
external responsibility. Full bytes are replayed and written once
per batch: O(image bytes) I/O and original certificate replay cost.
Repeated singleton appends may have quadratic total I/O; batching
reduces publication frequency, not the asymptotic cost of a full
rewrite. No measured native speedup or durable cached field claim.

Native source tests cover valid/invalid append, exact source
substitution, stale handles, pending file refusal, every torn
final-frame byte, independent floor, scope, batch equivalence
and compacted snapshot separation. An unrestricted DPJ1 (1,5]
restart reconstructs exact histograms and, with the existing V3
feature, compares fresh chart, all modes and all 48 independent
joint cubic pairs at Q63/Q91, plus all six signed E8 actors.
This recomputes derived state; it does not persist paid graph cells.

Independent Python/SymPy reference blob
6aa9e8aa6ce0e8f08f6e0135ac0b291022116280 executed locally:
1164 anchor/truncation comparisons (four anchors × 291 cuts),
valid same-count substitution rejected, six actual child-process
stop stages in a real temporary filesystem, 40/140/190/290-byte
frame boundaries. Before rename the old image remained visible;
after rename the new image did. Not physical power interruption.
Rust/Cargo and Lean/Agda unavailable; native and kernel tests
remain unexecuted. No CI, merge or compliance certification.
