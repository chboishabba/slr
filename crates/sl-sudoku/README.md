# DASHI Sudoku native reference engine

Owner: Johl Brown / DASHI. Ordinary exact-cover search is prior art (Knuth,
Algorithm X, Dancing Links, 2000); the DASHI contribution is the proposed
consumer-indexed residual/reopening and costed collective-contraction extension,
not the invention of exact-cover or minimum-support branching.

## Build / acceptance
From repository root: `cargo test --offline --locked --manifest-path crates/sl-sudoku/Cargo.toml`.
This crate is intentionally an isolated dependency-free workspace for local
acceptance; no ITIR/Python semantics, CI changes, or existing SLR service edits.
Rust 1.78+ is needed. No native compilation receipt exists yet.

Public entry points: solve(order, clues, node_budget), verify(order, clues, board).
Order is box width; side = order². Input 0 denotes blank; digits are 1..side.
The explicit implementation cap is order 9, not an asymptotic theorem.
Search returns up to two verified boards and cumulative work metrics.
Unique and Unsatisfiable require exhaustive search (or contradictory clues);
Multiple requires two distinct boards; BudgetExhausted is not a decision.

## P0 roadmap (proof leads development leads run)
- S0 source-written: four-fibre topology, exact bitset candidate removal,
  support counts, reversible journal, deterministic minimum-support branch.
- S1 source-written: independent board witness receiver; 288-board 4x4 oracle
  comparison over 256 clue sets; 9x9, 16x16, conflict, budget, rollback tests.
- S2 open: local Rust execution, independent Agda kernel acceptance and
  implementation-to-formal incidence/index/transition correspondence.
- S3 open: stronger joint contraction (matching/Hall sets, alternating paths,
  certified multi-fibre exclusion); use current state as authoritative.
- S4 open: costed native observer selection and checkpoint/reopening certificate
  replay; node budget is not a wall-time or instruction budget. Counters do not
  include allocation, initialization, verification, or all machine work.
- S5 open: proof-producing search failure/uniqueness replay and independent
  DLX / SAT / bitset solver comparators; benchmark generalized orders, report
  full acquisition, rejected branches, memory, restoration, wall clock.
- S6 open: consumer-relative quotient sufficiency; compare binary and ternary
  indexing, spectral proposals checked by exact witnesses, adversarial
  interacting cores. No uniform polynomial acquisition or P/NP claim.

Formal source: chboishabba/dashi_agda branch
agent/dashi-sudoku-exact-cover-20261208. P vs NP controlling PR #1548.
The native reference is ordinary exact cover; improved collective contraction
must beat that baseline with all costs charged. No GPU requirement.
