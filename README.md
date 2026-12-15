# sensiblaw-rs

From-scratch Rust foundation for SensibLaw, built against the current DASHI/SensibLaw proof and optimisation contracts rather than porting the legacy Python module graph one-for-one.

## Architecture and production performance

Read the [SLR source/world architecture overview](docs/architecture/slr_source_world_architecture.md) and [shared-carrier dataflow](docs/architecture/slr_source_world_architecture.puml) before modifying parser, PNF, recursive discovery or proof interfaces. The original parser/PNF carrier serves candidate discovery directly; numeric publication is a separate live proof-demand lane. The overview records authority boundaries, retained compatibility paths and the existing four economy regression gates.

## Current slice

- `sensiblaw-core`: revision-scoped spans, packed fibre-local sentence carrier, typed head failures, candidate semantic fibres, direct PNF deltas/residuals, natural child-to-parent transport, outward-only paragraph fusion, and fail-closed generation publication.
- `sensiblaw-parity`: opt-in direct/reference certification over consumer-visible semantic observations; it is not part of the mandatory production hot path.
- `sensiblaw-semantic-expansion`: richer candidate-only semantic surface with explicit scope/attachment residuals and retained alternative fibres.
- `sensiblaw-semantic-admission`: fail-closed candidate→admitted-local-delta boundary requiring an explicit non-parser resolution receipt; rejected/unresolved fibres retain evidence.
- `sensiblaw-legal-follow-plan`: typed legal-source planning over persisted compatible revisions; missing compatible authority remains acquisition work and no network client exists in the planner.
- `sensiblaw-evidential-reopen`: evidential PNF handoff plus sparse consumer/query/policy reopening over explicit reverse dependencies.
- `sensiblaw-proof-search-scheduler`: **experimental candidate-only** offline-first scheduler: proof gap → minimum proof-reduction threshold → multi-axis Pareto frontier → selected local/persisted/live strategy receipt. Live AustLII/JADE is represented only as a governed strategy requirement; this crate performs no network I/O.
- `sensiblaw-proof-search-loop`: **experimental candidate-only** offline return loop: selected persisted/local move → local artefact receipt → evidential/PNF bridge → reviewed proposition correspondence → frontier delta → sparse wake → reschedule. It fails closed if any claimed-offline artefact reports network work and still cannot promote correspondence to truth, holding, admission, or publication.
- `sensiblaw-legal-runtime`: consolidated production-capstone surface for M2.5 through M4.A: mixed-family canonical-evidence persist/replay, reviewed-world→WrongType element evaluation, source-realised rule evaluation with exceptions/defeaters/burdens, adaptive Australian calibration campaigns, restart/replay and projection-only matter/issue workspaces.
- `sensiblaw-expanded-cert`: expanded semantic parity/performance runner plus typed residual-frontier accounting.
- `sensiblaw-stream`: streaming parser-observation consumer that compiles each closed sentence immediately and stages candidate generations without granting publication authority.
- `fixtures/legal_semantic_conformance_v0_1.tsv`: exact gold consumer-object fixtures plus explicit producer gaps.
- `python/spacy_stream.py`: replaceable spaCy sidecar using paragraph/sentence-framed TSV; parser output is observation evidence only.
- `python/gwb_prepare.py`: canonical order-independent GWB v0.1 source projection with family-membership validation and source/projected hashes.
- `python/gwb_full_run.py`: lower-level deadlock-safe, preload/hash-verified sustained spaCy→Rust GWB runner.
- `python/gwb_certify.py`: strict user-facing full-GWB certification entrypoint; exposes no subset option and rechecks complete-corpus receipt identity.
- `python/gwb_expanded_certify.py`: two-pass expanded semantic certification; v0.3 also requires exact residual-kind accounting across passes.
- `scripts/bench_stream.py`: concurrent spaCy/Rust benchmark enforcing the published total-walltime gate `T_total <= 2 * T_spaCy_parse`.

The parser sidecar never owns canonical semantic state; Rust owns deterministic compilation and publication boundaries.

## Roadmap

SLR is the production SensibLaw runtime; DASHI/Agda is the golden semantic/reference layer.

