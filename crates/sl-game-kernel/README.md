# DASHI native game kernel (2026-12-08)

Johl Brown / DASHI programme; reference chess move generation by Jordan Bray's chess crate 3.2.0 (https://docs.rs/chess/3.2.0/chess/). This is an isolated SLR Rust crate, intentionally not yet added to the parent workspace/lockfile. No new Python product semantics. Related branches: [formal consumer](https://github.com/chboishabba/dashi_agda/tree/research/dashi-game-kernel-20261208), [RTX consumer roadmap](https://github.com/chboishabba/dashiRTX/tree/research/dashi-game-kernel-20261208).

## Source-written
- Shared Game interface, exact finite-horizon score range, budgeted baseline and persistent optimistic interval frontier. Each expansion charges one visited node and records child generation separately; neither is a wall-clock bound. A bound refers only to the declared rules, horizon and leaf evaluator. Unknown alternatives retain their full range.
- Demand selection excludes children unable to change the parent value; a certified move is horizon-optimal (ties allowed). No uncalibrated neural bounds. Retained nodes support repeated refine calls without restarting.
- Query-keyed observation retention checks exact stored dependency values. Producer completeness is a distinct proof obligation. Countercontrol: omitted castling coordinate produces an invalid retention.
- Exact 8x8 quadtree partition / dirty mask; spatial locality alone is not adequacy.
- Chess library-backed legal transitions, material/checkmate/stalemate evaluation, perft, castling collision, finite-horizon CLI. No history-dependent draw, UCI, custom legal generator or full FIDE terminal implementation yet.
- Sudoku: validation, MRV branching, bounded existential search, acquired solution witness. No uniqueness proof or incremental constraint propagation yet.

## Acceptance and next controlling welds
1. Run exact-head Agda and Rust checks; generate and pin dependency lockfile, verify dependency licensing/source, then join parent workspace.
2. Native reference tests: start perft through d4 and Kiwipete through d3; add special moves, invalid states, full history and reversible transaction tests. Independent Stockfish differential; current adapter uses an external rules library.
3. Extend finite frontier to exact state/horizon/history transpositions and dependency-indexed observer reopening. Formalize min/max interval induction and selection completeness, then actual Rust refinement correspondence. Current Agda source proves the castling projection collision in a rule fixture and strict dominance, not the full Rust implementation.
4. Actual Sudoku uniqueness and native incremental row/column/box incidence; Go rule/ko/scoring identity.
5. Native frame ABI to dashiRTX: producer state/parent/query identity, complete dependency values, changed mask, exact-vs-heuristic flag, acquisition meter and payload. Reject stale frames. No rendering code in this crate; no parallel rules in RTX.
6. Integrate spectral/LILA scoring only after exactness; evaluate matched cost and strength against dense search and Stockfish. GPU execution not attempted.

## Local verification boundary
Independent Python finite models: 10,000 baseline max/min interval/budget cases, 10,000 retained-frontier cases, one extremal early-stop and 21 quadtree partition cases passed. These were equivalent finite controls, NOT execution of the committed Rust or Agda. cargo, rustc and agda unavailable. Native perft, Sudoku adapter, frame integration, performance and UCI remain unaccepted.

Planned native checks (once compilers and dependency closure available):
```sh
cargo test --manifest-path crates/sl-game-kernel/Cargo.toml
cargo run --release --manifest-path crates/sl-game-kernel/Cargo.toml -- perft 4
cargo run --release --manifest-path crates/sl-game-kernel/Cargo.toml -- chess 3 10000
```
No GitHub CI or GPU run requested or claimed.


