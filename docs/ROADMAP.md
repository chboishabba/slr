# SensibLaw / SLR Production Roadmap

## Controlling P0 — graph-first incremental world

[Graph-first P0 phases, deliverables and function-level regression ledger](roadmap/graph_first_incremental_world_p0.md) is the binding cross-sprint contract for recursive source arrival, indexed world extension and auxiliary materialisation. It preserves the original M7 and production authority boundaries, names the exact remaining regressions, and requires original measured gates plus graph-local acceptance. No canonical JSON ledger, per-article whole-world reconstruction or auxiliary store. Runtime closure remains open.

**Active P0 sprint:** [World formalism, native compression and user-story product closure](roadmap/world_formalism_actor_event_maxcut_20261127.md#binding-2026-12-01-product-whole-endpoint-re-audit--c01c08-user-story-acceptance-and-exact-welds), building on [ITIR informational equivalence, wiki repair and automatic proving](roadmap/itir_informational_equivalence_maxcut_20261126.md). This controls the integrated user-story roadmap, donor disposition, phases D01–D08 and consolidated acceptance. Existing GWB and producer-conformance roadmaps remain supporting owner documents.

**Production implementation:** `chboishabba/slr`  
**Golden semantic/reference contracts:** `chboishabba/dashi_agda`

SLR is the production SensibLaw runtime. DASHI/Agda is the golden semantic and
architectural reference. The old Python SensibLaw code remains useful product
and historical evidence, but it is not the production runtime authority.

## 2026-12-03 — PR reconciliation and main convergence (P0)

**One production branch and one indexed world.** The [graph-first P0 ledger](roadmap/graph_first_incremental_world_p0.md) controls implementation. This reconciliation is an administrative/source audit, not a fresh runtime, kernel or PostgreSQL certification. Do not open a parallel replacement PR for a retained owner. Preserve history, original authorship, exact receipts and negative controls; no branch deletion.

### Audit and disposition

52 open draft PRs were inspected. At audit baseline main `bc4aae10cb603d0ed1928d76e435193ce70b50c9`, the following exact PR heads were already main ancestors (zero ahead, zero changed paths). Closed administratively without replay or source deletion: #2, #3, #4, #6, #7, #8, #9, #11, #13, #14, #15, #17, #18, #19, #21–25, #29, #33, #34, #42, #44, #46, #47, #54, #55 (28). GitHub may report closed/unmerged because their original bases were historical stack branches; ancestry, not that badge, is the integration witness.

| Existing owner | Required reconciliation / merge gate |
|---|---|
| #79 → #80 | Primary world/PNF/graph integration. #79 has 80 unique commits / 31 paths vs audit main; #80 has 491 unique commits and comparison was capped at 300 paths. #72 and #76 are exact ancestors of #79 and #80; don't replay them separately. #79 is an ancestor of #80. Reconcile against newest main, especially graph-first planning, use existing source-report and graph/PG owners. Finish R01–R15 and the full controlling ledger, then local exact-head checks before merging the integrated stack in dependency order. |
| #1, #5, #12, #16, #20 | Historical tails, not whole baseline merges: #1 six unique commits (metrics/verification/Cargo); #5 one unique relation-row export commit; #12 six provider/CI commits; #16 one test-only commit; #20 five context-federation commits. Compare individual files/functions against modern equivalents, transplant only missing compatible deltas and original tests. Do not introduce CI or duplicate providers. |
| #10 | 51 unique source-unit/Nat commits: compare with native #79/#80 and current S29 source/payment owners; retain missing source-bundle and original provenance/reopen tests; local PG gate remains open. |
| #36, #59 | #36 has 20 unique commits (legal case battery, adversarial proof search, shared world); #59 116 unique commits (controversy, Woogaroo). Reconcile with current native shared-world, legal runtime and S29/REL, preserving one graph and exact matter/review scope. No separate legal store. |
| #35, #38, #39, #50 | Digital-ESD: #35 reports three divergent commits but zero net comparison paths; verify source/history before closure. #38 live retrieval, #39 document text materialisation, #50 PG corpus world: retain only necessary generic native ingestion/graph seams, Python thin interface/reference only. Preserve actual study screening and full-text authority boundaries. |
| #71, #73 | Archived chat source references and native world compile: compare against existing #46 ancestry and graph-first source intake. No duplicate archive authority or canonical JSON/SQLite world. |
| #75, #82, #83 | Protected fleet draft, native signed-cut kernel, native attempt/CAS/PG journal: combine at existing SLR proof frontier; #82 and #83 both modify scheduler lib; #75 intersects graph/proof boundaries. No new dispatch/store; test candidate-only/no-resend, failure/restart, exact scoped receipts. #82/#83 source-written, not locally accepted. |
| #77 | Read-only Leech grammar export: retain source/run/Unicode/revision identity; audit against Rust-native parser/graph read ABI. Python transport only, no semantic ownership. |
| #81 | Indexed modal candidate consumer: integrate after graph/evidence owner changes; verify missing context residual, source identity, no semantic promotion. Source-written tests unexecuted. |
| #74 | Documentation-only cockpit intent absorbed into this main roadmap below with current owner boundary; no runtime feature promoted. |

### Cockpit / fleet interface (reconciles #74)

SLR owns production source, semantic admission, proof-demand routing, candidate scheduling and native execution lifecycle; ITIR MCP/AO is integration and authorised operator transport, StatiBaker is temporal observer, itir-dioxus owns operator views and wgpu interaction. Trace mission/obligation → competing attempts → source/revision/span → proof-frontier delta → reviewed evidence/payment → exact compiler/kernel receipt → next residual. Keep unsuccessful attempts, explicit abstentions, scope and independent verification, time and cost dimensions. Operator actions go through governed native commands, not direct semantic writes. P0: bounded typed graph-indexed projection, restart/replay and exact deep links on a persisted mission; P1: typed Dioxus VisualisationIr projection and independent status/cost/gap axes; P2: candidate strategy experiments only, held-out tests and explicit budgets/negative results. Preserve original #74 sources/research references in its PR history. No JSON semantic ABI, no second store, no implied certification or external action.

### 2026-12-03 — actual branch reconciliation checkpoint

- #79: [9b9f07f](https://github.com/chboishabba/slr/commit/9b9f07f80108ae46e88ce0373b01b22739f17428) incorporates main a79e6c252, preserving the runtime tree (five documentation paths changed relative to prior #79 head). Main subsequently advanced its canonical G0/G1 ledger.
- #80: [c7c434e](https://github.com/chboishabba/slr/commit/c7c434e08c2ddbc152dd6af597a65406a0a86feb) incorporates reconciled #79 and main 120b97d4; the ledger blob was byte-identical on both sides. Only docs/ROADMAP.md changed relative to first parent 8254b911. Concurrent event-anchor index and finite reference evidence preserved. Zero commits behind both pinned main and #79. GitHub mergeability metadata still reports false; no release acceptance inferred.
- #35 closed as net-empty: full non-truncated tree of c58d006b equals its merge base b0608008 (375 path/mode/blob entries). No branch deletion or loss of historical receipt. #38/#39/#50 remain open.
- No runtime merge to main, no CI, native Rust/PG/kernel acceptance not executed here. Continue G0–G5 and exact donor reconciliation; avoid concurrent uncoordinated ref writers.

### 2026-12-03 — historical donor-tail reconciliation

- #16 closed as superseded by main's `crates/sl-evidence-payment/tests/mabo_proposition_payment.rs` (both original positive/negative tests) and stronger actual PG-to-reader opt-in `crates/sl-pg-source-store/tests/mabo_proposition_weld.rs`; no restoration of obsolete API.
- #5: [b74d136f](https://github.com/chboishabba/slr/commit/b74d136fc9ea819a9a5bb2117844a09812c1155e) in #80, exact historical exporter and roadmap blobs plus CLI regression. Existing expanded-cert only; opt-in historical parity referee, not ordinary source arrival.
- #1: [93a4acc9](https://github.com/chboishabba/slr/commit/93a4acc9f675bade4162d7df0a017e8923a96de5) in #80, exact timing module blob and original three tests in existing sl-core; no duplicate workspace crate or stale lockfile. Historical source-script marker checks not copied; native tests retain typed projection conditions. Historical tiers never replace original G5 tail/economy gates.
- #12: [926bb9b4](https://github.com/chboishabba/slr/commit/926bb9b41786cc7e8c0d911eabd0fd53fed15e93) in #80, restore resolution-operation projection over nine current stages. Preserve current local/OALC/official-first policy, no legacy live defaults/CI/Python verifier. Historical example/source-specific fixtures remain reference; audit exact lineage coverage before release.
- #20: [fb19616a](https://github.com/chboishabba/slr/commit/fb19616a0164427e4538d590006cfb269c01743d) in #80, source-context candidate review using existing INGEST-1 exact canonical source readback and existing context-edge constructor. Match source/revision/digest/acquisition/provider/family/role and explicit review, no duplicate content column or writes. Provider strings oalc/wikipedia are strict source-written fixture values, actual host producer binding and historical materialisation/live tests remain open. R08/R14–R16 transaction/graph owner still governs final persistence. Concurrent G1 commits preserved, not overwritten.
- #1/#5/#12 exact donor heads now ancestors of #80, but source integration is not runtime acceptance or main integration. Keep open until verified main merge; #20 remains partially reconciled. Rust/Cargo and live PG unavailable in this author environment; tests are source-written, no CI. No new PRs, no force pushes.

### 2026-12-03 — Nat / shared-world / Matter donor reconciliation

- #10: [1af994a9](https://github.com/chboishabba/slr/commit/1af994a927efbf6ea8783014e08ed30e3a1ce85f) recovered all six native source-handoff modules and historical bounded bundle-search reference inside existing sl-proof-search-loop. 36 original source-written tests (24 handoff + 12 bundle search); no new workspace crates, lockfile or Python PostgreSQL bridge. Actual canonical source, native GUID/raw revision/statement/P854 evidence authentication, graph-indexed dependency dispatch, S29 reviewed admission and fresh PG readback remain open under R14–R18. Original historical runbooks and prototype tables are reference only: [pinned #10](https://github.com/chboishabba/slr/tree/4b53676dbfde7341987693e74852a079074d533a). Do not replay their parallel schema.
- #36: [f81b8838](https://github.com/chboishabba/slr/commit/f81b88381f66b94cd5a03b74e8e45050b31b2fa9) records exact donor ancestry on #80. Five implementation paths already byte-identical; successor case battery includes additional tests, missing golden-owner comments and documentation crosswalk restored. Keep current native shared-world/LegalFollow/adversarial search owners, no old CI/policy rollback. Close only following verified integration to main; native acceptance still pending.
- #59: [0a630d06](https://github.com/chboishabba/slr/commit/0a630d064205886467acb234b27c659eda498a0f) recovered unpaid Woogaroo seven-ground/80-target/12-packet reference, signed/trialectic geometry and 29 original candidate tests. Existing investigation cone and core ProceduralGoal reused; restored missing public legal_controversy core module export. **Do not reinstate historical semantic.matter_controversy packet_json table.** Existing real_matter_controversy/strict, legal_controversy_store, typed residual history and investigation projections exist as source, but visibility audit exposed that they are not all wired into the current PG library; audit and recover exact existing module exports and typed persisted same-Matter, reviewed-evidence/REL, immutable stage, reverse-root and workbench joins before release. Three old-draft-dependent Woogaroo tests and old JSON-specific tests remain donor references until ported to the current typed owner. Case locators are not acquired/reviewed source or legal findings. No live litigation or promotion. [Pinned #59 source](https://github.com/chboishabba/slr/tree/53a59041ebc3b6cdbe7a0d5e69e3941537da4d96).
- Concurrent G1/G2 source publication, bounded neighbourhood and replay/rollback changes preserved with checked refs. No Rust compiler/Cargo or live PG run here; no CI, no unfinished runtime merged to main, no new PR. Next: complete typed Matter exports/persistence and native source/S29 wiring, then ESD/chat/fleet donor groups under G0–G5. All tests remain source-written until exact-head execution.

### Merge acceptance sequence

1. Preserve main as authority, compare current pinned heads and per-file deltas; no stale-base wholesale merge, no speculative replacement.
2. First reconcile #79/#80 against current main and graph-first ledger; resolve unique historical donor tails and mark absorbed PRs only after their exact content is retained or explicitly superseded by a tested equivalent. Keep #72/#76 open until integration into main is confirmed.
3. Reconcile legal, ESD, chat, fleet, modal and Leech tails by canonical owner, not branch chronology. Reuse actual interfaces; avoid auxiliary canonical stores.
4. Before any runtime merge: local Rust workspace/focused tests, original graph-first cold/exact replay/small edit/same-domain document and warm campaign performance gates, live disposable PostgreSQL transaction/reconnect and exact-head golden kernel checks where required. Preserve source-written vs executed status. No GitHub CI dispatch.
5. Recheck ancestry and regression receipts after every merge. Close only absorbed/zero-delta PRs; preserve unique unmerged work and branches. Freeze unnecessary new PR creation until this cut converges.

## Program invariant

```text
source/evidence
  -> revision-pinned acquisition receipt
  -> canonical source/span/observation state
  -> active consumer residual
  -> residual-driven producer plan
  -> bounded acquisition/execution
  -> candidate evidence
  -> explicit review/payment
  -> updated world state
  -> typed legal/normative projection
  -> source-backed reasoning/explanation
```

Transport, parsers, ontology providers, caches, graph adjacency, classifiers and
acquisition receipts never silently create claim truth, legal applicability or
publication authority.

## Roadmap hierarchy

```text
PROGRAM
  └─ Sprint
       └─ Milestone
            └─ implementation tranches / PRs / commits
```

Milestones are capability gates. A provider, enum, migration, fixture, telemetry
counter or one-file bridge is not a milestone by itself.

# Sprint 1 — Complete the recurrent acquisition machine

**Goal:** SensibLaw autonomously and safely executes bounded evidence-gathering
cycles and can stop/restart without changing production-relevant state.

```text
Residual
  -> ProducerPlan
  -> bounded physical acquisition
  -> candidate evidence
  -> explicit review/payment
  -> W(n+1)
  -> fresh diagnosis
  -> repeat
```

Milestones:

- **M1.1 Canonical physical acquisition plan**
  - P31/P279 specialised slice first;
  - route-aware Zelph/HF general snapshot second;
  - governed live fallback third;
  - semantic requests resolve to physical objects before scheduling;
  - no ordinary path means "load all adjacency".
- **M1.2 Bounded transport**
  - physical-object dedupe/coalescing before concurrency;
  - cache hit = zero network;
  - at most five distinct cold objects per batch;
  - six cold objects => 5 + 1;
  - truncation => abstain;
  - transport receipts expose logical requests, nodes, object refs, cache,
    coalescing, remote gets, bytes, live fallback and peak cold width.
- **M1.3 Generic producer execution**
  - one controller ABI executes at least classification, identity/source and
    authority/legal-source producer families;
  - route selection owns producer choice;
  - acquisition remains candidate-only; review owns semantic payment.
- **M1.4 Reviewed recurrent world expansion**
  - reviewed hop -> persist -> fresh re-diagnosis;
  - producer family may change;
  - new residuals may emerge;
  - rejected/blocked evidence remains recorded;
  - no fixed queue masquerades as adaptivity.
- **M1.5 Restart/replay equivalence**
  - durable hop indexes are consecutive;
  - each nonzero hop names the prior receipt;
  - `world_before(n+1) == world_after(n)`;
  - replay reconstructs the exact latest production head before continuation.

**Current state:** **certified closed** at `4bc8ce04eee4d79ccf15ef9131d80c8e19647bfb` with a green workspace test receipt, live PostgreSQL replay receipt, and matching Agda kernel receipt on the golden Sprint-1 head.

After Sprint 1, transport is infrastructure unless telemetry supplies a concrete
counterexample.

# Sprint 2 — Canonical evidence convergence — ACTIVE

**Goal:** anything SensibLaw learns enters one evidence/provenance substrate.

Milestones:

- **M2.1 One manifestation envelope** for HF/Wikidata/Wikipedia/OALC/legal
  sources/PDFs/transcripts/user evidence.
- **M2.2 One source/span substrate**
  `EvidenceManifestation -> SourceRevision -> TextSpan -> Observation`.
- **M2.3 Shared reducer production ABI** feeding world, matter and law
  projections without internal shortcuts.
- **M2.4 Legal source providers become ordinary producers**
  (PG hit/no-network; miss/acquire/persist; second request reuses exact
  revision).
- **M2.5 Cross-family replay capstone** over classification evidence, an
  Australian authority revision and matter/narrative evidence through the same
  source/revision/span/observation/review/projection spine.

Sprint 2 yields the **evidence machine**.

# Sprint 3 — Full legal issue reasoning

**Goal:** given reviewed matter evidence and law valid at the relevant time,
produce a reviewable legal issue graph.

Milestones:

- **M3.1 Reviewed factual state** preserving asserted/supported/contradicted/
  unknown and contestation.
- **M3.2 Authoritative rule state** from pinned source -> provision -> duty/rule
  -> WrongElementRequirement with jurisdiction and temporal validity.
- **M3.3 Fact -> element candidate projection**, never fact -> conclusion.
- **M3.4 Ternary issue state**:
  `supported | contradicted | unknown`, with provenance.
- **M3.5 Conditions, exceptions and defences** as typed structural roles.
- **M3.6 Temporal + jurisdictional applicability** using as-at source state.
- **M3.7 Authority topology** (cites/applies/distinguishes/overrules/amends)
  without citation-graph rank becoming legal priority.
- **M3.8 Full Australian issue capstone**:
  matter evidence + as-at law -> issue/elements -> support/contradiction/unknown
  -> conditions/defences -> provisional analysis -> remaining acquisition
  residuals.

Permanent firewalls:

```text
event existence       != wrong
harm                  != wrong
Wikidata class         != legal category
source presence        != applicability
candidate element match != satisfied element
unknown                != false
```

Sprint 3 yields the **legal reasoning machine**.

# Sprint 4 — Product

**Goal:** expose the reasoning machine without introducing a second UI ontology.

Milestones:

- **M4.1 Matter workspace** — people/events/documents/claims/timeline.
- **M4.2 Issue workspace** — claim -> issues -> elements/status.
- **M4.3 Evidence drill-down** — conclusion -> reasoning edge -> observation ->
  span -> exact source revision.
- **M4.4 As-at/change view** — legal position at date X and amendment deltas.
- **M4.5 Residual-driven research UX** — what is missing, possible acquisition,
  expected residual reduction, without promising proof.
- **M4.6 Receipt/export surface** — sources, exact revisions, spans, reasoning
  edges, review state and hashes.
- **M4.7 Cross-jurisdiction projection** over one factual/world state and
  multiple normative systems.

Sprint 4 yields a usable SensibLaw product.

## Sprint discipline

1. Work by min-cut, not file count.
2. Parallelise independent owners once their ABI is fixed.
3. Do not reopen paid architecture without an executable counterexample.
4. Add providers only for live residual demand.
5. Stop transport optimisation once boundedness/replay/cost gates pass.
6. Every sprint ends in a persisted/replayable end-to-end campaign receipt.
7. Golden parity is continuous.
8. Compile-only or unit-only work is progress inside a milestone, never sprint
   completion.

## Current critical path

```text
unify evidence machine
  -> build legal reasoning machine
  -> ship product
```


## Sprint 2 current cut

M2.1 and M2.2 are paid on the stacked Sprint-2 branch:

- `sensiblaw-core::canonical_evidence::EvidenceManifestation` owns one revision/digest/receipt-pinned manifestation envelope;
- the existing Wikidata, Wikipedia and OALC observation adapters lower into that same envelope;
- the envelope is candidate-only and cannot carry semantic authority, applicability promotion or claim-truth promotion;
- M2.2 source/revision/anchor/observation convergence is now source-written: text uses exact character ranges, structured graph evidence uses exact structured coordinates, compiler tokens require a preceding exact revision, and persisted PG legal slices project into the same carrier.
- M2.3 shared reducer ABI is now source-written: one reviewed canonical evidence object fans out to optional world/matter/legal projection slots, with exact observation/revision/span/review/payment identity repeated in each projection receipt; abstention is explicit and no projection or reducer creates semantic authority, applicability, or claim truth.

M2.1 and M2.2 have exact Rust and Agda receipts. M2.3 is source-written only on the new head and remains `implementedAwaitingRuntime` until fresh Rust/Agda execution receipts are observed. Sprint 2 remains open pending M2.4, M2.5 and the persisted cross-family replay capstone.


## Digital-ESD application workload

Digital-ESD is an application consumer of the canonical evidence machine, not a
new core substrate.

Its current production frontier is the real ERIC review loop:

```text
retained Q1-Q7 ERIC API exports
-> 46,597 query occurrences
-> 43,996 accession-deduplicated metadata studies
-> 43,996-row authoritative screening denominator
-> candidate-only title/abstract assessments
-> candidate duplicate/report-family fibres
-> reviewed calibration tranche
-> non-scalar Pareto reviewer queue
-> explicit include/probable/exclude/unresolved decisions
-> real full-text retrieval for include/probable
-> SHA-verified P0-G gate
-> canonical SLR evidence / source audit
```

The 43,996 metadata studies do **not** count as 43,996 verified full texts.
P0-G is paid only by real retrieved artifacts whose digests match their
retrieval receipts.

Operational details: `docs/digital-esd-real-eric-screening.md`.

# Shared User/World convergence (2026-09-22)

Canonical production addendum: `docs/shared_user_world_runtime_20260922.md`.

The next critical path is no longer revision-driven Mabo reopening.  Revision
and replay remain supporting infrastructure.  The production recurrence is:

```text
consumer/question
  -> exact dependency/residual
  -> shared-world lookup
  -> quotient reviewed in-scope coordinates
  -> residual-sensitive producer for missing coordinates
  -> explicit review/payment
  -> reviewed world delta
  -> affected-consumer recomputation
```

Current capability priority:

1. shared user/world lookup + affected-consumer propagation;
2. adversarial legal proof-runner weld over the existing dialectical,
   WrongType, minimal-cut and LegalFollow machinery;
3. heterogeneous empirical battery (Pabai; Yindjibarndi/Yunupingu/Mabo;
   Munkara/Tipakalippa; Murujuga; colonisation; personal handoff; mission);
4. unified workbench projections;
5. revision/replay maintenance as a cross-cutting invariant.

Permanent distinction:

```text
world availability != consumer dependency
consumer dependency != scope permission
scope permission != review/payment
review/payment != legal applicability
reachable legal route != predicted judicial outcome
```

## PRODUCER-CONFORMANCE-1 — ubiquitous external-producer acceptance (2026-11-21)

**Status:** proposed targets / OPEN; no live CourtListener ingestion, differential
benchmark, or full-stack acceptance is claimed by this roadmap update.

**Goal:** make every external or internal competing system a possible upstream
producer and independent comparator for the existing SLR/SensibLaw/ITIR world
fabric. Integration must not create another canonical parser, PNF engine,
semantic store, legal truth authority, reviewer, or fleet controller. SLR remains
the production legal evidence/admission consumer; PostgreSQL is the canonical
semantic persistence authority; DASHI/Agda is the golden reference; ITIR/MCP
owns governed operation receipts and `itir-dioxus` M10/M11 owns new production
user-facing projections. Producer agreement corroborates but does not prove;
disagreement is preserved as a reviewable obligation.

**Existing implementation donors (reuse before writing adapters):**

- SLR [#57](https://github.com/chboishabba/slr/pull/57) provider-pinned
  source materialisation; [#56](https://github.com/chboishabba/slr/pull/56)
  reviewed-evidence durability; [#55](https://github.com/chboishabba/slr/pull/55)
  heterogeneous REL/interlingua;
  [#61](https://github.com/chboishabba/slr/pull/61) provider-authoritative
  external bindings;
  [#62](https://github.com/chboishabba/slr/pull/62) consumer-relative parity;
  [#65](https://github.com/chboishabba/slr/pull/65) formal proof routing;
  [#67](https://github.com/chboishabba/slr/pull/67) sibling-manifestation
  equivalence; [#78](https://github.com/chboishabba/slr/pull/78)
  source-bound parser evidence reopening.
- SensibLaw
  [#494](https://github.com/chboishabba/SensibLaw/pull/494) atomic legal parity,
  [#514](https://github.com/chboishabba/SensibLaw/pull/514) cross-repo
  source-preserving user-story handoff, and
  [#515](https://github.com/chboishabba/SensibLaw/pull/515) raw UTF-8 source digest
  alignment.
- ITIR-suite [#17](https://github.com/chboishabba/ITIR-suite/pull/17)
  federated typed world,
  [#18](https://github.com/chboishabba/ITIR-suite/pull/18)
  proof-directed acquisition, and
  [#57](https://github.com/chboishabba/ITIR-suite/pull/57)/
  [#58](https://github.com/chboishabba/ITIR-suite/pull/58) canonical PostgreSQL
  and formal referee boundaries.
- User-story coverage: ITIR-US-01–03/17, SL-US-09–14/18–24/31,
  WIKI-US-01–04, SLR-US-01–08 in
  [ITIR suite stories](https://github.com/chboishabba/ITIR-suite/blob/main/docs/user_stories.md);
  platform integrator, institutional buyer, auditor, annotation and
  cross-institutional handoff personas in
  [SensibLaw stories](https://github.com/chboishabba/SensibLaw/blob/main/docs/user_stories.md).

### PC1 acceptance targets (all OPEN until independently executed)

- **PC1.01 — Producer inventory and contract:** enumerate source families,
  record API/schema/library versions, permissions, terms/licences, access
  limits, export availability, and trusted identifier scope; distinguish a
  source producer, derived extractor, retrieval index, and formal referee.
- **PC1.02 — Lossless, revision-pinned intake:** a live externally fetched
  object enters existing manifestation/source-revision/observation paths with
  producer-native IDs, original bytes or immutable provider reference,
  digest, precise source coordinates, acquisition timestamps, access scope,
  provider revision and transformation ancestry. A cache hit performs no
  network work. No inference or ingestion receipt promotes semantic truth.
- **PC1.03 — Native-output preservation:** retain provider assertions,
  metadata, document/entry relationships and extractor output separately from
  canonical reviewed evidence; refuse guessed identity equivalence and
  distinguish multiple manifestations of one authority from independent
  authorities. Missing/partial/restricted input must remain explicit.
- **PC1.04 — Differential reference corpus:** for the *same* source bytes and
  pinned producer versions, compare native SLR output against independent
  producer outputs on text/OCR, structural segmentation, citation boundaries
  and targets, case/actor identity, docket chronology, assertion status and
  citation-graph edges. Record exact mismatches, false joins, omissions,
  abstentions and reference-provider errors; manually adjudicate selected
  disputed cases. Third-party agreement is not ground truth.
- **PC1.05 — Correction, replay and nonpromotion:** restart, cursor pagination,
  retries, deduplication, provider amendments, retractions, access revocation
  and deletion signals reproduce durable lineage; previous receipts remain
  auditable under access policy. Updated evidence reopens only dependent
  consumer fibres; no producer or UI silently overwrites reviewed history.
- **PC1.06 — Cross-provider contradiction:** inject contradictory and
  partially overlapping source assertions; persist independent competing
  claims and residuals with provenance. Convergence must not manufacture
  consensus, case identity, legal holding, or authority from common phrasing.
- **PC1.07 — Reviewed semantic and formal handoff:** reuse existing SLR
  candidate PNF/REL, review/payment, normative order, proof-gap and DA51
  referee boundaries. Independently certified proof artifacts are distinct
  from parser evidence, source retrieval, and proposed legal conclusions.
- **PC1.08 — Consumer and UX acceptance:** project the *same* persisted Matter
  into client/community, solicitor/counsel, and court/associate read-only
  views in production `itir-dioxus`; exact source and discrepancy receipts
  reopen. Unknown, absent, blocked and restricted are distinct. Display,
  sorting or graph depth cannot create authority.
- **PC1.09 — Repeatable campaign receipt:** deliver an exact-head, pinned
  corpus, source hashes, upstream versions, deterministic test outputs,
  latency/request/byte cost, failure cases and independently reviewable
  acceptance report. Unit tests, mock API payloads or documentation alone
  do not close a live empirical gate.

### First candidate campaign — US federal judicial producers

- **CourtListener/RECAP:** a governed, bounded read-only ingestion specimen
  using available documented API/bulk interfaces for court, docket, docket
  entry, RECAP document, opinion and citation relationships. Preserve native
  IDs and docket/document revision ancestry. Authenticate and respect provider
  limits; do not assume every PACER document is publicly available.
- **Eyecite:** independent citation extraction/annotation comparator.
- **Centralia:** independent opinion segmentation/structure comparator.
- **Doctor:** document conversion/OCR/text-extraction comparator.
- Keep the original source PDF or authoritative docket record, upstream
  derived output, and SLR derived output as three separately identifiable
  comparison layers. Sample before considering bulk embeddings or full
  archive replication. Check licence compatibility before incorporating
  upstream source code.
- Compare on the same judicial records; keep US federal jurisdiction separate
  from existing Australian OALC/HCA/legislation authority and applicability
  targets. Include a second provider family after the first campaign passes,
  without adding a provider-specific semantic engine.

**Delivery boundaries:** PC1 is a cross-cutting acceptance campaign for
Sprint-2 acquisition, Sprint-3 legal semantics, and Sprint-4 product
projections, not a new sprint or a reason to reopen paid canonical
architecture. Prefer a bounded test against an actual consumer residual over
indiscriminate corpus crawling. All targets remain OPEN until exact producer
receipts and locally repeatable empirical results are recorded.

