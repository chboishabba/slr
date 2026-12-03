# SensibLaw / SLR Sprint Board

## Controlling P0 — graph-first incremental world

[Graph-first P0 phases, deliverables and function-level regression ledger](roadmap/graph_first_incremental_world_p0.md) is the binding cross-sprint contract for recursive source arrival, indexed world extension and auxiliary materialisation. It preserves the original M7 and production authority boundaries, names the exact remaining regressions, and requires original measured gates plus graph-local acceptance. No canonical JSON ledger, per-article whole-world reconstruction or auxiliary store. Runtime closure remains open.

This board is capability-sized. A sprint is not a file, adapter, semaphore or
provider patch; it closes only when the corresponding production capability is
demonstrated, persisted and replayable.

## Sprint 1 — Complete the recurrent acquisition machine — CERTIFIED CLOSED

**Deliverable**

```text
Residual
  -> ProducerPlan
  -> bounded physical acquisition
  -> candidate evidence
  -> explicit review
  -> payment
  -> W(n+1)
  -> re-diagnose
  -> repeat
```

restartably, without transport or acquisition evidence acquiring semantic
authority.

### M1.1 — Canonical physical acquisition plan

Semantic requests are resolved before scheduling:

```text
semantic request
  -> provider-specific resolution
  -> internal node / exact source coordinate
  -> physical acquisition objects
```

For Zelph/HF classification the preferred path is:

```text
P31/P279 specialised slice
  -> route-aware general snapshot
  -> governed revision-pinned live fallback
```

Production contract:
- logical QIDs are not the concurrency domain;
- physical objects are deduplicated before concurrency;
- repeated logical requests for one object are coalesced;
- no ordinary path is defined as "load all adjacency";
- acquisition plans and transport are inspectable/receipted.

Runtime owner:
`sl-world-expansion-runtime::sprint1_acquisition_machine` plus
`gwb_supervised_type_closure`.

### M1.2 — Bounded transport

The canonical transport ABI enforces:
- cache hit -> zero network;
- at most five distinct cold physical objects per transport batch;
- same physical object x N requests -> at most one acquisition;
- mixed snapshot + live -> not snapshot-simultaneous;
- incomplete/truncated object -> abstain;
- retrieval failure is not ontology negation.

The transport receipt exposes:
- logical request count;
- resolved-node count;
- planned object references;
- unique physical objects;
- cache hits/misses;
- coalesced gets;
- remote gets;
- bytes fetched;
- live fallbacks;
- peak cold-batch width;
- truncation/abstention state;
- deterministic receipt digest.

After this gate, transport is infrastructure unless telemetry supplies a
counterexample.

### M1.3 — Generic producer execution

One controller ABI executes materially different producer families. The Sprint 1
gate is demonstrated for at least:
- `ClassificationEvidence` -> P31/P279;
- `IdentitySource` -> Wikidata/persisted identity evidence;
- `AuthoritySource` -> governed legal authority/OALC producer.

The controller validates candidate-only/non-promoting evidence regardless of
family. The planner/review ontology remains owned by the existing
`sl-consumer-residual`, `sl-residual-planner`, `sl-route-selector`,
`sl-route-executor`, and `sl-reviewed-evidence-payment` crates.

### M1.4 — Reviewed recurrent world expansion

The production invariant is:

```text
W0
 -> diagnose R0
 -> select/execute producer
 -> candidate evidence
 -> explicit review/payment
 -> persist reviewed hop
 -> W1
 -> diagnose R1
 -> ...
```

Existing GWB adaptive runtime already provides the reviewed atomic-hop and
post-hop re-diagnosis machinery. Sprint 1 treats it as a production invariant:
- producer families may change between hops;
- new residuals may emerge;
- rejected/blocked evidence remains ledgered;
- acquisition alone never pays a semantic residual;
- no fixed queue may masquerade as adaptivity.

### M1.5 — Restart/replay equivalence

The existing PostgreSQL `context.gwb_adaptive_hop_receipt` chain is the durable
campaign receipt. Sprint 1 adds strict replay validation:
- hop indexes must be consecutive;
- each hop must name the previous receipt;
- `world_before(n+1) == world_after(n)`;
- every receipt remains candidate-only/non-promoting;
- replay reconstructs the exact latest world digest, receipt head, producer
  history and review outcomes.

`load_and_replay_campaign_head` performs this check directly against the
persisted PostgreSQL ledger.

### Sprint 1 exit gate

```text
M1.1 physical plan             source-written + tests
M1.2 bounded transport        source-written + tests
M1.3 generic producer exec    source-written + tests
M1.4 reviewed recurrence      existing generic runner + adaptive capstone test
M1.5 restart/replay           strict validator + capstone replay + durable PG audit
```

Certified at exact SLR head `4bc8ce04eee4d79ccf15ef9131d80c8e19647bfb`: workspace tests passed, the persisted PostgreSQL campaign replayed with an intact hop/world chain and non-promotion invariants, and the corresponding Agda golden modules typechecked green. The certified Sprint-1 branch is intentionally left unchanged after those receipts.

## Sprint 2 — Canonical evidence convergence — CLOSURE GATE