- [Production roadmap](docs/ROADMAP.md)
- [Graph-first P0 phases, deliverables and regression ledger](docs/roadmap/graph_first_incremental_world_p0.md)
- [Capability-sized sprint board](docs/SPRINTS.md)

The current critical path is: verify/close the Sprint-2 mixed-family persisted replay gate -> compose the already-rich formal legal machinery into the production Rust evaluator -> run a persisted adaptive Australian legal capstone -> product projections. Digital-ESD is now a regression/capstone workload, not a core-development lane. A compile-only, one-file, or one-adapter tranche is progress inside a milestone, not a completed sprint.

SLR is the production **legal consumer/admission runtime** over the wider ITIR world fabric. It does not own every notion of state: WorldMonitor-style evidence health, StatiBaker temporal observer memory, Casey possibility/workspace state, and Agda/Lean formal/reference work remain distinct authorities. Source-addressable observations enter SLR through canonical evidence/review boundaries; legal interpretation must preserve exact source revision/span/structured-coordinate provenance and never infer applicability or truth from acquisition alone.

## Build

```sh
cargo test --workspace
cargo run -p sensiblaw-proof-search-scheduler --example offline_pabai
cargo run -p sensiblaw-proof-search-loop --example offline_pabai_loop
cargo test -p sensiblaw-legal-runtime
cargo run -p sensiblaw-legal-runtime --example legal_runtime_capstone -- artifacts/legal-runtime-capstone
cargo build --workspace
python3 scripts/verify_source_contract.py
python3 scripts/verify_proof_search_scheduler_contract.py
python3 scripts/verify_proof_search_loop_contract.py
# Full GWB / semantic frontier runs: see docs/GWB_TRANCHE.md and docs/LEGAL_SEMANTIC_ADMISSION.md
```

## Proof-search scheduler boundary

Until the corresponding Agda proof-search ABI has an exact-head kernel receipt, the Rust scheduler and return loop are deliberately experimental and candidate-only. A live strategy may be ranked as a research candidate, but `require_offline_execution` rejects implicit execution and requires a separately governed adapter. No semantic authority, legal authority, admission, publication, crawling, polling, or implicit HTTP execution is available from either proof-search crate.

The current execution cost vector keeps network requests, pacing delay, citation depth, document breadth, cache misses, local-byte cost, parser/PNF cost, semantic-assessment cost and operator-review cost separate from expected proof reduction, discrimination, authority fitness, novelty and coverage gain. Cheap-but-useless moves are filtered before Pareto comparison.

The return loop preserves the existing evidential boundary: parser/PNF is a local observation, reviewed correspondence can narrow or contest a proof frontier, and sparse reopening wakes only explicitly dependent consumer fibres. None of those receipts by themselves assert world truth or a legal holding.

## Direct-delta execution laws

See `docs/DIRECT_DELTA.md`, `docs/PROOF_OBLIGATIONS.md`, `docs/GWB_TRANCHE.md`, and `docs/LEGAL_SEMANTIC_ADMISSION.md`. The mandatory direct path is designed around zero sentence-local DB crossings, zero production parser-token writes, zero unchanged-relation writes, and zero parent rescans of closed sentence interiors.

Candidate semantics are not legal authority. The admission layer requires an exact candidate-matched resolution receipt, preserves unresolved/rejected evidence, and still exposes no publication API. Residual counts and priority scores are workflow diagnostics only, never semantic confidence or truth scores.


## Sprint 1 classification transport

Classification acquisition is ordered:

```text
local/revisioned P31/P279 slice
  -> route-aware Zelph/HF snapshot
  -> governed revision-pinned live Wikidata
```

Optional specialised-slice configuration:

```sh
SLR_WIKIDATA_P31_P279_SLICE=/path/to/p31-p279-slice.json
SLR_WIKIDATA_P31_P279_SLICE_REF=immutable-snapshot-ref
```

General Zelph/HF configuration remains:

```sh
SLR_ZELPH_WIKIDATA_SOURCE=/path/to/manifest.json
SLR_ZELPH_SNAPSHOT_REF=immutable-snapshot-ref
SLR_ZELPH_EXECUTABLE=zelph
SLR_ZELPH_LANGUAGE=en
```

A slice miss is not ontology negation. A general-snapshot fallback is still a
snapshot; only actual live fallback revokes snapshot simultaneity.