## Go continuation (2026-12-08)
Native Go module `src/go.rs`: six-word color bitboards, nonperiodic board neighbors, exact component and liberty flood, incident multi-group capture, suicide rejection, positional superko with exact persistent board history, pass exemption, two-pass raw area scoring (no external dead-stone adjudication), twice-komi, transactional rejection, checked J+1 undo, shared Game and retained frontier CLI. Supports 2–19 board widths and twice-komi -100..100. Current leaf estimator is stone count, not certified ownership. Search values refer only to chosen horizon and estimator.
`cargo test --manifest-path crates/sl-game-kernel/Cargo.toml go::tests`
`cargo run --release --manifest-path crates/sl-game-kernel/Cargo.toml -- go 9 15 2 5000`
Optional zero-based row-major points or pass tokens replay exact history. The commands are acceptance specifications, not a request to run before remaining formal/native gates are ready.
P0: G0 rules source and G2 inverse source written; G1 bitboards written but group/liberty cache not incremental (incident flood only); G3 persistent exact history written, no history-safe transposition canonicalization; G4 life/death, ladders/seki/ko threats open; G5 separator adequacy open; G6 influence and G7 strategic search open (shared finite frontier wired); G8 Vulkan, G9 GTP/SGF, G10 KataGo differential, G11 workspace and frame ABI open. Existing frontier materializes all children and is not a bounded-memory 19x19 search. Native Rust tests and Agda proof kernel not executed. No CI or GPU invocation.


Independent finite model execution: 22,175 candidate-transition comparisons across reachable 2x2 states at depths 0..8, local incident enemy-group scan versus whole-board enemy-group scan, exact board restoration for accepted placements. This is independent Python control evidence, not committed Rust execution. Reachable same-board history collision (0-based row-major): replay A = pass,1; replay B = 0,1,2,pass,3,1. Both reach (empty,White,empty,empty), Black to play, zero consecutive passes; placement 0 allowed in A and forbidden by superko in B. Native regression added; still unexecuted.

## Continuation — history, exact memoization and native spatial transport

Source-written: `history.rs` (structural 68-byte position key, legal EP normalization, observed repetition history, claim actions, automatic draws, conservative dead-material cases, snapshot undo); `memo.rs` (exact value cache keyed by current position, canonical repetition multiplicities, clock, history completeness, claimed status and horizon); `frame.rs` (DGF1 binary frame codec and ordered receiver); `view.rs` (quadtree-guided display refresh, dense comparator). The original board-only adapter remains a perft/reference donor; chess CLI now uses history-aware state. Replay retains chronology; search quotient omits it only for this fixed evaluator/rules model. The full FIDE dead-position theorem and missing pre-FEN history remain open. Claim-by-move does not alter placement; equivalent claim actions are collapsed when an immediate claim exists.

DGF1 is a full snapshot baseline, not a bandwidth-compressed delta or authenticated protocol. Snapshot validation checks structure and exact dirty receipts, not rule legality of untrusted sources. Each producer must use a unique stream identity. Frame length = 129 + 68*n bytes (1 <= n <= 16384); all integers LE. See dashiRTX GAME_ENGINE_ROADMAP.md for the layout. Frame view has no duplicate game semantics.

New executable paths, not yet run with Rust:
```sh
cargo test --manifest-path crates/sl-game-kernel/Cargo.toml
cargo run --release --manifest-path crates/sl-game-kernel/Cargo.toml -- bench 3 10000
cargo run --release --manifest-path crates/sl-game-kernel/Cargo.toml -- frames 0123456789abcdef0123456789abcdef e2e4 e7e5 g1f3 undo > /tmp/game.dgf
cargo run --release --manifest-path crates/sl-game-kernel/Cargo.toml -- view-frames < /tmp/game.dgf
```

New independently executed local Python controls: 94,626 abstract count/clock transport cases; 4,096 two-square dirty-mask cases; 4,160 randomized quadtree incremental/dense cases across 0..64 changed cells; one independent fixed-layout encoding (129-byte header + 68-byte key = 197 bytes). These are independent finite controls, not native source executions. The first layout assertion incorrectly expected 128 bytes; corrected to actual 129 and reran successfully. Earlier verification entries are inherited and not re-executed in this continuation. cargo/rustc/agda not installed. No CI or GPU.