**Single deliverable:** world, legal-source and narrative evidence converge on
one canonical evidence/provenance substrate.

Work package:
- **M2.1 one evidence manifestation envelope — paid**;
- **M2.2 one SourceRevision -> exact-anchor -> Observation substrate — paid**;
- **M2.3 shared reviewed-evidence reducer ABI — paid / certified**;
- **M2.4 provider normalisation — paid at the production capability level**;
- **Digital-ESD adaptive screening (P0-A through P0-G) — application workload complete; retained as regression/capstone corpus**;
- **M2.5 cross-family persisted replay — sole remaining closure gate unless an existing differently named owner is located**.

Document/PDF work is generic infrastructure. A new corpus does not justify a new evidence substrate or parser architecture absent a concrete failing fixture.

## Sprint 3 — Reviewed world -> legal issue graph

**Single deliverable:** one production SLR runner consumes reviewed,
source-addressable world observations and source-realised legal rules, evaluates
the existing WrongType/legal algebra without silent promotion, emits residuals,
and survives persist/restart/replay.

Sprint 3 is recut into three capability gates rather than eight greenfield
projects:

- **M3.A reviewed world -> WrongType issue state**
  - reviewed facts/events stay distinct from source observations;
  - element dispositions use the existing
    `Satisfied | Unsatisfied | Contested | Unresolved` semantics;
  - statistical-study, sensor/health, finance, narrative and Wikidata
    coordinates are optional typed facets over canonical source-addressed
    observations, not new canonical evidence universes.
- **M3.B source-realised legal evaluator**
  - Rust parity for the existing Agda rule algebra:
    premises, exceptions, defeaters, conditions/burdens, jurisdiction,
    temporal validity, authority role, applicability, violation, liability and
    remedy;
  - defence structure reuses WrongType/rule roles rather than one universal
    boolean.
- **M3.C adaptive Australian legal capstone**
  - one generic persisted runner across the existing Mabo, Pabai, Cullen/NSW
    CLA and GLJ calibration lanes;
  - proof/search + discriminator/experiment-planning machinery selects
    consumer-relevant residual work;
  - persist/restart/replay reproduces issue state, residuals and source links.

SLR is a legal consumer/admission runtime over the wider ITIR world fabric. It
does not replace WorldMonitor evidence-health state, StatiBaker temporal
observer state, Casey possibility/workspace state or formal/reference workers.

## Sprint 4 — Product projections

**Single deliverable:** user navigation over the already-built reasoning and
world fabric without introducing a second ontology.

Every displayed semantic/derived node should support the same basic affordance:
source preview/open, why/dependency path, cited-by/cites-where where meaningful,
downstream uses, revision lineage and unresolved residuals. A proof tree,
timeline, Sankey/ribbon and source pane are projections of underlying objects,
not competing truth stores.

## Definition of sprint complete

A sprint closes only when:
- Rust implementation exists;
- relevant Agda golden contract is at parity;
- deterministic tests pass;
- persisted/replayable receipt exists;
- at least one end-to-end campaign demonstrates the capability;
- semantic/promotion firewalls remain fail-closed.

A compile-only or unit-only tranche is progress inside a sprint, not a sprint.


### Current M2.1 tranche

The first convergence owner is `sensiblaw-core::canonical_evidence::EvidenceManifestation`.

Existing Wikidata, Wikipedia and OALC producer artifacts now lower into that carrier through the current world-observation adapters. This is a convergence adapter over already-paid acquisition paths, not a new producer or scheduler.

M2.1 and M2.2 are paid with exact Rust and Agda receipts. M2.2 uses one exact-anchor ABI: character ranges for text and structured coordinates for graph evidence, with compiler tokens revision-bound and persisted PG legal slices projected into the same carrier.

M2.3 is paid: the shared reviewed-evidence reducer received exact Rust workspace and Agda kernel receipts, while the persisted Sprint-1 campaign continued to replay without semantic promotion.

### Current M2.4 tranche

M2.4 is now source-written in
`sl-world-expansion-runtime::sprint2_provider_normalisation`.

It reuses existing provider artifacts rather than adding new acquisition paths:

```text
Wikidata property artifact
Wikipedia acquired article
OALC exact legal source
cache-first persisted legal source
locally ingested official DOCX/PDF
        ↓
EvidenceManifestation
        ↓
EvidenceSourceRevision
        ↓
EvidenceSpan
        ↓
EvidenceObservation
        ↓ explicit review
ReviewedCanonicalEvidence
        ↓
SharedEvidenceReducer
```

Provider-specific evidence may not bypass the canonical carrier, explicit review,
or the shared reducer. Wikidata uses a structured coordinate; article/legal
whole-revision observations may remain whole-revision anchors until a narrower
reviewed span is available.

Official court/document acquisition is also normalised only after local
ingestion has fixed a source identity, exact source revision and byte digest.
A PDF may use the canonical PdfDocument family; an official legal document may
use LegalAuthority. Ingestion still creates no legal authority or semantic
payment.

