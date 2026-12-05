# SLR architecture overview — source, geometry, discovery and proof

Status: P0 architecture decision and migration contract, not a performance acceptance receipt.
**Controlling architecture: §8 graph-first reconciliation.** Earlier lane-first implementation notes are historical, not authorization for independent runtime stores.
Audited branch: PR #80, `8af05d1b0ccfed68b863acb4d8a912bf854b6634`.
Parent: [README](../../README.md); active [world-model roadmap](../roadmap/world_formalism_actor_event_maxcut_20261127.md).
Historical prototype standards: [hot-path constitution](https://github.com/chboishabba/SensibLaw/blob/main/docs/architecture/SEMANTIC_HOT_PATH_OPTIMISATION_STYLE_GUIDE.md), [numeric optimisation status](https://github.com/chboishabba/SensibLaw/blob/main/docs/architecture/NUMERIC_PNF_OPTIMISATION_STATUS.md), [incremental economy](https://github.com/chboishabba/SensibLaw/blob/main/docs/numeric_incremental_runtime_economy.md).
SLR is the production Rust owner; SensibLaw is a historical donor; ITIR is glue; independently checked Agda/Lean evidence owns formal payment.

## 1. System context

The objective is to ingest an original source once, preserve an exact reversible observation carrier, and use that carrier to drive a world model with unresolved alternatives and targeted acquisition. A source claim is not world truth. Discovery is not proof payment. A historical numeric packet is not a current semantic licence.

| Actor/system | Responsibility |
|---|---|
| Operator / ITIR | Explicitly authorize acquisition and supply scope, consumer and budget; thin interfaces |
| SLR | Source archive binding, parser observation intake, candidate PNF, indexed incidence, world expansion, durable work and consumer routing |
| PostgreSQL | Native relational storage, unique product identities, transactions, indices and durable queues |
| Parser backend | Exact original observations only; Rust owns scheduling, validation and semantics. Existing spaCy process may be a thin model adapter, not an additional semantic compiler |
| Wikimedia | Original revision, links, search alternatives, RDF sitelinks; candidate evidence only |
| Agda/Lean and independent referee | Checked theorem/receipt, source/consumer/residual binding, payment/withdrawal conditions |

See [container/dataflow diagram](slr_source_world_architecture.puml).

## 2. Interface and authority audit

All paths below are within SLR. "Authoritative" means authoritative for the stated recorded coordinate, not for external factual truth.

| Interface | Owner / persisted carrier | Authority and consumers | Disposition |
|---|---|---|---|
| Provider acquisition -> immutable canonical source | [generic_source_content_store.rs](../../crates/sl-pg-source-store/src/generic_source_content_store.rs), original source/revision, corpus canonical content/document | Exact canonical bytes and manifestation provenance, not history or identity | Retain; share bytes by digest, never collapse independent manifestations |
| Source -> structural/parser jobs | [db_native_parser.rs](../../crates/sl-pg-source-store/src/db_native_parser.rs), ingest.parser_run/job, parser_token_effective/entity_effective | Original model/config, region and exact payload; alias to original root | Retain; one job per required original region, reuse exact products |
| Parser -> candidate factors | [db_native_long_document.rs](../../crates/sl-pg-source-store/src/db_native_long_document.rs), [candidate_pnf_store.rs](../../crates/sl-pg-source-store/src/candidate_pnf_store.rs) | Original statement spans and reversible candidate batches/shared semantic products; exact stage receipts | Retain; no regenerated M12 or writes on unchanged replay |
| Candidate factors -> L2/review/auto event | [corpus_reconciliation_store.rs](../../crates/sl-pg-source-store/src/corpus_reconciliation_store.rs), [scale1_auto_event_store.rs](../../crates/sl-pg-source-store/src/scale1_auto_event_store.rs) | Derived fingerprints, original review identities and pair work; independent status retained | Retain original live obligations; batch and checkpoint; do not conflate event candidate with admitted event |
| Parser/factors -> original report | [numeric_pnf_identity_audit.rs](../../crates/sl-pg-source-store/src/numeric_pnf_identity_audit.rs): inspect_native_source_report_inputs, project_recorded_source_predicates_indexed_on_tx, native_source_report_window_on_tx; [numeric_pnf_source_bridge.rs](../../crates/sl-pg-source-store/src/numeric_pnf_source_bridge.rs): PreparedOriginalParserSnapshot | Exact original source SHA, ordered factor/role inverse, recorded relation IDs and name coordinates; read-only candidate observation | Canonical discovery/report projection. No numeric packet/QID required by the producer |
| Parser -> numeric registered tokens/objects/factors | [numeric_pnf_pipeline.rs](../../crates/sl-pg-source-store/src/numeric_pnf_pipeline.rs), [numeric_pnf_sql.rs](../../crates/sl-pg-source-store/src/numeric_pnf_sql.rs) | Original numeric ABI, demand work, frontier reduction, typed constraints; required by numeric consumers | Live separate demand-driven lane; not universally obsolete; don't eagerly compile all source sentences merely to discover candidates |
| Numeric relation packet -> historical reopen | publish_native_source_relation_prefix / reopen_native_original_relation_packet / query_complete_persisted_pnf_relations_on_tx in numeric_pnf_identity_audit.rs | Independent historical packet anchor and numeric atom inverse; full report already independently reopens original parser/PNF | Retain explicit anchored path and its exact historical IDs. No invented anchor for unanchored report |
| Report -> recursive mention/event routes | [recursive_mention_bridge.rs](../../crates/sl-world-expansion-runtime/src/recursive_mention_bridge.rs), [gap_world_routes.rs](../../crates/sl-proof-search-loop/src/gap_world_routes.rs) | Candidate original span/role incidence, route nomination and provider alternatives | Consume original report directly. Gap paths refer to exact event coordinate (source revision, relation ref) |
| Report -> persistent MP | [native_batch_moments.rs](../../crates/sl-pg-source-store/src/native_batch_moments.rs), [shared_incidence.rs](../../crates/sl-core/src/shared_incidence.rs) | Derived signed integer moments, feature rows and diagnostic; not proof or pruning | Use same checked batches and source scope; present implementation still reads prior world rows and writes changes individually; locality not accepted |
| Frontier -> proof / query licence | [source_report_routing_store.rs](../../crates/sl-pg-source-store/src/source_report_routing_store.rs), numeric_pnf_identity_audit.rs, [formal proof bridge](formal_proof_bridge.md) | Independent authenticated original demands, source factorisation, current evidence, original stop/withdrawal guards | Keep original numeric publication and payment requirements wherever actually demanded; no candidate-only shortcut |
| Operators / CLI / scripts | [recursive driver](../../crates/sl-world-expansion-runtime/examples/recursive_world_campaign.rs), [article runner](../../scripts/run_recursive_article_native.sh) | Scheduling, bounds and receipt orchestration only | No duplicate semantics, no mandatory full numeric publication before discovery, no automatic proof claim |

## 3. Reconciliation decision

The observed runner first finalizes original candidate PNF, then runs last-source-token, repeatedly invokes compile-prefix, publishes a historical relation packet and reopens it, only then obtains the original checked PNF predicate inventory again. At 16 sentences per invocation, 3,741 sentences require at least 234 invocations. Each prefix slice has whole-prefix planning/checking exposure and individual DB leasing/token/publication work. This is an architectural dependency error, not a justification for widening timeouts.

Target: direct discovery consumes one checked original source-report projection, with names and relations sharing the same prepared source snapshot. Keep existing numeric packet path available explicitly for proof consumers and historical callers. No automatic conversion of a report into numeric authority. The historical packet fields remain null on the direct candidate report, not fake references. Existing historical rows, checkpoints and routes remain reopenable; no deletion or migration of authority. New source discovery must not depend on a complete numeric prefix.

### Exact weld / parity boundary

For fixed source bytes, revision, parser run, consumer and checked PNF inventory, the common producer must produce equal ordered batches, answer rows (including relation IDs, spans, atom/role inverse), coverage and residuals. Historical packet fields are transport metadata, not candidate relation evidence. Participant demand IDs currently include those metadata fields; do not assert byte-identical historical vs direct IDs. Compare candidate incidence by source-local relation, mention and role/span inverse after separating transport metadata. Preserve old route witnesses; no rewriting past selections. Original formal frontier binds exact source/event coordinates, not an unverified new name demand.

Before retiring any numeric producer obligation, enumerate all its actual SQL consumers (typed identity, anaphora demand, H3/H6/H9 work, original packet inverse, independent payment, licence and withdrawal). This cut removes only the *discovery prerequisite*, not those producers or their obligations. Unavailable numeric proof fibres stay pending; they are not empty/refuted or paid. Full live parity remains an explicit host gate. Existing parser residuals and missing batches block complete discovery, not evidence of absence.

## 4. Performance constitution and acceptance

Active work target: W_next = O(|F| + |E_touched|). Preserve exact residual/provenance and consumer observations. Reuse producer-native coordinates; narrow first, join second; set-wise transactions; numeric after parser boundary except deliberate provider/audit edges. Parallel independent fibres only after eliminating repeated work. 90 s is an interruption bound, not an acceptable latency per small slice. Record source tokens, measured parser and post-parser kernels, semantic work/token, generated/retained rows, DB roundtrips, unique/reopened products, physical bytes incl indexes/TOAST, peak memory, rate and ETA; external network time and optional reference/diagnostic time separately. No guessed metrics.

Use existing local tests, not a replacement acceptance definition:

| Experiment | Existing owner | Gate |
|---|---|---|
| Cold source | [check_scale1_cold_source_baseline.sh](../../scripts/check_scale1_cold_source_baseline.sh), [check_scale1_same_run_parser_relative.sh](../../scripts/check_scale1_same_run_parser_relative.sh) | Independently measured full post-parser / parser <= 0.10; genuinely cold; exact coverage; original candidate boundary |
| Exact replay | [check_scale1_source_exact_replay_economy.sh](../../scripts/check_scale1_source_exact_replay_economy.sh), [book replay](../../scripts/check_scale1_exact_replay_economy.sh) | Zero new parser jobs and candidate commits/reopen queries; reused L2/review/auto stages; zero review scans |
| Small edit | [check_scale1_small_edit_locality.sh](../../scripts/check_scale1_small_edit_locality.sh) | Exact changed-region/product locality, downstream review delta; full reference equality |
| Same-domain fresh source | [check_scale1_same_domain_new_source.sh](../../scripts/check_scale1_same_domain_new_source.sh) | Genuinely new source, reusable products, L2 scans bounded by newly created factor rows |
| Combined | [check_scale1_economy_closure.sh](../../scripts/check_scale1_economy_closure.sh) | Same runtime head for cold/edit/domain receipts, original closure; exact replay separate |
| Recursive | [run_recursive_p0_acceptance.sh](../../scripts/run_recursive_p0_acceptance.sh) | Same source/consumer, represented route coverage, independent original gap paths, checked moments; proof/workload acceptance separately |
| Scale | [check_scale1_production_scale_closure.sh](../../scripts/check_scale1_production_scale_closure.sh) | Retain existing scale/worker regressions; no claims from one article |

Python in existing receipt-check scripts is test/glue, not production semantics. Run locally, not CI. Do not substitute a faster synthetic fixture for these actual acceptance workloads. The reported GWB warm finalizer pass at 9d33ae75 (3741 regions, 50200 factors, zero M12 and writes) is a different workload from cold, edit, domain or discovery acceptance. Preserve Cargo.lock and original receipts.

## 5. Implementation order / release gates

1. Architecture and authority map (this document); link from README and roadmap.
2. Use existing source-report projection for recursive candidate discovery. No new parser, schema or third factor store; retain original anchored interface. Prove source/consumer/obligation parity at the relevant boundary, not universal semantic equivalence.
3. Remove eager numeric prerequisite from candidate-only runner; preserve existing numeric partial jobs and historical packet artifacts. Proof consumers still require exact numeric fibre and independent payment. Exercise positive and negative source/coverage/anchor controls.
4. Re-run original four economy experiments against the exact integrated head; report timings and structural work, compare direct and historical observation inverse on retained actual fixture. Do not call the campaign accepted until these gates and actual source/geometry/proof requirements pass.
5. Remaining scope: fully selective persistent MP and graph deltas, no source-wide inventory rebuild on each provider step, actual proof-demand dispatch and six workload bindings. Only then evaluate further parallelism. No new optimisations that bypass the original performance constitution.

This audit covers the named production interfaces and their immediate consumers at the pinned branch, not every SQL trigger or unrelated legal-runtime consumer. No host/DB acceptance or kernel verification follows from the document.


## 6. Implemented cut and operator release procedure

The ordinary article runner now calls `reenter --commit` directly after its original candidate finalization and provider work, rather than last-source-token / compile-prefix / publish-relation-prefix / relation-reopen. It only requires the existing model adapter when there are missing parser jobs. The explicit historical `reenter PUBLICATION_JSON --commit` entry remains. Historical completed discovery upgrade no longer requires a numeric publication file. Original candidate finalization receipt and exact source/revision/acquisition/parser checks are mandatory. Direct report names and predicates share one serializable snapshot with the existing candidate MP update. Full recorded parser/batch coverage is required; an incomplete source is held. Existing numeric packet APIs and independent proof admission remain unchanged.

The historical comparison is an explicit read-only CLI command:

```sh
sensiblaw numeric-pnf-native source-report-discovery-parity \
  SOURCE_REV PARSER_RUN CONSUMER NUMERIC_RUN DOCUMENT SNAPSHOT PACKET_SHA256 SOURCE_SHA256
```

Use a retained actual historical publication fixture with nonzero name/event incidence. It checks the original historical anchor, all ordered report contents except five explicitly named transport metadata fields, and exact source-local name/event/role incidence after separating transport-derived participant IDs. The direct and anchored report share the original projector. This is a candidate observation comparison, not independent proof admission or proof of all SQL obligations. Do not create a whole new numeric prefix merely to exercise this comparator.

The original cold, parser-relative, source exact replay and same-domain scripts also accept `--verify-receipt FILE`; the original jq predicates are unchanged. The existing combined economy check validates small-edit and same-domain/cold receipts at one runtime head. The P0 release runner requires:

- `SAME_RUN_RECEIPT` (genuinely cold, original cold and same-run relative gates, 0.10 target), `SMALL_EDIT_RECEIPT`, `SAME_DOMAIN_RECEIPT` (actual same-domain new source) and `SLR_P0_EXACT_REPLAY_RECEIPT` (original source exact replay).
- All four at the integrated SLR runtime head. Use the original local scripts to produce them; do not relabel historical receipts. The isolated cold database is operator-owned.
- `SLR_P0_PARITY_PUBLICATION`: existing publication JSON, `SLR_P0_PARITY_CONSUMER`: actual consumer for that fixture. The release runner performs the explicit comparison and requires nonzero incidence before entering the large acquisition loop. An unavailable fixture or failed comparison holds the release rather than fabricating parity.

An individual bounded invocation of `scripts/run_recursive_article_native.sh --commit` is a production-path pilot, not full acceptance. The separate release runner `scripts/run_recursive_p0_acceptance.sh --commit --acquisition-only` cannot mark the campaign accepted without these preflight checks. Original proof and workload gates remain in the full invocation.

Static checks executed against actual pushed files: 11/11 (four exact original jq predicates preserved, eager numeric commands absent, five original predicate/publication/admission functions unchanged, common discovery fold present). These are not kernel, Rust compilation, PostgreSQL, live incidence or latency tests. No host run in this author session. No new thread configuration or parser semantics.

Remaining architecture review: current MP restores prior world inventory and writes changed rows individually; graph and retrieval ledgers are persisted source-wide in local files; JMD proof replay is still interleaved with acquisition and may be a separate scheduling dependency. These must be measured and their live obligations audited before further optimisation or parallelisation. There is not yet a complete audit of all numeric SQL trigger side-effects, and the existing proof-demand path may still require numeric publication for particular original consumers. Retaining those interfaces is deliberate. Neither discovery nor a green performance gate retires an actual numeric demand.


## 7. Incremental ownership cut — 2026-12-03

The actual remaining architecture has three different dependency shapes. The MP API returns owner_order and an individual score for every retained owner, and its exact checkpoint digest commits the full ordered row inventory. The original top-32 feature panel can also change when any feature's global support changes. Therefore the existing diagnostic is intrinsically world-wide; merely querying the touched source cannot preserve that interface. This cut batches checked source-local row upserts/deletes into at most two SQL statements (zero for a zero delta), retaining the same full inventory digest, checkpoint, serializable transaction, full reference rebuild option and diagnostics. The receipt exposes row_write_statements and full_world_inventory_reopened. It is not a claim of selective MP read locality.

The next exact MP weld is a separately versioned candidate-only carrier: per-scope immutable row roots, consumer-wide feature-support postings and counts, signed source delta to ranked panel, intersection joins only for entering columns, and an on-demand world-wide score/export receiver. Existing whole-world score/digest outputs remain the explicit parity reference; a local delta cannot be called byte-identical to a full report. Reconcile actual diagnostic consumers before changing this API. Empty owners, deleted rows, changed rank, scope revisions, cap and source/consumer binding must survive. Compare SQL read/write counts, cold reference equality and no-change writes on actual sources. No implicit pruning or semantic authority.

The recursive driver now migrates v1 local checkpoints under the original lifetime lock to v2. It retains an exact digest-named v1 backup, writes each keyed search/entity/original-JMD-input/replay record first, verifies migration inventory, and publishes the v2 state marker last. On interruption, repeat the migration with identical records; conflicts fail closed. The four ledgers are no longer serialized with state.json. Each completed bounded provider attempt writes only its own keyed record, including all original continuation pages and error states. JMD proof records similarly no longer rewrite the graph. A new v2 checkpoint requires the four ledger directories; use the new binary only, never an older executable on a migrated campaign. Original graph/campaign snapshot and raw article packets still reopen on invocation; article selection and reentry still rewrite the graph/campaign state. This is a write-local cut, not indexed read locality, nor full graph-delta acceptance. The next weld is a transactional native graph/route index and keyed candidate worksets with exact path/provenance and shortest-depth parity; audit existing graph extension, selection and PG store owners before replacing them. Preserve the original historical route selection and discovery artifacts.

Golden Lean execution is no longer a prerequisite to selecting/finishing another article. The original EntityData input acquisition remains an explicit bounded provider step; the full manifest is now an explicit jmd-manifest export with exact raw revalidation. scripts/run_recursive_jmd_native.sh --commit performs one original checked replay under the same runner lock, with exact golden-head/clean-checkout checks and existing jmd-next/jmd-record inverse. Exit 3 means a bounded unit was consumed, not proof completion. The acceptance runner drains acquisition first and then replay with an independent SLR_P0_MAX_JMD_STEPS budget (default SLR_P0_MAX_STEPS); it still requires the original jmd-audit predicate even for acquisition-only release. Full campaign report is emitted after the acquisition loop rather than for every bounded step. Failures and holds remain visible; no independent proof is paid.

Implementation is source-written. No Rust build, PostgreSQL execution, operator corpus, golden Lean execution or measured performance acceptance in this author session. Existing release gates and no-CI/no-Cargo.lock constraints remain. Do not resume the 2220-route acceptance until the original measured gates pass. Before the next optimisation, test migration/restart with a retained v1 checkpoint, corruption/foreign key refusal, exact search continuation/replay equivalence, zero-write replay and set-wise SQL parity on a real database.

The follow-up adds two Rust source regressions to the recursive example (interrupted migration with exact replay, wrong-path refusal, and conflicting migration without marker advance), restores the existing executable bit of the article runner, and validates the replay queue response before branching. Only committed keyed proof receipts freeze artifacts; a pre-receipt orphan can be retried under the original lock. The keyed directories are trusted local durable storage, not an adversarial tamper-evident manifest: arbitrary deletion of an individual key is not independently authenticated at load. Full reference/recovery audit and indexed reads remain open. The tests are source-written, not executed with Cargo here.

Local executed evidence: bash syntax and six mock scheduler cases passed (checked result, exhausted queue, held result, failed execution, malformed queue and foreign golden head). Tested runner bytes match Git blob `daea70a70f141cd97e97596388e7f19b5a03cb94`. Reproducible harness: [check_recursive_jmd_scheduler_mock.sh](../../scripts/check_recursive_jmd_scheduler_mock.sh). Eleven original acceptance gate markers independently rechecked against the previous head; all remain present. These are not live Rust, Lean or PostgreSQL checks.


## 8. Controlling graph-first reconciliation — 2026-12-03

**Binding architecture, not a new optimisation or a new store.** This section supersedes any prior implementation order or diagram that privileges independent MP, retrieval, numeric or verification lanes. Sections 1–7 retain historical observations and source-written status; their local ledger and whole-world export are transitional. Do not implement further independent stores or scale the recursive runner on this interim topology.

### Prior constitution, directly re-audited

- [ITIR sole PostgreSQL spine mandate](https://github.com/chboishabba/ITIR-suite/blob/8a784366fe8325c52caa208185e09da95ae6fc79/docs/architecture/SINGLE_CANONICAL_STORE_AND_PG_SPINE_ROADMAP.md), §§1,3,5: one canonical PG database, PNF factors/graph, Wikidata and formal gap schemas; explicitly rejects JSONLedgerIsCanonicalStateStore and permanent alternative stores. The existing Rust runtime is the owner, ITIR thin glue. Local v1/v2 checkpoints are migration input, **not** a new durable authority or target architecture.
- [Foundation contract](../ARCHITECTURE.md) and [direct delta](../DIRECT_DELTA.md): closed sentence outward delta; append-only receipt/state; no closed-child rescans. Reuse exact native product/source coordinates.
- [Shared User/World Runtime](../shared_user_world_runtime_20260922.md), M7: lookup/quotient before producer, affected-consumer index, reviewed delta fanout; adjacency is not dependency, and a shared coordinate is not truth.
- [Materialisation/retention](../roadmap/world_materialisation_retention_replication_20260915.md): graph references and selected evidence materialisation are distinct; byte retention need not match world capability.
- [ITIR relational interlingua](../itir_relational_interlingua.md), [proof-directed investigation](../itir_inv1_proof_directed_investigation.md) and [November 26 roadmap](../roadmap/itir_informational_equivalence_maxcut_20261126.md): scope/consumer/revision-indexed evidence, existing persisted acquisition and reviewed dependency lifecycle, selective replay, original proof authorities.
- [ITIR deterministic formal gap join](https://github.com/chboishabba/ITIR-suite/blob/8a784366fe8325c52caa208185e09da95ae6fc79/docs/planning/deterministic_formal_gap_join_20261109.md): no separate AO/PNF/proof transport; use canonical indexed proof target, candidate routing not proof. The DASHI theorem-repository index is not a second SLR runtime store.
- [ITIR topical convergence plan](https://github.com/chboishabba/ITIR-suite/blob/8a784366fe8325c52caa208185e09da95ae6fc79/docs/planning/fleet_topical_pnf_world_model_convergence_20261027.md): avoid entire conversation graph retrieval per turn; spectral geometry a derived reduction. The older sublinear UI document's SQLite wording is superseded by the sole-PG mandate; its scaling hypothesis is not an established runtime bound.

### One logical indexed graph, not one untyped relation

The authoritative source/parser/PNF/proof records remain in their original typed PG owners. The graph is the common indexed coordinate and execution surface over these owners, not an authority to collapse their types, duplicate their payload or infer truth. Exact source manifestation/revision, parser/config, occurrence/factor, context, consumer, policy and authority scope remain distinguishable. Separate discovery incidence, typed semantic candidate relation, registered dependency (including absence/discovery), reviewed join, demand, lease, original proof evidence, licence and withdrawal. A route or MP score cannot establish dependency membership or payment.

Original source arrival -> checked source-local outward delta -> same PG transaction records changed graph coordinates and inverse incidence, durable affected-demand/work references and committed checkpoint. Retrieval resolves missing graph coordinates; original numeric publication and golden proof are invoked only by actual matching demands or explicitly requested verification/coverage policy. MP is an indexed derived projection, not a competing pipeline. Global ordered inventory/scores/report/export are explicitly requested consumers/reference audits, never ordinary acquisition prerequisites. Keep all original mandatory breadth/coverage obligations: absence of a proof demand does not suppress an authorised breadth route. Proof guard/currentness and canonical source authority remain independently checked.

### Existing owner / actual remaining weld (SLR #80 dc9761ca and main tree bc4aae10)

| Owner | Reuse | Actual gap, not a new subsystem |
|---|---|---|
| sl-pg-source-store/src/latent_world.rs (also main) | NEIGHBOUR_SQL and revision-sliced neighbour queries over algebra.relation, execution.dependency and legal_ir provenance/observation/residual records; bounded walks | Candidate discovery coordinates need exact typed projection into this existing graph surface; inspect EXPLAIN/index plans, avoid treating SQL UNION filter as proof of selective physical access |
| sl-pg-source-store/src/investigation_graph_binding_store.rs and mabo_proof_search_graph.rs (also main) | Original persisted graph binding and formal-demand/proof graph derivation | Reuse binding, original receipt and scope; inspect transaction-local APIs and exact dependency persistence before any general adapter |
| sl-legal-runtime/src/shared_world.rs (also main) | SharedWorldCoordinate, ConsumerDependencySlice, reviewed joins, quotient and affected_consumer_recompute_plan | affected_consumers still scans dependency_slices; use persistent reverse registered dependency index, not graph adjacency |
| sl-core/src/shared_incidence.rs; sl-proof-search-loop/src/incremental_envelope.rs | exact row/transpose checked signed delta, typed positive/absence/discovery dependencies, affected cone and retained transport | same-transaction original source/consumer membership producer and durable affected work/currentness; reuse existing numeric revision journals |
| sl-proof-search-loop/src/gap_world_routes.rs | exact request-ref associations, adjacency, deterministic bounded shortest paths, original residual/path verification | extended rebuilds all associations; plan scans adjacency keys for anchors and exports all original associations. Keep as independent comparator; project only needed original edges/anchors and preserve tie order |
| recursive_article_campaign.rs / recursive_world_campaign.rs | original provider, alias depth, origin/path witnesses, retry states | replace core and keyed JSON ledger with existing PG-native graph/work owner, atomic scope/lease/checkpoint, exact v1/v2 historical migration and replay; no second canonical ledger |
| source_report_routing_store.rs / numeric_pnf_identity_audit.rs | original source routing, signed edit audits, formal frontier, guarded wakes/licence/history and currentness | exact source-local demand binding and dirty queue dispatch, preserve authority and withdrawal; full SQL consumer audit still necessary |
| native_batch_moments.rs and world_observation.rs | exact signed moment updates, retained/entering ranked pairs, full reference scores | index support via original incidence; on-demand full scores/export; do not require full world inventory/digest on each local commit |

The existing legacy sl-world-store wire/SLRW projection is not a target canonical replacement. No new standalone database, full-graph clone, parser, semantic authority, or proof engine.

### Controlling P0 sequence (supersedes lane-first sequence)

G0: Audit live PG owners, migrations, FK/unique/index and query plans against typed original coordinates; choose existing owner extensions only after exact key/inverse and authority comparison. Pin same source and consumer. No speculative generic graph schema.

G1: Transactional native graph/source outward delta first. Original source, PNF incidence, candidate links, graph projection and affected registered dependencies/wakes share a checked commit or existing durable idempotent handoff with an explicit recovery invariant. Immutable original refs remain reopenable. Import exact v1/v2 provider/selection/receipt histories without reacquisition; only switch checkpoint authority after complete parity and interruption tests. Retire JSON as runtime state; retain historical backups as artifacts.

G2: Route, retrieval and frontier selection are indexed queries of G1: source-local search worksets, keyed provider outcomes, reverse dependency lookup, bounded neighbour traversal, incremental depth/alias propagation including shorter aliases and ties. Preserve every original route witness, mandatory breadth, missing anchors and failure/hold. No full graph/ledger reads per bounded provider step. Distinguish article depth from graph hops. Reuse reviewed joins only for the matching dependency slice.

G3: MP sufficient statistics and all numeric/report/diagnostic materialisation are derived from the same indexed graph/source support. Keep full old diagnostic as an explicit differential comparator; feature rank changes may require global derived work, not unrelated semantic rebuild. No omission authority.

G4: Exact registered demand -> numeric/typed source fibre -> independently checked golden evidence -> current guarded licence/withdrawal. JMD original-input and proof records are graph-keyed work with exact golden-head, QID, revision, digest, scope and policy. Separate execution does not create a competing architecture. Preserve all original required verification coverage and holds. No golden local replay promoted to independent payment.

G5: Original measured cold, parser-relative <=10%, exact replay, small-edit and same-domain gates plus nonvacuous historical/direct parity. Add graph hot-path gates: no world-wide reads/serialization/rebuild/export on a local arrival, no unrequested proof/MP materialisation, exact affected-cone/shortest-path/inverse parity, zero writes/re-evaluation on exact replay; test rollback/kill/retry, stale/foreign scope, absence/discovery wake, withdrawal, alias and rank change. Count actual examined rows, DB roundtrips, graph nodes/edges visited, registered work, bytes, elapsed and optional audit cost separately. Bounds are output-sensitive: new source factors + touched incidence + actual affected dependency/route cone; a genuinely global change may touch the world. Do not claim universal sublinear complexity or hide full audits in the hot path.

Release rule: do not launch the 2,220-route campaign on the interim JSON-backed topology; do not accept full-corpus rebuild as a per-article workaround. Preserve original receipts and parser/numeric work. Architecture audit is not Rust/PG/kernel/host acceptance. The G0 inventory is partial until actual migrations/indexes and host query plans are checked; G1–G5 open. No runtime changes in this documentation cut.

## Controlling deliverables and function-level regression ledger

See [canonical graph-first P0 ledger](../roadmap/graph_first_incremental_world_p0.md) for R01–R22, G0–G5 and D0.1–D5.4, original and new acceptance gates, exact source owner/function antipatterns and migration constraints. It is the shared controlling cross-sprint delivery contract; update it with implementation, do not maintain a competing plan. No runtime closure implied.