Remaining: native compile/lockfile/workspace acceptance; actual Agda/Rust legal transition and quotient correspondence; compact reversible delta, incremental counts and attack incidence; merge exact memo into persistent frontier DAG, charged cache/memory and wall-time comparison; full FIDE dead-position adjudication and UCI; Sudoku uniqueness and Go; actual graphical RTX integration, Fourier/LILA, independent Stockfish and hardware benchmark.


## Go canonical and incremental continuation
GoKey canonicalizes current board and the complete positional history set under ONE common D4 action, retaining size, komi, side and passes; exact equality, not hash-only. Shared existing memo.rs generalized to ValueMemo<MemoGame>, preserving Memo alias for HistoryChess and adding GoMemo. Exact horizon values only; no cached orientation-dependent move or persistent DAG yet. Unknown intervals use each game's score limit. Group cache retains only supports whose support+rim are disjoint from placed/captured dirty points; rebuilds affected components, restores prior Arc on undo. Candidate legality uses cached group liberties and merged supports. TwoEyeCertificate checks two distinct empty singleton eyes wholly surrounded by one group; conditional survival against opponent play while owner does not destroy the witness, not universal life/death or Benson completeness. No territory promotion.
Independent Python finite model (not Rust execution): reachable distinct 2x2 states through depth 7, 11,295 candidates, 4,442 accepted incremental-vs-full group refresh comparisons, 18,072 state-symmetry comparisons and 90,360 transformed transition comparisons passed; previous concrete history collision independently replayed. Rust/Agda unavailable. Source regressions cover full cache rebuild/undo, D4 history, horizon-sensitive memo reuse, collision refusal and two-eye recheck. Remaining: actual native acceptance; more efficient indexed group lookup, key formation and persistent history set; proof of full board rule correspondence, life/death and separators (global ko/turn), persistent frontier DAG, protocol, strength and measured runtime. No GPU/CI run.


## Go shared DAG / regional fixed-point continuation
Recovered existing dag.rs action-oriented Go integration from parallel work (head 60f0417d); no duplicate DAG. Go CLI now reports pass-alive regions, uses existing DAG, and go-bench compares baseline, retained tree, DAG and canonical memo under one horizon and nominal expansion/probe budget, with independent cost meters and wall time. Not a cost-normalized strength benchmark. Go history now maintains eight sorted Arc<Vec<Board>> exact sets; placement transforms only new board, pass shares history, undo restores prior Arc. Oriented key shares identity set; canonical key shares chosen transformed set. Membership binary search; still copies eight vectors per placement and hashes/compares full sets for interning. No bounded memory claim. Group lookup indexed by point; refresh still rebuilds index, only affected groups are flooded. 
PassAlive implements conservative Benson-style greatest fixed point on initially empty monochromatically enclosed regions: remove regions with any deleted boundary chain, delete chains with fewer than two distinct vital regions, repeat. A region is vital iff every point is a liberty of that chain. D. B. Benson, Life in the Game of Go, Information Sciences 10 (1976), https://www.sciencedirect.com/science/article/pii/0020025576900591 . No classification of omitted groups as dead; no complete Benson treatment of occupied enclosed regions, seki, or arbitrary owner moves. No heuristic territory promotion. Tests include two multipoint eyes vs one, actual two-round boundary cascade, and orbit replay/undo.
Independent local Python control this turn: enumerated 12,675 valid static 3x3 boards (each group has a liberty); 342 nonempty color certificates survived exhaustive reachable opponent-only legal placements with superko/termination disabled. 18,072 orbit-set comparisons and 20,160 transformed insertions across reachable 2x2 histories through depth 7 (insertions also from depth 7) passed. This is independent finite evidence, not byte-identical Rust or Agda execution. Native cargo/rustc/agda unavailable. No GPU/CI. Remaining: memory-bounded history/DAG (persistent structural set rather than vector copies), canonical action transport, full native proof correspondence, full Benson and other tactical analysis, separator interface sufficient under global history, spectral influence, Go frame/protocol and KataGo differential/strength. Do not run until source/acceptance gates ready.