The cache-first path retains whether canonical evidence came from an exact
PostgreSQL hit or an acquire→persist path. Exact PG hits retain zero network
requests; post-persist verification likewise retains zero network requests.
The stored source revision and resolution receipt remain the evidence identity
coordinates after normalisation.

M2.4 is now treated as paid at the production capability level after the final
SLR merge/verification. M2.5 cross-family persisted replay remains the sole
Sprint-2 closure gate unless an equivalent differently named replay owner is
identified.

### Digital-ESD adaptive screening (P0-A through P0-G) — IMPLEMENTED

Full adaptive screening pipeline implemented in
`scripts/run_digital_esd_adaptive_screening.py` with
`scripts/prepare_digital_esd_fulltext_index.py` for the P0-G gate.

Seven stages:
- **P0-A** screening_initialization — ledger load, run identity, 43,996 records
- **P0-B** source_collection_and_triage — domain triage (5 domains, ~8,757 candidates)
- **P0-C** fulltext_index_preparation — generic full-text index construction
- **P0-D** candidate_assessment_generation — deterministic scoring (threshold 0.5)
- **P0-E** review_calibration_tranche — 439-record calibration subset
- **P0-F** fulltext_retrieval_and_verification — generic full-text retrieval/verification
- **P0-G** verified_fulltext_gate — final full-text index receipt **43,996 records / 43,996 verified / 0 failed**

The 43,996-record ledger is at `fixtures/digital_esd_ledger.tsv`.
Agda owners at `Agda/digital_esd/` (`DigitalESDAdaptiveScreeningExecutionExact.agda`,
`DigitalESDAdaptiveScreeningExecutionRegression.agda`).
Source documents at `DASHI/Education/`.

All stages produce deterministic SHA-256 digests and persisted run state
in `artifacts/digital_esd/`. Digital-ESD is now a regression/capstone workload:
large-corpus denominator integrity, adaptive review, duplicate/report-family
handling, generic PDF/full-text ingestion and candidate-vs-review authority.
It must not become an ESD-specific core evidence subsystem.

### Digital-ESD selective full-text materialisation (HDD-safe sparse cache)

The 43,996-record ERIC metadata universe is cheap metadata. Full-text
PDFs are intentionally sparse. The formal boundary is:

```
43,996 metadata rows  !=  43,996 materialised full-text files
unreviewed record      !=  eligible for full-text batch
include|probable        !=  automatic download
cached artifact         !=  SourceAuditAdmission
unprocessed artifact    !=  safely evictable
```

The default corpus state is `metadataOnly`. Full-text materialisation
proceeds as an on-demand sparse cache over the review frontier, never
as a bulk mirror.

Four machine-executable stages with one wrapper:

```text
interop_scripts/digital_esd_fulltext_cache.py
  plan      bounded fetch batch from include|probable worklist
            respects max-items, cache-cap, free-space reserve
  register  hashes actual bytes; refuses unplaned artifacts
            refuses cache-cap overrun
  handoff   lowers only registered retained items toward SLR evidence
  gc-plan   writes inspectable safe-eviction list only when SLR receipt
            exists and revision digest is retained
            gc-plan != deletion
```

Default planning envelope is conservative:

```text
max batch       20 items
cache cap       2 GiB
free-space hold 5 GiB
planning size   10 MiB / paper
```

Primary owners:

```text
interop_scripts/digital_esd_fulltext_cache.py
DASHI/Education/DigitalESDSelectiveFullTextMaterialisationExact.agda
DASHI/Education/DigitalESDSelectiveFullTextMaterialisationRegression.agda
DASHI/Education/Everything.agda
DASHI/Everything.agda
```

Selective full-text materialisation does not create source truth or
SourceAuditAdmission. Cached working storage (PDF/HTML/extracted text)
is evitable only through the gc-plan safe-candidate list.


## Consolidated legal-runtime implementation — SOURCE-WRITTEN 2026-09-20

One crate now spans the remaining pre-product min-cut:

- **M2.5** — three-family canonical evidence replay over structured Wikidata,
  legal authority and matter/document evidence; exact manifestation/revision/
  span/observation/review/payment/projection identity is persisted and replayed
  without promotion.
- **M3.A** — reviewed canonical evidence projects to WrongType element
  evaluations using `Satisfied | Unsatisfied | Contested | Unresolved`.
- **M3.B** — source-realised rule evaluation retains premises, exceptions,
  defeaters, burdens, jurisdiction/time, applicability, violation, liability
  and remedy. Live negative structure can reopen conclusions.
- **M3.C** — Mabo/Pabai/Cullen+NSW CLA/GLJ share one campaign ABI with
  residual→Look/Think/Review routing, previous-receipt linkage and restart
  replay.
- **M4.A** — matter/issue workspace is a read-only projection over those
  source-addressable objects and residuals.

The implementation emits a single `LegalRuntimeCapabilityReceipt` only after
the in-process M2.5 replay and all four calibration campaign constructions
succeed. It remains candidate-only/non-promoting.

This tranche is not yet an execution receipt. Exact-head Cargo/Clippy/workspace
execution and the corresponding Agda kernel check are still required before
changing these gates from source-written to runtime-certified.
