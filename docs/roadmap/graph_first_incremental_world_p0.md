# P0 — graph-first incremental world: phases, deliverables and regression ledger

Status: controlling cross-sprint architecture and delivery contract; **OPEN**, not runtime or proof acceptance.
Baseline: SLR main `bc4aae10cb603d0ed1928d76e435193ce70b50c9`; detailed active implementation audit [PR #80](https://github.com/chboishabba/slr/pull/80) at `360055b69f85c16b75e985bea3de5adc22d7033f` (stacked on #79). Default branch is main. Paths in the ledger are relative to SLR; PR-only paths/functions are pinned to that audit, not asserted to exist on main. This document tracks work across existing M7/R1–R7/R4b and D04–D07, not a replacement product programme. Keep the detailed PR roadmap and this ledger reconciled; do not close a row merely because code was written.


## Current controlling checkpoint — 2026-12-03

| Gate | Source state | Remaining acceptance / implementation |
|---|---|---|
| G0 | Existing catalog, lexical and corpus physical audit; default allocation/tuple telemetry source-written | Live PG owner/index, raw reader and actual physical/EXPLAIN audit |
| G1 | Guarded sealed source delta, fenced acquisition, native runner, historical typed adoption | Production cutover, active/non-genesis migration, signed revision and review ownership |
| G2 | Persistent indexed selector, alias propagation, recovery and provider key workset; set-wise demand reads | External provider leasing, complete coverage and actual locality |
| G3 | Discovery MP-deferred; indexed integer moment writer and exact panel transport | Selective scores/catchup/physical parity and demand consumers |
| G4 | Positive registered work, authenticated handoff, strict signed dependency envelope | General revision/withdrawal/absence/discovery ownership, automatic affected execution, per-axis receipt currentness, JMD |
| G5 | Original gates retained, historical failures retained; default timing/PG allocation instrumentation | Exact-head compile, PG migration/replay/rollback/locality, 10% economy, physical storage target, indexed acceptance runner and six workload/kernel receipts |

PostgreSQL economy, not checkout size, is primary storage target. Default progress plus performance/PG allocation observations are binding runtime behaviour. Expensive full reference audits remain explicit; unavailable metrics stay unknown. See newest dated checkpoints below for actual source commits and execution boundaries. All gates remain open; no native acceptance inferred.



## Binding storage-ratio scope correction — 2026-12-04

User clarification: the primary compression score is the complete PNF/schema representation **excluding separately retained fulltext**, not a conflation of both. Track source retention and total system economy independently; retain the historical combined below-source target as an ambitious additional objective, not the sole measure of representation compression.

Existing owners: `generic_source_content_store.rs` and `storage_core.rs` persist identity-normalized UTF-8 bytes in `corpus.canonical_content` (explicit compression_ref NULL on the inspected write path; physical PostgreSQL/TOAST compression and deduplication savings must be measured). `native_lexical_storage_audit.rs` already reports selected relation allocations and logical lexical/product counts; its database-wide selected numerator cannot be divided by one parser run's source bytes to claim compression.

| Measure | Numerator (physical bytes, non-overlapping accounting) | Target / disposition |
|---|---|---|
| R_PNF = B_PNF / B_input | All source-derived structured representation required for exact reopen and use: parser payloads/roots/aliases, annotations/residuals, PNF factors/roles/products, symbol/morph dictionaries, required occurrence/coordinate/inverse tables and their indexes/TOAST; include legacy expanded rows still retained | Primary target <1, unmeasured |
| R_text = B_text / B_input | Retained canonical fulltext payload owner, required content addressing/indexes/TOAST; count each stored root once; independently retained raw source archives separately itemized | Desired <1, unmeasured |
| R_other = B_other / B_input | Remaining graph, MP, review, dependency/work, acquisition, proof, history and other retained PG allocations not already counted above | Report and minimize without weakening coverage or authority |
| R_PG = (B_PNF+B_text+B_other) / B_input | All in-scope persistent PostgreSQL relation allocations, each physical relation charged once | Preserve historical <1 whole-system objective as additional ambitious target; report independently, never infer from R_PNF |
| R_system | R_PG numerator plus independently retained external raw archives, proof artifacts, exports, etc., over the same denominator | Explicit complete retention budget; WAL/transient space and replication reported separately |

B_input is a pinned corpus's original input bytes before SLR transforms (record source artifact format and revision/duplicate policy). Also report canonical UTF-8 occurrence bytes and unique canonical root bytes and ratios against each, since compressed PDFs/archives and shared revisions change the baseline. Never silently substitute canonical UTF-8 bytes for raw input bytes. Scope numerator and denominator to the same corpus, versions, retention and producer head. Use isolated corpus databases or controlled marginal snapshots for physical attribution; shared or mixed-use allocations must be counted once, separately declared if unassignable, and cannot be silently excluded from a claimed complete ratio. Unknown input bytes or incomplete owner coverage mean held ratio. Fulltext embedded in structured rows is charged to that representation unless an audited non-overlapping split exists; do not remove retained bytes from the numerator by relabelling them. Report dictionary amortization and cold/replay/edit/same-domain marginal ratios as well as aggregate ratios. TOAST is a subset of table allocation; no double counting. Logical payload/row estimates and actual allocated bytes remain distinct.

G0-T2 / G5-T3 / C01 implementation: extend existing audit/observer and corpus budget receiver, classify installed owners by actual storage role (including JMD checkpoints and new selection history), enumerate physical partition descendants, preserve original source inverse and all raw readers; cheap default stage allocation and normalized ratios only when denominator and coverage are already available, expensive complete audits explicit. No parallel store or destructive compression migration. Source-level contract clarification only; implementation and physical PostgreSQL acceptance OPEN. Does not change the signed successor/H3/H6/JMD controlling functional P0.


## Binding consolidation and default PostgreSQL economy — 2026-12-03

User-directed requirements, in addition to G0–G5; no release or acceptance implied. Source checkpoint [03dfe4c9](https://github.com/chboishabba/slr/commit/03dfe4c99550890a4ea9b6422f5bfddca3be715e) on PR #80.

| ID | Deliverable | Closure condition | State |
|---|---|---|---|
| G0-W1 | Inventory and classify every native Rust executable/CLI/example/support entrypoint across all crates and donors | Each has a named owning core, wrapper, genuine demonstration, or independent acceptance purpose; no unclassified production entrypoint | PARTIAL: 112 example/support Rust files in 10 crates at d62c5d84 |
| G0-W2 | Physical core/wrapper separation | Operational wrappers under owning crate's `wrappers/`; core/reusable Rust under existing `src/` owners; preserve package/target names, flags, stdin/stdout, failure and receipt parity; audit path references and ITIR callers | PARTIAL: two byte-identical PG wrapper moves with explicit Cargo targets; large drivers and remaining CLI/bench/example inventory open |
| G0-W3 | Extract reusable operations hidden in entrypoints | Recursive campaign and long-document support first; preserve original checked interfaces, no duplicated logic, no new canonical store, no reverse core-to-wrapper dependency; keep independent reference tests separate | OPEN |
| G0-T1 | Default PG economy telemetry across all write stages | Reuse OperationTimer/PgAllocationObserver and original transaction counters; cover acquisition, retrieval, parser, PNF, graph, MP, review/proof and migration; stderr/log only; stdout authority unchanged; report telemetry overhead, failures and unavailable samples | PARTIAL: next-indexed, retrieve-indexed and mp-indexed checkpoints added; allocation component totals and index/TOAST shares added; remaining coverage and runtime tests open |
| G0-T2 | Physical versus logical storage economy | Total heap/table/TOAST/index allocation, signed marginal growth; original raw source bytes and unique canonical bytes separately; exact numerator/denominator and scope; logical product reuse, rows avoided, bytes per new region/factor/source where denominators already available; no division by zero or implicit cross-scope ratios | PARTIAL: physical component observations and allocation shares (basis points); full corpus budget is existing explicit audit; source-normalised default economy still open |
| G5-T3 | Measured storage/write/read economy | WAL bytes with attribution, tuple/index access, actual examined rows via explicit EXPLAIN, dead tuples/bloat estimates, peak memory, isolated source marginal allocation, exact replay write/space growth, same-domain reuse; measure instrumentation overhead with opt-out; preserve original 10% parser gate and original full corpus target | OPEN; no invented budget or physical compression result |

Default cheap metadata checkpoints must not scan the corpus or dictionary, run EXPLAIN ANALYZE, install extensions, rewrite tables, or replace an authoritative receipt. Allocation is page-granular, can change under concurrent activity and is not WAL or exclusive operation cost. TOAST (including its indexes) is a subset of table allocation, not an additive total. A zero physical delta is not proof of zero writes; absent observations are unknown. Full corpus accounting includes external/raw retained copies and retained receipts, without double counting and with scope and raw-source denominator recorded. Persist exact receipt head and stage boundaries; measure cold, replay, small edit and same-domain new-source on the indexed runner. Expensive audits are explicit, not mandatory work.

Wrapper migration must not postpone the controlling signed revision/affected-demand/successor loop. A Cargo `--example` invocation is a compatibility target name, not semantic ownership. Genuine research examples and independent acceptance/reference harnesses are not blindly relocated. Preserve existing public callers and original provenance; historical pinned paths remain historical. No CI, runtime merge, destructive migration or production activation authorized by this checkpoint. Native compile and PG execution remain outstanding.

## Binding generics-first production convergence — 2026-12-03

Product exit, not example migration count, controls G0–G5 and C01–C08. Existing [whole-product endpoint contract](world_formalism_actor_event_maxcut_20261127.md#binding-2026-12-01-product-whole-endpoint-re-audit--c01c08-user-story-acceptance-and-exact-welds) on #80 and original ITIR user stories remain binding. Use [generic LegalFollow](../generic-recursive-contract-follow.md) as the established precedent, not a new framework. Each production capability has one existing native owner and one supported execution path; cases, people, sources, consumers, policy and review manifests are input coordinates, not separate algorithms. Provider-specific source inversion and legal authority rules remain typed. No speculative universal trait, new crate, schema or per-workload orchestrator merely to tidy the tree. Historical receipt names and compatibility entrypoints may remain until caller/replay parity is established; do not treat them as independent production surfaces.

| Product exit | Controlling release work (existing owners) | Status |
|---|---|---|
| C01–C02 storage and exact original inverse | Native PG content, parser root/alias, annotation codec, full retention and physical budget; exact mixed-version byte inverse and rollback | OPEN |
| C03 exact hierarchical typed restriction | Original PNF factor/role inverse, SharedIncidence, signed source-local closure and protected support; no whole-world rebuild | OPEN |
| C04/C07 context handoff and native product access | Existing sealed capsule, original source expansion, active frontier CAS, authenticated thin ITIR facade and review UI | OPEN |
| C05 query/claim/revision currentness | Persistent signed revision/review/absence/discovery owner -> registered affected work -> automatic authenticated consumer evaluation -> retained successor receipts | OPEN |
| C06 real workload product exits | Six original pinned workloads plus distinct user stories (not paid by the public corpus set); generic source/review/query interfaces, actual positive licensed and explicit unsupported results | OPEN |
| C08 deployable native release | Indexed acquisition/parser/PNF/retrieval/JMD/proof lifecycle, actual Rust/PG/kernel acceptance at exact head, original cold/replay/small-edit/same-domain gates and post-parser <=10%, physical budget, restart/rollback, default telemetry; one release path | OPEN |

Actual source changes on #80:
- [df780916](https://github.com/chboishabba/slr/commit/df78091654335eebcb0f44d1c150a1a338d738b6) plus argument-forwarding correction [90001900](https://github.com/chboishabba/slr/commit/9000190082850da8d11dff69aeeb7b4408d17e86): existing recursive_article_campaign owns indexed selection, consumes original PG indexed workset/neighbourhood/registered residual/route origins, reuses Campaign::rank_candidates. Wrapper retains argument/consent checks, immutable pin write and stdout only. No new store or ranking implementation. Caller supplies residual inventory; completeness, snapshot/registered revision successor weld and native parity still unpaid.
- [d0513eb7](https://github.com/chboishabba/slr/commit/d0513eb717d3258a17edbecae717884fdd344f86): reviewed Wikidata context identity diagnosis now accepts consumer/surface/proposition namespace/jurisdiction inputs. Existing Mabo names are compatibility aliases/thin invocation; same baseline quotient, original provenance scope and candidate-only frontier. New source-written test exercises second consumer, missing reviewed provenance and receipt compatibility. This is one provider chart, not general identity admission; legacy first-source requirement scope retained pending explicit multi-source authority work.
- [eff2cc41](https://github.com/chboishabba/slr/commit/eff2cc4124a20c9fd9b035fc3ee1b42d3c45bbce): legacy release script still calls the filesystem article/JMD path, so default fails closed before work; explicit SLR_P0_LEGACY_REFERENCE=1 retains historical comparator only. This is a release guard, NOT implementation of indexed acceptance.

Next implementation priority: close persistent signed revision and automatic consumer currentness and native JMD/catchup/active historical adoption in the existing owners; extract remaining indexed lifecycle and parser/finalizer operations as necessary for one native production call path. Reconcile existing donor tails only where they supply an unmet product exit; classify duplicate cases as fixtures/projections or historical compatibility, not new implementations. Keep currentness and authority negative controls, exact source inverse and default PG economy. No all-HOLD acceptance, no runtime merge/activation until original gates pass. Source-written only; native compilation/PG/kernel not executed.

## P0.1 — original registered revision incidence, 2026-12-03

Source-written on PR #80, not release acceptance. [0354187d](https://github.com/chboishabba/slr/commit/0354187d197935175331e1452337f3146bb98da1) moves direct source membership selection into the existing formal-proof-bridge owner: load_open_source_demands_tx accepts a bounded union of revision refs for one exact consumer, reuses the existing GIN array index and batch demand decoder, validates inverse and rejects over-cap results. Existing positive source nomination delegates to it, retaining immutable nomination identity and same-transaction publication. [61256a2b](https://github.com/chboishabba/slr/commit/61256a2b09f0e3b43d6815d9603d1947c5ea7ea1) connects the original sealed source edit audit (same origin, checked splice, dirty window and original numeric dependency geometry) to both before/after direct registered source membership in the same read snapshot. Output distinguishes old-only, new-only and both by demand, retains original statement/PNF/obligation/dependent refs and reports missing formal owner as held, not an empty complete frontier. No repeated direct incidence read on payload pages. Same revision is not a revision transition. This is an explicit audit, not a hot-path whole-source rescan.

Mathematical direct incidence: for a consumer's open demands, D(A union B)=D(A) union D(B), where membership means intersection with the original registered source revision set. Independent finite mask model executed 16,384/16,384 combinations over four revision coordinates and consumer/open-obligation flags; this does not execute SQL or Rust. [292e8892](https://github.com/chboishabba/slr/commit/292e88926b8dc199615c99121e55783f07a98704) supplies opt-in read-only PG parity against two independent singleton queries, rejects vacuous original inventory, tests repeated input key deduplication. Native compilation and PG test unexecuted, no CI.

Remaining controlling weld: bind explicit source/review currentness transitions to producer-owned durable predecessor/successor coordinates, not to arrival order or a caller-declared splice. Direct open-demand incidence is not all affected consumers: closed/protected historical licences, registered absence/discovery and definition changes, transitive dependency closure, transactional dispatch, durable attempts and authenticated successor receipts still required. No new schema, crate, scheduler, automatic proof authority, source retirement or deployment introduced. P0.2–P0.7 and all complete product gates remain open.

## P0.1 — producer-owned review currentness and existing consumer work, 2026-12-03

Existing owners re-audited: S29 review_workstation_store already owns item lock and command receipt; m094 numeric horizon queue and original_review_item_ref/query_ref registration already exist; native identity projection journal already owns signed changes and scoped licence withdrawal. LegalWorldCoordinate and revision_consumer_bridge are in-memory projections; generic immutable source revision persistence does NOT establish active source supersession. Do not create another scheduler or infer currentness from provider arrival.

- [afaad39a](https://github.com/chboishabba/slr/commit/afaad39a849b9b7f9c72a186bf2e32bb6b396f3b), [20721ef0](https://github.com/chboishabba/slr/commit/20721ef0d2e37b695f465f5b53ac93d699f6f99e): original semantic.review_receipt extended with nullable predecessor/successor status and qualification fields (additive migration, no new table). Raw and command writers lock the same item, check semantic and action/effect pairing, enforce exact predecessor and CAS state; historical receipt replay does not mutate state. New-format command replay reopens original predecessor, validates persisted receipt and qualification, returns current item. Legacy commands without predecessor cannot establish exact command replay; historical raw receipt replay remains non-mutating and predecessor unknown. No source supersession authority from a review status.
- [1e49792a](https://github.com/chboishabba/slr/commit/1e49792a66d8fa4f118f38ee8617b2a2d04a20b2): new substantive review receipt, including changed qualification at same status, reopens existing registered m094 work keys using exact review item/query and registered consumer membership in same transaction. No new demand; navigation and raw exact replay do not requeue. Missing numeric queue leaves review durable without dispatch, late registrations need catchup. Bounded 4096 keys; over-cap aborts, no partial acknowledgement. This is direct queue re-entry, NOT actual automatic worker drain, persistent transitive closure, formal proof payment, query licence invalidation, or complete review dependency coverage. Physical index plan and concurrency/lock-order acceptance unpaid.
- [03513b09](https://github.com/chboishabba/slr/commit/03513b0949ec7ed01f8dd1c00eee265ca6bb3089): fix legacy revision consumer bridge retaining caller-paid old coverage after revision change; clear stale manifestation as well as source/spans, filter stale formal witnesses by exact digest/query, preserve digest on no-op; conservative full coverage reset only for actual source revision change. Existing query-scoped compiler remains selective path. Source-written tests for stale fully-paid coverage and review predecessor/action checks.

Next: authenticate an explicit scoped source selection/supersession against actual original reviewed source/revision coordinates and a durable predecessor; bind source/review transitions to existing direct and transitive registered dependencies, persist changed-work receipts, drain native queue and recheck/retire guarded licences on actual input changes including concurrent issue/revalidation. Do not imply all licences or all dependencies are covered by review_item_ref. Historical adoption/late registration, absence/discovery and successor receipt checks remain open. Additive receipt columns require local migration/caller parity, especially historical raw receipt writers and command replay. No runtime migration executed, no compilation, PostgreSQL or kernel results, no CI, no deployment. P0.1 partial, P0.2–P0.7 unchanged.

## P0.1 — scoped reviewed source selection and guarded currentness, 2026-12-04

Re-audited original generic_source_content_store, legal_source_manifestation, correspondence_review_store, S29 review_workstation_store, existing numeric source interval and m094 queue, existing guarded query licence owner. Acquisition identity, relation review and source selection are distinct; no existing durable generic scoped selection was found in these inspected owners. One new transition table in existing ingest schema is necessary to persist this previously absent coordinate, not a second source/PNF/review/work queue. No acquisition implicitly selects a revision.

- [694afed1](https://github.com/chboishabba/slr/commit/694afed198958333526424e0751fabaf384c8055): existing generic source owner implements explicit selection scope (source, provider, consumer, query, policy), predecessor-pinned proposal through S29 ScopeHandoff, reopens original canonical bytes for both revisions and requires exact currently accepted new-format S29 receipt. Serializable scope lock, unique predecessor/sequence, deterministic transition identity and exact replay without state/queue mutation. Initial explicit selection and replacement supported; no automatic latest, global legal supersession, cross-provider equivalence or deselection. Return to prior revision has new transition identity (ABA protected). Existing direct formal incidence records demand references as candidate nominations, not dispatch, because formal demand lacks exact query/policy coordinates. Existing m094 rows matching original source interval plus consumer/query/policy and either revision are reopened in same transaction; >4096 aborts; absent registration recorded null, not complete. Reopening old work does not establish successor binding or drain.
- [4ef5075b](https://github.com/chboishabba/slr/commit/4ef5075b955299f087639b5a08e331d496a90a2e): existing guarded numeric licence owner withdraws active nonselected generic-revision handles in exact origin and consumer/query/policy scope, retains original history; issuance and revalidation reject a nonselected revision or no-longer-accepted selection review within own serializable transaction. This covers only the existing guarded numeric licence path and explicit selected generic origins; other source families and unregistered scopes remain under original contracts. Schema installation before workers and concurrent selection/issue/revalidate lock ordering and serialization retry require local verification; no general licence currentness claim.
- [99a2f2bc](https://github.com/chboishabba/slr/commit/99a2f2bc72d3ba1d20e328dda6f84fedbded5dc0): existing source-open CLI exposes install-selection, prepare-selection, commit-selection, inspect-selection; no extra executable or semantic wrapper. Immutable history update/delete guard. Inspection distinguishes current head and current review acceptance, not a live proof handle. Explicit local operator/DB trust boundary remains; ITIR authenticated review/capability facade still to be welded. [aa598ae4](https://github.com/chboishabba/slr/commit/aa598ae4431e1dadff4f00c6adde36806ff3ec6a) isolated PG fixture test for exact accepted review, before/after selection, replay, foreign scope and historical source retention; source-written not executed. Independent finite Boolean scope/retirement model 864 cases passed (not SQL/Rust/concurrency testing).
- Remaining P0.1: actual source-specific successor PNF/query mapping and complete registered positive/negative/discovery dependency closure, durable dispatch and checked successor receipts, native worker drain; review revocation immediate retirement/late registration catchup; explicit scoped deselection and provider/authority-specific source selection; authenticated ITIR product surface. Existing direct formal nominations not yet durable work attempts. Additive schema and CLI must be compiled and exercised locally, test concurrent licence issuance and revalidation, measure physical PostgreSQL work/storage and source reopening costs, reconcile PR ancestry. P0.2–P0.7 unchanged. No live migration, no CI, no deployment.

## P0.1 / C03 / C05 — selected successor numeric reconstruction, 2026-12-04

Binding whole-loop objective: acquire → represent → reason → residual → acquire missing evidence → verify → admit → selectively revise → ITIR. No case-specific production engine. Existing numeric PNF compiler and original checked splice chart reused, not a new parser or scheduler. [f47818fe](https://github.com/chboishabba/slr/commit/f47818fe36299d56274ccac35793ee99bb4950f4) adds bounded advance_scoped_source_selection_pnf on the same canonical PG spine: reopen exact current selection and original registered predecessor anchors, verify original canonical byte prefix/suffix against a declared codepoint splice, transport unchanged original token spans, run original numeric prefix compiler for successor parser run, then recheck selection and nominate independently compiled demand IDs by exact ordered token span inverse and typed residual/target/recency coordinates. Dirty, absent or ambiguous anchors stay explicit residuals. Initial selection requires original registration. No copying old demand IDs, witnesses, proof licences or constraints; typed matching is only candidate correspondence. [1e752a46](https://github.com/chboishabba/slr/commit/1e752a4677e4e9549e7d5dfa4012e154aed4b4b6) reuses one chart per pass, matches optional role coordinate too, checks whether exact successor consumer registration is independently present, exposes bounded advance-selection-pnf via existing source-open CLI. [ebc538fb](https://github.com/chboishabba/slr/commit/ebc538fb9f5664f68d2adc82e55d9471a217e6a2) persists exact before/after work membership in new selection receipts, wakes only successor-member registered keys, leaves old-only historical work unchanged, guards existing named-topic transport on selected currentness when same spine installed, adds Unicode/insertion splice regression.

Scope remains candidate PNF reconstruction; automatic query reconstruction for changed anchors, positive/negative/discovery dependency closure, independent support transport, durable successor registration/dispatch and original native consumer execution plus authenticated JMD/Agda/Lean result remain required. Existing named-topic transport is policy-specific; do not generalize it by fabricating an answer or declaring represented slice drained. Same-spine guard does not cover legacy split DB paths. Each call reopens source bytes and bounded predecessor inventory; existing prefix compiler can scan metadata/prefix, and per-demand token/nomination reads still need batching/output-sensitive physical acceptance. No native compilation, SQL acceptance, live migration or CI performed. Existing six workloads and original performance/storage gates remain binding. Continue in parallel on G0–G3 economy and G4 formal execution; no workload-specific wrappers.

Repository convergence audit before this update: #79 five commits behind main (only canonical roadmap); #80 five commits behind #79 (only canonical roadmap). Verify net upstream changes and identical roadmap blobs before tree-preserving ancestry merge, never promote unaccepted runtime to main. All three roadmap layers remain one product programme. 

## G4 / C05 — automatic discovery and execution of independently issued formal receipts, 2026-12-04

Existing formal bridge and native numeric wake remain the only owners. [002a4b4f](https://github.com/chboishabba/slr/commit/002a4b4f29befd5787f5a6e4b76bccb1b9010140) adds discover_authenticated_formal_evidence_tx: from a live registered demand in a serializable snapshot, discover a unique verified referee receipt in the existing independently controlled formal.referee_receipt store. Require the original restricted-role privilege check and exact complete premise binding before returning evidence coordinates; missing receipt is a residual, ambiguity or malformed/foreign receipt refuses. No caller-supplied evidence assertion or locator, no fabricated checker output, no weaker payment API. Physical lookup plan/index still needs referee-owner acceptance; no DDL on referee store.

[ed47958c](https://github.com/chboishabba/slr/commit/ed47958c8ff46ee0c0266193e9aceb54ac135fd0) connects selected source demand execution: exact current reviewed selection, registered successor formal demand, independent query/policy/source binding, existing authenticated premise persistence, existing native wake, producer-side identity projection and original rollback-only numeric domain probe, signed Rust recomposition via existing incremental_envelope checker, guarded licence when all original gates permit. Store transition context in existing durable wake history. Reject predecessor-dependent comparison as successor-only; missing domain binding or original proposition holds; existing numeric domain path supports empty policy only, other policies remain unpaid. Older explicit wake path also checks selected source currentness before projection writes. No permanent semantic admission, typed completeness or historical truth claim. Same-spine serializable transaction; concurrency and retry verification still required.

[6eb0cbc5](https://github.com/chboishabba/slr/commit/6eb0cbc50b2f160abc064f8f19a74f9ec730a699) adds bounded keyset traversal of original directly registered open successor formal demands, one demand per pass, existing CLI source-open advance-selection-formal / next-selection-formal with original Rust checker. Traversal exhaustion is not closure; restart to revisit newly registered/awaiting receipts. Successful wake attempts use original durable history; cursor is not a durable completion marker. Repeated authenticated attempts can write history; zero-write replay and selective scheduling not yet accepted. Read-only opt-in restricted-role independent referee discovery fixture committed; no Rust, PostgreSQL or kernel test executed.

Remaining controlling whole-loop welds: generic successor query registration and complete independent support/absence/discovery closure, producer-backed H3/H6 represented-slice readiness (do not fabricate named-topic answer or drained flag), actual automatic external JMD/Agda/Lean proof generation and publication, selective MP catchup, durable completion and withdrawal, authenticated ITIR product access, six workload / economy / deployment acceptance. Existing native proof receiver executes only after an independently issued receipt exists. No new schema, table, crate, executable or scheduler, no live migration or CI. Synchronize roadmap and preserve upstream ancestry without promoting runtime to main.

## G1/G3/G4 / C05 — original successor registration and bounded generic H6 execution, 2026-12-04

Recovery-first donor audit: original SensibLaw f9c4670ef04b40e8153caa7dd00fa1eba7013ef4 m086 candidate observation/evidence, m094 consumer queue and reverse dependencies, m110 H3/H6 advancement, m167 object/factor token support, m208/209 desired/current candidate reconciler and parent frontier. m110 advances a whole run/document/consumer/query/policy scope, NOT one arbitrary demand. SLR's original named-topic path additionally owns its own H3 materialization and validity, so do not fabricate a named-topic answer or claim its represented slice drained.

- [0676fe2c](https://github.com/chboishabba/slr/commit/0676fe2cde7c7fd7705256ca4063d477a2ce4cbe): existing selected successor compiler now registers independently reconstructed unique demand candidates in the original interval and m094 H3 queue plus positive reverse-dependency owner, in one serializable current-selection transaction. Only original prefix interval [0, predecessor region end) and local/preceding recency classes 1–3 are transported to [0, successor region end); other policies/interval geometry remain residuals. Exact readback, conflict refusal, idempotent inserts, actual rows inserted counted. Candidate registration is not semantic query equivalence or independent support transport. Original H3 dependency SQL extracted once and reused by historical named-topic path. Existing prior-source work and authority not copied.
- [02e7fa7a](https://github.com/chboishabba/slr/commit/02e7fa7ab062e23699ba877b982481710c6e8bab): selected generic native H6 step using independently registered original demand coordinates, durable completed H3 residual outcome, current H3 inventory, exact known planner-only owner, absence of existing proof/sufficiency authority, original H6 validity/current projection, and original scoped m110 producer and queue advance. Reuse one H6 evidence/dependency producer in both historical and generic paths. Restrict to singleton scope until joint readiness is proved; no H3 acknowledgement from H6, no caller readiness flag. Newly woken H3 or validity debt remains pending; no ready H6 is a read-only logical no-op. Prior H3 producer receipt is required; newly registered H3 remains unpaid. Existing source-open advance-selection-numeric CLI is thin. [9b1d690c](https://github.com/chboishabba/slr/commit/9b1d690c1d1b4179c6d99656f7bd53804795075b) registers source-object and represented factor target token support (original m167), rechecks authority absence before H6 acknowledgement, adds isolated nonvacuous H6/replay/foreign-scope acceptance fixture. No native or PG execution performed.
- Proof production donor audit: ITIR formal artifact packaging is transport-only, independent referee is sole writer of formal.referee_receipt, SLR existing proof-search-scheduler is candidate selection only. Existing receipt-driven execution remains connected. Actual formal statement recovery, governed invocation of original JMD/Agda/Lean producer and independent publication remain unpaid; do not treat process exit, statement digest or packaging as a kernel proof. No new proof queue or executable. Selective MP owner already exists; scope indexed by consumer/revision/parser/source hash rather than query selection, so deleting predecessor MP contributions on selection would be unsound without independent support/selection membership. Keep historical scopes and existing explicit catchup until proper scope projection is welded.

Next controlling native weld: actual generic H3 producer and producer-backed represented slice readiness, joint m110 advancement over all exact registered sibling demands, complete positive/absence/discovery and late-registration wakeups; then automatic proof production/independent publication, selective MP and durable completion through same recurrence. H6-only execution is deliberately not a complete H3/H6 loop. Existing per-demand reads, full-source/prefix observation work, validity/schema setup and write economy need physical PG acceptance. Exact-head Cargo, PG, kernel and six workload acceptance still outstanding. No new table, crate, scheduler, production Python semantics, CI, live migration or deployment.

## 1. Binding invariant and original owners

**A new source extends the existing indexed world. It never reconstructs the accumulated world as an ordinary acquisition prerequisite.** One logical typed graph over the sole canonical PostgreSQL spine. Source bytes, manifestations, parser and PNF observations, candidate incidence, reviewed evidence, demand and formal proof/payment keep their original ownership and exact inverses. ITIR glue only; production semantics in SLR/Rust. MP, retrieval, numeric publication, verification, exports and UI are graph-indexed operations, not parallel canonical pipelines or stores.

Read before implementation:
- [Foundation contract](../ARCHITECTURE.md), [direct delta](../DIRECT_DELTA.md): closed-child outward delta, no interior rescanning, append-only receipt, deterministic Rust and candidate/admission boundary.
- [Shared world M7](../shared_user_world_runtime_20260922.md): dependency slice, shared-world lookup/quotient before producer, affected-consumer index, reviewed delta fanout.
- [Materialisation / retention](world_materialisation_retention_replication_20260915.md): graph reference vs source byte retention vs replication.
- [Relational interlingua](../itir_relational_interlingua.md), [proof-directed acquisition](../itir_inv1_proof_directed_investigation.md): consumer/context/source scope, persisted obligation and route lifecycle.
- [ITIR sole PG mandate](https://github.com/chboishabba/ITIR-suite/blob/8a784366fe8325c52caa208185e09da95ae6fc79/docs/architecture/SINGLE_CANONICAL_STORE_AND_PG_SPINE_ROADMAP.md): no canonical JSON/SQLite/SLRW runtime alternative; original PNF/graph/formal schemas. Independent theorem-repository index is not an SLR runtime store.
- [ITIR deterministic formal gap join](https://github.com/chboishabba/ITIR-suite/blob/8a784366fe8325c52caa208185e09da95ae6fc79/docs/planning/deterministic_formal_gap_join_20261109.md), [topical convergence](https://github.com/chboishabba/ITIR-suite/blob/8a784366fe8325c52caa208185e09da95ae6fc79/docs/planning/fleet_topical_pnf_world_model_convergence_20261027.md): indexed proof owners, avoid full graph retrieval, no new AO/proof transport.
- Historical SensibLaw [hot-path constitution](https://github.com/chboishabba/SensibLaw/blob/main/docs/architecture/SEMANTIC_HOT_PATH_OPTIMISATION_STYLE_GUIDE.md), [numeric economy](https://github.com/chboishabba/SensibLaw/blob/main/docs/numeric_incremental_runtime_economy.md), [numeric optimisation status](https://github.com/chboishabba/SensibLaw/blob/main/docs/architecture/NUMERIC_PNF_OPTIMISATION_STATUS.md); historical donors only.
- PR #80 [architecture §8](https://github.com/chboishabba/slr/blob/360055b69f85c16b75e985bea3de5adc22d7033f/docs/architecture/slr_source_world_architecture.md#8-controlling-graph-first-reconciliation--2026-12-03), [detailed roadmap](https://github.com/chboishabba/slr/blob/360055b69f85c16b75e985bea3de5adc22d7033f/docs/roadmap/world_formalism_actor_event_maxcut_20261127.md), [graph-first diagram](https://github.com/chboishabba/slr/blob/360055b69f85c16b75e985bea3de5adc22d7033f/docs/architecture/slr_source_world_architecture.puml). These are source/planning records, not host receipts.

Model: G' = G ⊕ Δ_s (checked source-local signed delta). Select affected registered dependencies by reverse index and transitive closure, including positive, absence, discovery and definition changes. Transport unaffected rows with exact currentness/scope witness; evaluate the affected rows against the same successor snapshot. Candidate graph adjacency is not semantic dependency or licence. Full graph audits remain explicit differential comparators. Work is output-sensitive to new factors, touched incidence, actual affected dependency/route cone, and index maintenance; a genuinely global change may be global. No universal sublinear claim. Global MP rank or score changes do not imply semantic recompilation.

## 2. Regression ledger — exact files/functions, disposition and acceptance

Status vocabulary: OPEN = not welded; PARTIAL = source-written mitigation, original defect remains; REPAIRED-SOURCE = source-written correction, native/current-head acceptance outstanding; GUARD = preserved architectural rule. Every row must retain provenance and negative controls.

| ID | Existing file / actual function or operation | Regression / antipattern | Required replacement / acceptance | Status / phase |
|---|---|---|---|---|
| R01 | `scripts/run_recursive_article_native.sh`; `numeric_pnf_identity_audit.rs::publish_native_source_relation_prefix`, `reopen_native_original_relation_packet` (full paths below) | Previous eager last-source-token → compile-prefix → publish-relation-prefix → relation-reopen on every article; repeated prefix work (~234 invocations for 3,741 sentences at 16 per call) before discovery | Original direct source report, exact historical/direct incidence parity; numeric work remains demand-bound; preserve prior packets and outstanding numeric obligations | REPAIRED-SOURCE G3/G5 |
| R02 | `crates/sl-pg-source-store/src/numeric_pnf_identity_audit.rs::query_native_source_report_with_moments`; `inspect_native_source_report_inputs`, `project_recorded_source_predicates_indexed_on_tx`, `native_source_report_window_on_tx`; `numeric_pnf_source_bridge.rs::PreparedOriginalParserSnapshot` | Common source report still coupled to world MP export; potential redundant source snapshot/projection reads | Checked original PNF/name/role inverse; source-local graph delta independent of diagnostic; measure source projection work; audit original SQL consumers before removing any producer | PARTIAL G1/G3 |
| R03 | `crates/sl-pg-source-store/src/native_batch_moments.rs::apply_checked_batch_moments_tx`, `apply_native_batch_moments_tx`, `rows_digest` | SELECT all world rows; reconstruct SharedIncidence and index; hash ordered world inventory every change | Scope roots, indexed forward/reverse supports and counts; signed deltas; exact cold comparison including empty/deleted owners and rank changes | OPEN G3 |
| R04 | Same MP functions; `ingest.slr_source_batch_mp_head/scope/row` | Prior per-changed-row INSERT/DELETE roundtrip | Existing set-wise upsert/delete (0–2 row-write statements); serializable count and identity checks; prove real PG parity and zero unnecessary writes | REPAIRED-SOURCE G3/G5 |
| R05 | `crates/sl-proof-search-loop/src/world_observation.rs::source_mp_incremental_diagnostic`, `source_mp_from_moments`, `finish_source_mp`; MP receipt `owner_order`, scores | Full world-wide centered rows/scores and ordered export required even for local arrival; top-32 rank can change globally | Explicit versioned diagnostic demand; indexed support counts/intersections for entering features; keep old full export as reference; candidate-only, no evidence omitted | OPEN G3 |
| R06 | `crates/sl-world-expansion-runtime/examples/recursive_world_campaign.rs::State`, `save`, `load_state`, `read_records`, `put_record`, `State::ledger`, `State::graph`, `State::campaign` | v1 whole JSON graph/raw ledger rewrite per retrieval; v2 reduces writes but still loads all four ledger directories, packet and graph inventories, clones maps; local JSON cannot be canonical | Migrate original v1/v2 bytes/refs/error/replay/selection history to existing PG owners, transactional head/CAS, retire JSON runtime authority; only backup/export artifacts remain; no re-acquisition | PARTIAL G1/G2 |
| R07 | Same driver `search_workset`, `"search"`, `"entity"`, `"jmd-input"`, `"jmd-next"` | Whole ledger scan/read, all search pages and article subjects scanned to find pending work; full input manifest once per step (historical) | Source-local work keys, durable indexed pending/held outcome and continuation queues; exact pinned input and provider inverse; explicit manifest export only | PARTIAL G2/G4 |
| R08 | `crates/sl-world-expansion-runtime/src/recursive_mention_bridge.rs::reenter_article_source_report`, `reenter_article_discovery`, `reenter_checked_source_report`, `attach_mentions`; driver `"reenter"` | Staged graph/campaign clones and repeated extension; PG MP commit, file receipt and graph checkpoint not a unified transaction | Source-local original association delta; existing PG transaction or explicit idempotent durable handoff; atomic checkpoint, witness parity, failure/recovery | PARTIAL G1 |
| R09 | `crates/sl-proof-search-loop/src/gap_world_routes.rs::GapWorldGraph::extended`, `from_associations` | Every extension rebuilds all prior associations and adjacency | Persist only new/changed exact request-ref incidences; indexed neighbour lookup; full old constructor as parity referee | PARTIAL G1/G2 |
| R10 | Same `GapWorldGraph::plan`, `paths`, `verify_route`, `verify_gap_route`, `bind_original_event_dependencies` | Scan adjacency keys for anchors, repeat bounded BFS per root, full original_associations export on plan | Exact anchor key lookup, affected bounded traversals and original deterministic tie-break/path inverse; scoped report; verify original demand/consumer/proposition/source | PARTIAL G2 |
| R11 | `crates/sl-world-expansion-runtime/src/recursive_article_campaign.rs::Campaign::normalize_depths`, `select`, `stage`, `key_depth`, `nominate_many`, `report` | Global route/origin/alias work, clone stage and report; repeated normalization and selection exposure | Incremental shortest-depth relaxation from changed route/alias/seed; indexed pending queue; preserve breadth and gap priority; article depth != graph hops; compare full reference across ties/shorter aliases/failures | OPEN G2 |
| R12 | `crates/sl-legal-runtime/src/shared_world.rs::SharedWorld::affected_consumers`, `set_dependency_slice`, `admit_reviewed_join`, `affected_consumer_recompute_plan` | All consumer slices scanned; shared adjacency must not be mistaken for dependence | Durable reverse registered dependency index; exact scope/reviewed join and affected consumer parity | OPEN G1/G2 |
| R13 | `crates/sl-core/src/shared_incidence.rs::SharedIncidence::apply_checked_row_delta`, `IncrementalBinaryMoments::apply_checked_row_delta`; `crates/sl-proof-search-loop/src/incremental_envelope.rs::ProjectedEnvelope::affected/update` | Existing local signed-delta and envelope kernels not the default persisted campaign path | Reuse forward/transpose, before/after checks, positive/absence/discovery cone; original successor producer and durable dirty/held records; exact retained transport and cycle controls | PARTIAL G1/G3/G4 |
| R14 | `crates/sl-pg-source-store/src/latent_world.rs::NEIGHBOUR_SQL`, `REVISION_SLICED_NEIGHBOUR_SQL`, `load_latent_world_rows_with_budget`, `load_latent_world_rows_with_context_revision_slice` | Existing union of algebra.relation, execution.dependency, legal_ir provenance/observations not yet welded to recursive candidate incidences; outer filter does not prove physical index locality | Audit real keys/indexes and EXPLAIN; use indexed exact scoped neighbours; preserve relation types/original proof and review authority; no speculative alternate graph schema | OPEN G0/G1/G2 |
| R15 | `crates/sl-pg-source-store/src/investigation_acquisition_store.rs::persist_acquisition_queue/load_acquisition_queue/persist_acquisition_update/load_acquisition_lifecycle`; `investigation_graph_binding_store.rs::persist_investigation_graph_binding/load_bound_investigation_graph_projection`; `mabo_proof_search_graph.rs::derive_mabo_proof_search_graph/persist_mabo_proof_search_graph/inspect_mabo_formal_demands` | Existing PG acquisition/graph/proof owners bypassed by independent campaign state; transaction and scope parity unestablished | Reuse original lifecycle/graph binding and formal demand rows; audit on-tx interfaces and original keys; no duplicate semantic store | OPEN G0/G1/G4 |
| R16 | `crates/sl-evidential-reopen/src/lib.rs::sparse_wake/dependencies_for`; `crates/sl-legal-runtime/src/query_revision_impact.rs::compile_query_dependency_slice/compile_query_world_impact`, `revision_consumer_bridge.rs::invalidate_projection_for_revision/compile_revision_reopened_consumer_research`; `numeric_pnf_identity_audit.rs::persist_identity_projection_delta_tx`, `record_native_identity_projection_checked_tx` | Existing revision/wake/transport kernels and signed journals not unified with actual source-arrival dependency dispatch; identity producer still observes full represented demand before delta | Native dirty cone from actual original incidence, absence/definition/discovery changes, exact old/new scope and receipt currentness; audit m072/m077/m080/m086/m094 and typed demands | OPEN G1/G4 |
| R17 | `crates/sl-pg-source-store/src/source_report_routing_store.rs::inspect_consumer_formal_frontier`, `record_recursive_formal_wake_checked`, `inspect_recursive_formal_wakes`, `revalidate_recursive_query_licence`, `withdraw_recursive_query_licence`; driver `"proof-reopen"`, `"proof-retry"`, `"proof-use"`, `"proof-withdraw"` | Consumer-wide formal inventory scan, missing generic exact event-demand adapter and complete registered dirty dispatch; local receipt not payment | Actual typed dependency/demand indexed work; same-snapshot independent authenticated proof, guarded payment/withdrawal/currentness; held/missing/conflict explicit; audit all numeric SQL side effects and proof consumers | OPEN G4 |
| R18 | `scripts/run_recursive_article_native.sh`, `run_recursive_jmd_native.sh`; driver `"jmd-next"`, `"jmd-record"`, `"jmd-audit"`, `"jmd-manifest"`; `recursive_jmd_replay.rs::validate_report` | Previous golden Lean run before next acquisition; separated scheduler still has whole-state reads and no native graph demand/work owner | Key by golden head/QID/revision/digest plus actual scope/policy; independently scheduled demanded verification, explicit full audit/manifest; preserve original required coverage and exact inverse; never elevate local JMD replay | PARTIAL G4 |
| R19 | `scripts/run_recursive_p0_acceptance.sh`, driver `"report"`, `"gap-audit"`; MP `SLR_NATIVE_MP_VERIFY_FULL` | Per-step full report historically; reference rebuild for each source under acceptance flag can hide ordinary hot-path locality | Separate measured ordinary work from explicit parity/audit; retain original strict reference gates and require both; no per-source full dump in production; no weakened coverage | PARTIAL G5 |
| R20 | `crates/sl-pg-source-store/src/db_native_long_document.rs::finalize_db_native_long_document_with_candidate_commit_batch_size`, `db_native_parser.rs`, `candidate_pnf_store.rs`, `corpus_reconciliation_store.rs`, `scale1_auto_event_store.rs::discover_scale1_auto_event_proposals/bounded_pair_refs/pair_input_ref` | Historical repeated parser token queries, eager M12 and cold compilation, per-product/per-pair writes, broad event joins; warm finalizer corrected but source-wide snapshot/materialization/pair inventory still requires measurement | Reuse original checked stages/products; bounded checkpoint/set-wise persistence; exact cold/warm/edit/domain gates; measure remaining touched-only work, no parser regeneration | PARTIAL G1/G5 |
| R21 | `crates/sl-world-store/src/lib.rs::world_schema_sql/ingest_wire`; local state.json, ledger-v2 and SLRW | Parallel canonical graph/state transport, hidden permanent alternative store; historic wire/fixture not canonical production target | Use existing sole PG typed owners; archive/import existing evidence and receipts; no new canonical JSON, SQLite, SLRW or independent graph store | GUARD G0/G1 |
| R22 | Architecture/planning and all runtime paths | Rediscovering invariant, privileging auxiliary lanes, adding threads/bigger timeouts or weakening acceptance instead of eliminating work; speculative schema and production Python semantics | Graph-first architecture, original Rust owners, proof leads dev leads run, no CI; phase gates below; no further parallelism until economy and dependency weld | GUARD all |

Full shorthand roots: numeric and source-report files above are under `crates/sl-pg-source-store/src/`; recursive mention/article/JMD modules are under `crates/sl-world-expansion-runtime/src/`; driver is the example named above. Verify actual functions and consumers against current branch before editing; this audit is pinned and not a substitute for exhaustive migration/SQL-trigger/EXPLAIN audit.

## 3. Phase and deliverables (ordered by dependency, no auxiliary programme)

| Phase | Concrete deliverables | Exit gate / evidence | Status |
|---|---|---|---|
| G0 — existing owner audit | D0.1 actual schema/migration, primary/foreign/unique keys and original inverse inventory across corpus/source/parser/PNF, algebra.relation, execution.dependency, legal_ir, semantic investigation, source routing and formal demand/receipt owners. D0.2 classify each edge (discovery/candidate/registered dependence/review/payment) and every consumer, positive/absence/discovery, scope and authority. D0.3 physical query-plan and examined-row evidence on current PG; decide reuse/extension of existing owners, no generic new graph. D0.4 map historical JSON/wire state and retention, no discarded refs. | Checked actual schema and live index/query plans, complete affected SQL consumer and trigger audit, documented key/inverse and owner mapping. | Partial source/doc audit only |
| G1 — transactional source delta | D1.1 original closed outward source/PNF delta into common typed indexed graph. D1.2 exact forward/transpose, immutable original refs, reverse registered dependencies, graph revision/CAS, durable dirty/work/checkpoint transaction or proven recovery handoff. D1.3 migrate v1/v2 source/route/provider/proof/hold/retry histories with exact original payloads; marker only after parity, no re-acquisition; retire JSON canonical runtime. D1.4 preserve original stage checkpoints and deduplicated source/products. | Native PG transaction, rollback/interruption/restart, duplicate/foreign/stale/conflicting keys, empty vs absent, revision edit/withdrawal, zero replay writes and original inverse parity; no whole graph rebuild. | OPEN |
| G2 — indexed acquisition and routing | D2.1 active-source search workset and durable continuation/subject/entity input outcomes, exact original provider pages. D2.2 bounded neighbour queries, exact residual anchor inverse, deterministic shortest paths and route selection. D2.3 changed alias/seed/depth propagation, mandatory breadth and failure/hold tracking. D2.4 indexed affected-consumer selection, reviewed join reuse and selective graph reads, no full ledger clone. | Compare existing route/reference constructors: shorter alias, equal-length tie, cycles, missing anchors, already read traversal, zero new provider calls on exact replay, all authorised breadth. Count examined nodes/edges/rows, not just returned rows. | OPEN |
| G3 — derived graph views | D3.1 source scope roots, exact feature supports and counts, transport retained moment coordinates and join entering columns. D3.2 on-demand MP score/export receiver with old full world export as differential comparator. D3.3 direct source report and numeric demand-only publication, original historical reopen and source/consumer inverse. D3.4 selective requested reports/UI, explicit full diagnostic/coverage audit. | Actual PG full-reference moment/feature/rank/empty/deleted-row parity; unchanged original report and nonvacuous historical/direct source-local incidence; no unrequested full score/export/prefix. | OPEN (set-wise writes/direct discovery source-written) |
| G4 — registered proof demand | D4.1 native typed dependency/demand producer, positive/negative/absence/discovery invalidation and durable work/currentness. D4.2 exact graph-indexed JMD source input, golden replay and independent receipt binding; preserve pinned 51-QID and original required coverage. D4.3 actual domain consumer envelope, retained transport and independent coverage/factorisation/nonempty live witness. D4.4 same-snapshot guarded licence, withdrawal/reopen, stale proof and retry handling; independent Agda/Lean evidence, no invented proof. | Candidate/held/conflict/unknown/authority-blocked preserved; foreign/ambiguous/stale/empty/unlicensed negative controls; original proof/referee and live dependency parity; kernel and native receipts separate. | OPEN (scheduler separated in source) |
| G5 — release | D5.1 compile locked native Rust, execute unit and PG integration tests locally; no CI. D5.2 original economy and source-report parity gates below. D5.3 graph locality and output-sensitive scaling across cold, replay, small edit, fresh same-domain source, actual global change. D5.4 actual GWB/GHWB multilingual and book coverage, retained 51-QID and all six native workloads, original independent proof/authority gates. | All original gates plus new structural locality controls, measured current-head receipts and separate actual global audit cost. No launch of large recursive campaign before G1–G3 locality and original economy gates; full acceptance also G4 and workload proof coverage. | OPEN |

G0 → G1 → G2/G3 → G4 (exact work/coverage dependencies) → G5. G5 test design precedes implementation, not deferred until release. Some proofs/reference comparators can be written before the implementation, but no speculative optimisation or alternative architecture in parallel. Retain historical prior milestones, not relabelled as acceptance.

## 4. Regression acceptance constitution

Original scripts (retain predicates; use actual same-head receipts, not substitute synthetic tests):
- `scripts/check_scale1_cold_source_baseline.sh`, `check_scale1_same_run_parser_relative.sh`: genuinely cold full original source, measured post-parser / parser <= 0.10. Foundation total-walltime milestone and later targets remain intact.
- `check_scale1_source_exact_replay_economy.sh` and book `check_scale1_exact_replay_economy.sh`: zero new parser jobs, candidate commits/reopen queries, review scans and unrelated downstream work as original predicates require.
- `check_scale1_small_edit_locality.sh`: exact changed region/product/review fibre and full reference equality.
- `check_scale1_same_domain_new_source.sh`: actual fresh same-domain document, product reuse and L2 scans bounded by new factors.
- `check_scale1_economy_closure.sh`, `check_scale1_production_scale_closure.sh`: original combined and scaling gates.
- `run_recursive_p0_acceptance.sh`: same-head receipts, nonzero historical/direct source-report discovery incidence parity, original gap-path and full-reference moment checks, golden audit and six workloads. Compare reference mode explicitly; do not weaken original acceptance because ordinary runtime avoids it.
- `check_recursive_jmd_scheduler_mock.sh`, Rust checkpoint migration tests: glue/source regression checks only; not Lean/PG/native acceptance.

New graph gate deliverables:
1. Per operation report actual examined source/graph/index/dependency rows, retained/new/changed/removed rows and products, number of DB statements/roundtrips, graph nodes/edges visited, dirty work and proof dispatch, bytes written/read (incl indexes/TOAST), peak memory, parser and post-parser elapsed, progress/rate/ETA from measured work. Distinguish network and optional full audit. No invented metrics.
2. Local arrival does not fetch full graph, ledger or MP inventory, serialize whole state, reconstruct old adjacency, re-evaluate unrelated consumers, run eager numeric prefix, golden proof or full global report. Positive test across increasing unrelated world sizes and no-change replay; no unregistered proof work. Index scans and full audit must be visible.
3. Original reference parity of all occurrence/role/source inverses, route witnesses, signed moment counts, positive/negative/absence dependencies, all affected and retained consumer outputs. Exact scope and policy. Full graph reference audit explicitly opt-in and separately timed.
4. Checkpoint/recovery: bounded 90-second invocations, transactional durable progress, kill/rollback/retry/lease tests, duplicate and stale inputs, foreign revision/consumer, corrupt or missing history, shorter alias, rank changes, absent vs empty, newly discovered dependency and proof withdrawal. No timeout increases or replay of already completed parser work as workaround.
5. Reference proof and actual execution distinct: source-written, static, mocked/reference, native Rust/PG, independent kernel and real operator corpus receipts separate. Preserve original authority and mandatory breadth; no semantic promotion from graph adjacency or MP.

## 5. Release holds, prior evidence and deliverable discipline

The reported GWB warm finalizer milestone (3,741 regions, 50,200 factors, zero writes/M12 regeneration) is a retained prior operator result, not cold or recursive acceptance. The later numeric-prefix run (~532/3,741 sentences, ~1–2h estimate and 2,220 pending routes) exposed the prerequisite regression. No re-run of the completed parser merely to measure the next cut.

PR #80 source changes already remove eager numeric publication, batch MP writes, split JMD scheduling and make v2 ledger records individually durable. They do not establish native compilation, DB parity or graph locality. Historical/static/mock evidence remains scoped to its actual head and test type; no inferred runtime success. JSON v2 is interim migration material, not release architecture. Local full diagnostic remains an explicit parity comparator, not a mandatory per-article production pipeline. Preserve all historical receipt bytes and original independently governed proof obligations. Do not merge unfinished runtime to main to publish this roadmap.

Definition of done per ledger row: exact code/transaction owner; source-written regression test and independent reference where applicable; actual local execution at pinned head; current native receipt and measured graph/economy parity; independent proof acceptance if claimed. Mark open/held with missing input and next concrete weld, not a new parallel programme. Keep roadmap, phase deliverables and regression IDs updated alongside every implementation PR. No CI, no new production Python semantics, no Cargo.lock churn or extra parallelism as substitute for locality.

**Next controlling implementation: G0 finish actual PG owner/key/index audit, then G1 transactional source-local graph delta using those owners.** All G1–G5 phases remain open.

### 2026-12-03 — G0/G1 graph kernel and native owner audit implementation

R09/R10/R08: GapWorldGraph::append_checked stages only incoming exact request-ref observations, rejects invalid/conflicting rows before mutation, updates endpoint postings and direct coordinate index, exact replay writes zero. BTreeSet adjacency preserves original (Node,request_ref) sorted BFS tie order. Existing from_associations remains independent cold reference; extended compatibility wrapper still clones when a caller explicitly requests a copy. Recursive direct/historical reentry and attach_mentions now share one source-local collector and one checked append after staged nominations; no full graph clone in those folds. Campaign clone, initial state.json/ledger restore, whole graph checkpoint, source-report/MP commit and file/PG atomicity remain open. R10 selection-only plan avoids full original association export and resolves anchors by exact key, while original plan still exports complete inverse for audit; per-anchor BFS and bind_original_event_dependencies consumer-wide scans remain open. R11 selection calls the non-exporting plan but still ranks whole pending route inventory. R09/R10/R08 remain PARTIAL, not PG acceptance.

D0.1/D0.3: original latent_world owner now exposes audit_latent_world_graph and a native audit_latent_world_graph example. Read-only repeatable-read transaction, actual installed catalog columns/PK/FK/unique/check constraints, indices and noninternal triggers for explicit original owner list, exact existing neighbour EXPLAIN (FORMAT JSON) and optional revision-sliced plan in API, no DDL, no credential output; missing required tables held. Plans are estimated, not EXPLAIN ANALYZE or measured examined rows. Existing algebra.relation/context reviewed writers and investigation obligation comparison FK are not interchangeable with raw candidate association; do not insert candidate edges into reviewed authority or fabricate a REL comparison. G0 physical/complete schema and consumer audit still held pending actual host receipt; G1 durable native candidate incidence owner/key/inverse/transaction choice remains open until actual catalog. No new database, table, JSON store or canonical migration in this cut.

Native source tests cover all 16 incoming subsets, reverse order, exact replay, 5 hop bounds, full-plan/reference parity, duplicate conflicts and invalid input atomicity. Not executed here: no local Rust toolchain or configured PostgreSQL. No CI, Cargo.lock, parser or production Python changes. Original release gates remain held; no large campaign restart. Next: actual installed catalog and exact graph-owner candidate/demand incidence mapping; transactional source delta with original inverse and durable work, then indexed state migration.

G0/G1 follow-through: selection now has its own RouteSelectionPlan type (no empty full-inventory field that could be mistaken for complete coverage). Exact event anchors use direct coordinate and parsed (source revision, relation) postings; singleton raw relation fallback, legacy JSON spellings, deterministic order, and malformed-event fail-closed behaviour retained. Consumer-wide formal input fetch and residual matching, per-anchor traversal and durable PG incidence remain open. Added source regression for exact/raw/multisource/foreign/malformed anchors. No native execution here.

Executed local independent finite model: 16,384 prior/delta subset transitions on a four-node graph with a parallel edge, 327,680 bounded shortest-path comparisons against per-step full original edge scanning (four roots, hop bounds 0..4). All passed. Reproducible reference-only script `scripts/check_graph_append_reference.py`; no Rust/PG/host acceptance implied. Actual source-written code: [d32464ab](https://github.com/chboishabba/slr/commit/d32464ab7c962a9c22bb622c6729762e29f42bf2), [bf0d2661](https://github.com/chboishabba/slr/commit/bf0d26614194225faa61f1d32c98902473fef726). G0 remains partial; G1 durable transactional graph/source commit remains open. The existing JSON driver still restores and writes the full graph on process boundaries, so R09 end-to-end closure is not claimed. Native audit example uses only the existing configured DSN, and must be run against actual original node refs in the operator environment; no live schema, EXPLAIN or examined-row measurement was available here.

### 2026-12-03 — G1 original source transaction / sealed candidate incidence

Source-written implementation on PR #80: [f09fc54d](https://github.com/chboishabba/slr/commit/f09fc54dcc8aac8b22df444c3d82b7a88ae079bc), [13d87a2f](https://github.com/chboishabba/slr/commit/13d87a2f8635d62977ba7ceb747d0a87353b238b), [753fec95](https://github.com/chboishabba/slr/commit/753fec9539d11ada73b3173fb78055548d1be5cf), [f3781638](https://github.com/chboishabba/slr/commit/f37816387302a6a0b5f2bbefef49970c13cb9d46).
- G1 / R08–R10: extend the existing ingest source-report routing owner in the sole PostgreSQL spine. `source_report_candidate_delta.rs` defines candidate-only incidence keyed by consumer/request, both endpoint postings, source revision FK and parser/inventory/hash/route-scoped immutable sealed delta, exact membership and inverse indices. Explicit schema installer, no new per-source DDL for these tables. Do not confuse historical candidate observations with reviewed algebra relations or registered execution dependencies. Exact original association payload retained once per consumer/request for migration inverse; later original provider evidence-ref weld must avoid duplicated embedded payload. No parser-byte copy.
- `numeric_pnf_identity_audit.rs::query_native_source_report_with_moments_and_delta` uses the existing serializable original source/parser/PNF report and MP transaction. Guarded `SLR_NATIVE_GRAPH_DELTA=1` direct reentry uses `stage_source_report_reentry` + `GapWorldGraph::check_append` to validate incoming inverse before commit, rejects pending retrieval before commit and preserves workset invalidation. PG incidence, nominations, exact source receipt and seal commit together; only then mutate the local mirror. Existing historical and unset-guard paths remain compatible. Same-ref conflict rolls back; exact receipt replay reads only its own membership and inserts zero candidate rows. Original MP full-world diagnostic still runs; R03/R05 not closed.
- Bounded endpoint reader and `reopen_native_source_candidate_delta` recover exact sealed source-local inverse by consumer/delta digest, without full graph read; no arbitrary latest selection. These readers are not yet wired to persistent route selection. A durable source delta is not a campaign CAS head or proof-demand payment. If local mirror advancement fails, the committed source receipt remains recoverable; full campaign recovery from loss of local inputs, prior v1/v2 migration, currentness and registered dependency/work CAS remain open. R06/R08/R09/R10/R12/R13/R15/R16/R17 not closed. No production activation or large campaign restart until G0/G1 and original economy gates pass.
- Native source tests written for request conflict, promotion refusal, foreign endpoint, replay and an explicit ignored live-PG rollback test requiring installed schema and existing source revision. No Rust toolchain, configured PG or executed native tests here. G0 live installed schema and EXPLAIN, including actual examined rows, remain held. G1 schema is a source-written proposed owner extension pending host acceptance; no claim of actual installed schema, checkpoint migration or proof closure. No CI or Cargo.lock change.
- Next: bind existing durable campaign scope/head and source receipt to CAS + registered reverse dependency dirty-work updates and historical ledger migration; add persistent bounded traversal on one snapshot; remove full MP inventory from ordinary arrival before production release. Keep the original candidate/authority boundaries and measured gates.

### 2026-12-03 — G1 source-publication CAS / G2 scoped readback

Source-written PR #80: [f4a83b10](https://github.com/chboishabba/slr/commit/f4a83b109f3bdb7abd37b9de854a960bbd86d271), [25125b62](https://github.com/chboishabba/slr/commit/25125b62e19eb27e3c34edadcfdad2f5a9e8e4ca), [5bdfcbdb](https://github.com/chboishabba/slr/commit/5bdfcbdbada499481920a07a0f7578ec24d2c7c7).
- D1.2 / R08: existing source-report candidate delta owner gains campaign-scoped head, immutable source-publication step and route nomination witnesses. Explicit genesis pin (empty publication chain, NOT migrated legacy state); source delta, operation/predecessor/selection binding and nominations sealed in the original serializable transaction. Exact operation replay checked before CAS, even after later head; changed operation/stale predecessor rejected; head advance requires consecutive sealed delta, no late nomination insertion. Old operation receipt cannot advance stale local mirror.
- Original reviewed GWB hop commit and INV comparison FK are not repurposed as candidate authority. `reenter-cas PINNED_STEP_JSON --commit` explicitly pins consumer, campaign, operation, expected sequence/head, active route, original archived selection digest, source revision and parser. Existing route selection bytes rechecked, including alias route vs packet canonical manifestation distinction. Explicit original article link ordinal nominations now retained along with subject/mention nominations; old sealed delta histories remain immutable. Source publication does not yet own acquisition reservation, leases, outcomes, all historical work, or canonical campaign state. No silent latest-head lookup/rebase. Legacy path unchanged as interim. 
- D2.2 / R10: `read_native_candidate_campaign_neighbourhood` restricts endpoint lookups to one pinned committed campaign prefix, one repeatable-read snapshot and bounded waves/nodes/edges; explicit truncation and exact endpoint inverse. `reopen_native_candidate_campaign_step` checks operation identity, source delta seal and nomination inverse without replaying whole history. These are receiver APIs, not yet the default route selector. Actual index/EXPLAIN examined rows still unknown.
- Native source-written tests cover exact replay, later-head replay, stale/changed operation, late nomination refusal, transaction rollback and request validation; no native tests executed here. G0 actual catalog/plan audit held. G1/R06/R08/R09/R10/R11 remain partial/open; no historical v1/v2 migration, no registered dependency dispatch, no MP locality, no proof payment. Do not start large campaign or enable guarded cut as production. No Cargo.lock/CI/parser regeneration.
- Next controlling weld: exact original acquisition outcomes/leases and legacy artifact-key migration into this existing head/history scope, registered dependency producer and affected-work transaction (not graph adjacency), persistent selection on bounded graph receiver, then demand-only MP. Original G5 economy and coverage gates unchanged.

### 2026-12-03 — G1 fenced acquisition and historical import

Source-written PR #80: [8ab58a08](https://github.com/chboishabba/slr/commit/8ab58a084879346e67fa6cc77af1865b70ee1147), [5921b1fd](https://github.com/chboishabba/slr/commit/5921b1fde63daec18002ade92c1fc447ce3d0a0e), [336c4d82](https://github.com/chboishabba/slr/commit/336c4d82f1d4d8b6ee3774ca54e1d1723ec17769), [32828f07](https://github.com/chboishabba/slr/commit/32828f077bfa7e9dcee38303dac983d76ed92597), [fe6ab5c6](https://github.com/chboishabba/slr/commit/fe6ab5c61786fe2f0a9f7282184ba76a90ba1efa).
- D1.2/R08: `source_report_acquisition.rs` extends the existing source-report campaign scope; explicit pinned selection bytes/hash, predecessor, operation identity, lease/fence, typed original outcome, immutable result replay. One unfinished acquisition slot spans pending reservation AND successful acquired-but-unpublished outcome; failed result frees slot. Strict `reenter-cas` binds acquisition operation, route, original source ref, parser and selection, releases slot inside source CAS; compatibility CAS cannot bypass outstanding native work. Existing original ArticlePacket::reopen/Campaign::stage validate provider bytes before durable result commit. Exact committed outcome read-only recovery prevents reacquisition; expired/uncommitted provider I/O may repeat, no external exactly-once claim. Guarded driver `plan-pg` and `next-pg` keep original selector/legacy mirror; no default replacement or full native scheduling yet.
- D1.3/R06/R07: `source_report_campaign_import.rs` extends existing owner for *archival migration only*: scope/genesis/head/state hash pinned manifest, bounded <=64 records/64 MiB per import, immutable content-addressed bytes per consumer, exact key and byte readback, seal exact ordered metadata, selective sealed key recovery. Driver `legacy_import.rs` cold export splits original logical state into keyed records, validates original graph/packet inverse, handles v1 inline and partially migrated v2 ledger with conflict refusal, retains exact v2 keyed bytes and original files as chunked archival evidence. Original state/raw artifact bytes stay intact; oversized logical records or unsupported paths hold; explicit external spool; original state pin rechecked before seal. Sealed manifest is a snapshot, not adoption/currentness of potentially changed sidecars. No parser regeneration/provider I/O. No parallel live store or canonical graph created by archive. Explicit `pg-import-plan`, `pg-import-batch`, `pg-import-seal` guarded operations. Typed graph/current route/index migration from sealed records and activation parity still open; no archive read used to pay proof or activate legacy state.
- Source-written tests: selection scope/digest, manifest ordering, v1/v2 exact raw archive readback and partial-v1 conflict, ignored PG slot/fence/source CAS/rollback fixture. No Rust/PG execution here; actual installed schema and EXPLAIN remain held. G0 catalog includes newly proposed owner relations. Current old graph and ledger restoration, campaign clone/rank/depth, full MP and registered reverse dependency/wake dispatch still open. No production activation or large campaign restart. No CI, Cargo.lock or production Python semantics.
- Next controlling weld: typed adoption of sealed legacy graph/route/alias/outcome/registered dependency inventories with exact historical/current distinction; build indexed live route workset and depth propagation, replace guarded selector's global reconstruction, then graph-directed MP and proof demand. Keep original economy/coverage and all historical inverse/authority guards.

### Binding generic-only production rule (2026-12-03)

Nat, Woogaroo, GWB, Mabo, Digital-ESD, chat archives and other named workloads are **specimens, data manifests, thin adapters/wrappers and acceptance fixtures only**. No case-, person-, corpus-, property- or dataset-specific semantic, scheduling, proof, persistence, scoring or graph algorithm in a production owner. Provider-format decoding may retain intrinsic protocol vocabulary (e.g. Wikibase reference fields); case-specific policy and property/value requirements enter as declared typed data, never as a hidden branch in a generic reducer. Existing generic source/revision/span/PNF, typed Matter, signed evidence, reverse dependency, acquisition and formal demand owners must be audited and reused first. Any missing reusable algorithm belongs in that owner, with at least two independent workloads (including a synthetic relabelled/non-Nat/non-Woogaroo case), negative controls and original receipt/inverse parity; do not create another engine. Case wrappers select data, bind scope and delegate; they cannot pay evidence, assert authority or bypass a guard. Historical specialized arithmetic is test-only until its general operator and parity are established. This is a mandatory R15/R22 and G0–G5 release gate, not a new workstream.

Correction on #80: [cb71c6ea](https://github.com/chboishabba/slr/commit/cb71c6eab0f4d667f19286544c4c24e35064135c) moved Woogaroo case/closure reference into tests/support (29 retained tests), removed its public runtime exports, restricted historical Nat bundle planner to tests, and parameterized raw native receipt quantity requirement with a non-Nat control. Existing generic cone type exposed. Native tests not executed. Remaining generic signed/trialectic and indexed S29/typed Matter welds must be implemented against existing owners before production release; no special-case engine may return. Preserve all original graph locality and proof/payment gates.

### 2026-12-03 — G1 typed adoption / G2 bounded indexed selection

Source-written PR #80: [d1fd3c10](https://github.com/chboishabba/slr/commit/d1fd3c1004620049ccaddf742bef93e9942333f9), [9b268359](https://github.com/chboishabba/slr/commit/9b2683599e85ce406b0f4aba6eae69b6575b42b0).
- D1.3/R06/R09: `source_report_route_index.rs::adopt_native_candidate_campaign` adopts an exact sealed, quiescent genesis manifest (original state hash checked by driver). Historical associations are inserted/reopened in the existing candidate incidence table, with exact campaign baseline membership, not synthetic source receipts or a new graph. The existing bounded campaign neighbourhood includes both baseline and later sealed source steps. Cold adoption checks original route/packet-key/outcome/completion/origin inverse and shortest-depth recurrence; malformed event coordinate, active route, unfinished historical upgrade, foreign/non-genesis scope, conflicting incidence, >200000 cold records or transaction failure hold. Actual archive packet bodies previously checked at export; no new provider/parser work. No claim of complete typed migration for existing non-genesis publication chains or active states.
- D2.1/D2.3/R11: typed route, origin (parent revision key + exact witness), and minimum article alias depth indices derived from original state. Original attempt count/bounds; pending min-depth partial index. New acquisition outcome updates only affected route/alias cone, source CAS adds original local nominations and propagates strict decreases along parent postings, with cap and rollback. Route epoch pins selection independently of source head (including failed acquisitions). Exact origin inverse reopened and checked at reservation. Adopted scope requires strict native acquisition on source CAS. Seed additions/bounds changes and local compatibility paths still require native adoption weld; current fixed bounds/archived frontier are explicitly held on mismatch.
- D2.2/R10: `plan-indexed` bypasses load_state and uses bounded persistent minimum-depth workset, reverse target neighbourhood, existing original `Campaign::rank_candidates` / `GapWorldGraph::verify_gap_route`, exact origin reopen at pinned epoch/head; truncation holds, no arbitrary prefix selection. Every <=h anchor-to-target path lies in the target h-neighbourhood; zero-hop target existence uses one-hop neighbourhood while ranking at zero. Original malformed event refusal protected by checking all adopted and new event coordinates. Requires exact archived residual inventory; live registered frontier update not yet implemented, and consumer-wide original formal input read still needed. No proof/coverage payment, no claim of one transaction for separate workset/neighbour/selector calls; head/epoch checked at selection and reservation. Original selector remains reference. Ordinary next/reenter and compatibility next-pg still restore JSON and clone campaign; no production switch/retirement.
- Executed independent Python finite reference check, 81,920 target-neighbourhood shortest-path witness comparisons PASS over all subsets of six edges plus a parallel edge on four nodes, all nonempty target sets, all four anchors, hop bounds 0..4. Native source-written baseline depth mismatch test; Rust/PG not run here (toolchain/DSN absent). Physical query plans, actual examined rows and original performance acceptance remain outstanding. No CI, Cargo.lock or parser changes. No campaign restart.
- Next: complete typed native current route/outcome/packet and source-local provider record consumers, exact adopted-frontier registration/affected dependency work, support native seeds/bounds/active/non-genesis migration, prove and test differential actual selector and source updates, retire local runtime state; G3 MP locality and G4 proof dispatch still open. Original G0/G5 gates unchanged.


### 2026-12-03 — generic typed Matter and signed-evidence weld

- R15/R22, G0/G4: [3278302b](https://github.com/chboishabba/slr/commit/3278302bcbfd7123bb638aff8a7cc91e31533c88) restores the original typed legal controversy owner and existing reviewed-coordinate reader. Replace duplicate path-compiled domain with canonical sl-core type identity. Six candidate-only writes now use serializable transactions and exact precommit readback; immutable initial membership refuses extension on replay; same-owner response/residual/proof/reverse references and exact reviewed claim proposition/span/normative-order/direct Matter consumer checks. Explicit schema installation; do not activate on host until G0/G5. Candidate obligations cannot accept closed/discharge strings as payment. Scope aliases require reviewed transport, not guessed equality.
- Existing reviewed-evidence write path remains private: full draft replay comparison strengthened but historical review authorization binds observation rather than exact consumer/requirement/evidence role, and source check is still provider/legal-source-specific. Reconcile actual generic source-revision/span and review/payment owner before exposing production writes. Existing real-Matter orchestration, reviewed residual history, REL and workbench joins need same-snapshot currentness and typed admission audit; historical JSON investigation queue remains disconnected. Do not reinstate #59 packet store. Existing tests/examples requiring held exports remain outstanding; no full workspace compile claimed.
- R15/R22, G3/G4: [6774013c](https://github.com/chboishabba/slr/commit/6774013cf2c16659e842c857a84a956ab876e006) adds scope/proposition/predicate-parameterized signed candidate fibre to existing canonical_evidence owner, using the existing Trit and CenteredBigintFibre. Exact per-axis alignment/observation/revision/span/value/sign inverse, replay zero insertion, conflicting/foreign identity refusal, declared axis count/order, independent positive/negative support. Neither and Both retain distinct status while both coarse-project to zero; undeclared coordinate remains absent. Full chart is explicit bounded consumer projection, not source-arrival work or another store. Text and structured source controls written; Woogaroo test fixture delegates status/sign projection, other specialized trialectic arithmetic still reference-only. Registered dependency dispatch, reviewed source payment and generic full trialectic geometry remain held.
- Current graph-first concurrent source changes (d1fd3c10, 9b268359, 6fcd2c71) retained: quiescent genesis typed adoption, route/alias/origin indices, epoch-pinned bounded selection. Do not confuse guarded plan-indexed with native next/reentry or JSON retirement. Complete remaining native route/input/current-frontier, affected dependency and MP/proof welds under existing owner; original gates unchanged. No local Rust/PG execution, CI, Cargo.lock change, new PR or runtime merge to main.


### 2026-12-03 — recover the existing dependency-closure proof/runtime owner (R12/R13/R16/R17)

Golden source: [AffectedDependencyClosureExact](https://github.com/chboishabba/dashi_agda/blob/57e509d29202b85cbea10964911bd100fa818d81/DASHI/Core/AffectedDependencyClosureExact.agda) and [DependencyDerivedMinimalInvalidationBidiExact](https://github.com/chboishabba/dashi_agda/blob/57e509d29202b85cbea10964911bd100fa818d81/DASHI/Core/DependencyDerivedMinimalInvalidationBidiExact.agda). Existing minimality is relative to proof-bearing registered directed paths and declared axis ownership, NOT all possible semantic dependencies. Original [execution.dependency migration](https://github.com/chboishabba/SensibLaw/blob/f9c4670ef04b40e8153caa7dd00fa1eba7013ef4/database/postgres_migrations/006_generic_compiler_runtime.sql) has exact (dependent,prerequisite,operation,version) identity and prerequisite index. Reuse it; no parallel dependency graph.

- [c1ee55a6](https://github.com/chboishabba/slr/commit/c1ee55a60ef838baf16df630a48c92d2d6ed9aa3): existing SharedIncidence owner now exposes a bounded, witness-bearing generic directed closure; existing ProjectedEnvelope::affected delegates to it with its original source/projected/discovery postings and added/removed seeds. PG latent_world::inspect_registered_execution_closure reads only directed execution.dependency prerequisite postings in one read-only repeatable-read snapshot, retaining operation/version predecessor witnesses. Cap failure refuses a complete result, cycles terminate; no mixed candidate adjacency, new table or write. This diagnostic is not scoped live work, proof payment, or a complete dependency-registration certificate. Per-node query round trips and actual examined-row plans remain to be measured; batch frontier reads if required without changing witness parity.
- Source-written tests enumerate 256 directed edge subsets x 15 nonempty root sets, path witness validity and budget/provider refusal. Independently executed local Python finite model: 3840/3840 closure/path comparisons PASS; no Rust, PG or formal kernel execution. Existing envelope tests and actual DB parity outstanding.
- Exact next weld: audit original execution.dependency producers and current operation-version semantics; register authenticated consumer/query/policy/demand plus materialised axis ownership, positive/absence/discovery/definition coordinates and old/new topology delta, then invoke shared closure from the original source/review transaction, persist causal work using existing schedule/demand owners (not an adjacency-derived queue), fence successor evaluation and guard retained transport/currentness. Compare against full original recomputation including deletions, changed dependencies, cycles, scope/operation mismatches, missing registrations and stale proof withdrawal. Existing shared_world::coordinate_paid_for_consumer currently checks witness presence rather than current slice identity; repair slice versioning and historical witness currentness before enabling reuse. R12/R13/R16/R17 remain partial/open; no runtime activation. No CI, Cargo.lock, new production Python semantics, campaign restart or unfinished runtime merge.

### 2026-12-03 — Native indexed lifecycle, exact provider readsets, deferred MP and scoped formal routing

Source-written commits on PR #80: [1c02c3a6](https://github.com/chboishabba/slr/commit/1c02c3a64c25cac43b9ca4fee4eca0b104e0524f), [acc639ad](https://github.com/chboishabba/slr/commit/acc639ad4023450bc28804fa0045af1f14b8355d), [b95fbd34](https://github.com/chboishabba/slr/commit/b95fbd346a7a3975ba03ea16b9760be402cda0c8), [ad798daf](https://github.com/chboishabba/slr/commit/ad798daf545d52e8d9f8f8da7fa07999c9122069), [09187b57](https://github.com/chboishabba/slr/commit/09187b57fb65058366d9c682a8fe54e459b558e0), [8cde4f81](https://github.com/chboishabba/slr/commit/8cde4f81d833a7216bb732f9ba501d98b0e2d2e5), [d214a472](https://github.com/chboishabba/slr/commit/d214a4728027eff5cb1103440813c2b31017ad5d).
- R06/R08/R09/D1.2/D2.1: guarded `indexed_lifecycle.rs` dispatch before `load_state`: `next-indexed` consumes exact pinned selection and fenced native acquisition; original ArticlePacket::reopen still required. Existing native route outcome transaction checks retained alias packet text/link manifestation against one exact archived or previously acquired original packet before updating typed outcome. `prepare-indexed` reuses prepare_article_chart and original parser queue, given exact committed packet and supplied original HTML; `retrieve-indexed` acquires one original search continuation or eligible QID; `reenter-indexed` reopens exact native acquisition and calls pure shared collect_source_report_delta via original source transaction without Campaign clone or whole graph. Strict source CAS releases the acquired slot. Completed operation replay reads sealed step and source-delta receipts (not regeneration of a full original discovery report). No local campaign mutation on these commands. Old runner/default/compatibility paths still restore JSON; raw HTML, prepared receipt and archived selection/pin files still needed. No end-to-end native runner/acceptance yet.
- R07/D1.3/D2.1: `source_report_provider_records.rs` extends existing adopted manifest/payload owner, with typed search/entity-key current pointers and immutable version history. Reuse existing content-addressed raw bytes; exact continuation prefix and predecessor CAS under active acquisition/head lock, original typed MentionLedger search/continuation parser and RDF provider retained. Source local name demands and page-subject/checked search hits produce exact requested keys, batched metadata/byte lookups (<=10000 keys per kind, <=256 MiB payload per kind) with two selective reads per set; no global ledger restore. Original adopted records are fallback only when no current pointer; no provider I/O on readback. Each new source step checks current immutable digest pointers for its exact provider readset in the source CAS, seals original key-to-payload links, and reopens them with step identity. Prior v1/v2 archive remains intact. Late inserts after acquisition publication refused. Whole-source mention workset still re-derived on each explicit retrieve invocation; provider call leasing/retry, bounded stage checkpoints, durable rendering/prepare receipts and actual physical locality still need native acceptance/integration. No claim of exactly-once external calls. Native source-written exact provider key test; SQL and Rust not executed here.
- R02/R03/R05/D3.2/D3.3: `query_native_source_report_with_delta` is the discovery-only invocation of the same original source transaction; no MP owner read/write or score diagnostic. Deferred marker explicitly says moment checkpoint not advanced. `mp-indexed CONSUMER DELTA_REF --commit` invokes existing explicit MP materialize path against sealed original source/parser/hash/inventory; mismatch rolls back. Whole-campaign moment coverage never inferred from one source replay. Legacy moments/ref path unchanged. Existing full MP row inventory/score diagnostic still required by explicit old materialisation, and sufficient-statistics/local ranked panel maintenance and durable catchup coverage remain open. Guarded discovery refuses an explicit full-MP verification request rather than claiming it paid.
- R12/R16/R17/D4.1: `inspect_consumer_formal_route_demands` queries actual formal_bridge.demand/open original obligations by supplied exact residual/proposition pairs and uses load_open_demand_tx. Existing owner composite index and explicit installation for existing DB; no route/evidence/payment-pointer inventory reopened for ranking. Selector uses this narrow receiver, while consumer-wide protection and authenticated wake/licence owners remain untouched. This is not current registered dependency fanout, transactional dirty-work dispatch, absence/discovery invalidation, or independent golden closure; those remain open. Archived frontier changes still held. 
- Found and fixed malformed PL/pgSQL dollar delimiters in prior campaign head/nomination functions and formal-index installer plus new provider readset DDL. Static readback only; no Rust/Cargo/psql or configured PG here. Do not install/activate or run large campaign until live schema/compile/rollback/replay and original performance gates pass. No CI, Cargo.lock, parser regeneration or production Python changes. R06/R07/R08/R09/R10/R11 and R02/R03/R05/R17 remain partial; R12/R13/R16 and G4/G5 release open.
- Next controlling obligations: native seed/bounds and non-genesis/active adoption; remove remaining legacy runner dependence with original parsing/finalizer/receipt integration; persist exact retrieval work and progress with bounded selective readsets; existing registered reverse dependency and affected-work CAS weld (candidate adjacency is not semantic dependency); actual MP incremental sufficient statistics + explicit catchup inventory, then original same-source replay/small-edit/new-source/whole workload acceptance.


### 2026-12-03 — shared-world currentness, indexed MP transport, guarded native runner (R03/R05/R06–R08/R12/R13/R16/R17)

- [414858b7](https://github.com/chboishabba/slr/commit/414858b78b9445d23c0cb49651d7f016ae1cb46c): existing SharedWorld now checks current dependency slice and reviewed witness before reuse, refuses changed payload under the same slice identity and historical slice reactivation, retains superseded slice/join history and requires new review on a changed slice. In-memory source-written two-consumer regression. Public compatibility maps and old quotient receipt application are not authenticated durable currentness; no production proof payment or PG dependency dispatch follows from this.
- [a8cc11de](https://github.com/chboishabba/slr/commit/a8cc11de49ab0add597a5c5b6ff91856b4abad64), [c092ee91](https://github.com/chboishabba/slr/commit/c092ee916ac3e43901d5d1a4a93a8558a5ab71b8), [9fb600a3](https://github.com/chboishabba/slr/commit/9fb600a35b179e861f6568192d2778500ab2eae2): common inventory-free integer-panel transport now consumed by original in-memory IncrementalBinaryMoments and the concurrent indexed-v2 PostgreSQL MP writer. Exact signed retained-pair deltas use sparse row hits, entering pairs alone use set-wise exact posting intersections, with missing/duplicate pair refusal and checkpoint shape/bounds/rank validation. Existing v2 owner uses source-local rows, support postings, frequency buckets, top-32 rank and chained scope-root receipt; cold migration and explicit reference/score audit remain separate. New explicit mp-migrate-indexed, mp-panel-indexed and mp-audit-indexed interfaces are present; no inference of whole-campaign coverage from a single source materialisation. Independent finite reference executed locally: 26,244/26,244 old/new panels (81 two-row states x 81 x four caps), including empty/absent rows, signed removal/addition and rank changes, with 17,728 entering-pair reference intersections. This is not compiled Rust or PG acceptance. Actual migration, corruption/rollback/replay tests, physical locality, catchup coverage and explicit score demand economy remain held.
- [781b4144](https://github.com/chboishabba/slr/commit/781b414465f18d5fd57e632047e191d87a4f14b6), [99b33709](https://github.com/chboishabba/slr/commit/99b33709587bbb05f688f49d2056745ffb89c798): original run_recursive_article_native.sh now has guarded SLR_NATIVE_INDEXED_RUNNER=1 branch consuming exact SLR_INDEXED_PIN_JSON. Native render-indexed reopens acquired packet/published step, uses original rendering provider, checks candidate chart and archives render/operation/selection/digest; prepare-indexed retains parser identity, operation and render binding. Shared worker/finalizer retained; one bounded original retrieval attempt per invocation; reenter-indexed publishes only exhausted source-local discovery, with original transaction checks. Local files are operation caches, not canonical graph. Published operation replay returns exact step; no legacy load_state or eager MP on guarded branch. Explicit pin recovery, complete native scheduling/seed/bounds/adoption, durable render/prepare authority and progress/rate/ETA, provider leases and JMD input/receipt consumers remain open. Do not activate default or restart campaign before native acceptance.
- R12/R13/R16/R17: prior shared formal closure and directed execution.dependency reader retained. Still need verified producer-owned operation/version/scope registration including absence and discovery roots, same-transaction successor binding, exact indexed affected-work dispatch and retained receipt transport. Do not dispatch from unscoped artifact adjacency or claim payment. No duplicate scheduler. Existing G0/G5 requirements unchanged.
- Native Rust, Cargo and psql unavailable in this environment. No native compilation, SQL execution, live campaign, CI, Cargo.lock change, new production Python semantics, runtime merge or acceptance claim. Parallel MP development preserved; this cut reconciles shared arithmetic and guarded runner, not completion of all P0.

### 2026-12-03 — Indexed MP owner, registered source work and guarded runner

Source-written commits: [da3ab7c8](https://github.com/chboishabba/slr/commit/da3ab7c8c90d1f771a1d0cfbe51af4cbf0507160), [237b0d45](https://github.com/chboishabba/slr/commit/237b0d4518279a52f9b00b5defa6df0242425a05), [733cfcfc](https://github.com/chboishabba/slr/commit/733cfcfc09ec7355225a6b16fa5f858b64acc44e), [d0899ba9](https://github.com/chboishabba/slr/commit/d0899ba986d08e941f6b95a16dfec4aec65a60cc), [30a0429e](https://github.com/chboishabba/slr/commit/30a0429eeb42170f7bb8311f0da5c0cfbf1d8028).
- R03/R04/R05/G3: existing MP head/scope/row owner gains explicit indexed-v2 mode, cold migration checks full original panel/row digest, exact per-scope row hashes, transpose postings, support counts, support-frequency histogram (zero bucket counts distinct positive features), indexed top-32 non-universal selection. Legacy full writer refuses migrated scope. Source update opens only affected source rows, checks old scope hash, applies signed changes to same rows/postings/supports/histogram; retained pair uses shared core transport_binary_pair; only entering selected pairs use posting joins. No owner-order/score export or whole-world row read on panel update. Exact unchanged replay returns before writes. Indexed head rows_sha256 now a versioned transition-chain root, NOT the old global row digest; explicit audit validates original rows, panel, transpose, counts, histogram and scope hashes, not the entire historical transition chain. Migration and explicit audit remain cold full-world operations. No per-target selective score receiver or campaign MP coverage inventory yet. Actual examined rows and native parity remain unmeasured. Independent local finite model scripts/check_indexed_mp_reference.py: 26,244/26,244 signed support/frequency/pair transitions across 81 old x 81 new states and four caps; absent/empty rows, changes of eligibility, ties and new columns. This is not Rust/PG acceptance.
- R12/R16/R17/G4: strict source publication now nominates registered same-consumer open formal demands by exact source_revision_refs using original load_open_demand_tx and GIN source-revision index; immutable operation/demand work rows sealed in same source CAS before acquisition release. Existing formal owner absent -> explicit held receipt; compatibility steps not dispatch. Nomination requires live revalidation via existing proof consumer; candidate adjacency is never dependency authority. Positive source-publication notification only, not cross-consumer reviewed transport, revision replacement, absence/discovery invalidation or authenticated wake/coverage payment. No claim of complete reverse dependency dispatch or scheduler consumption.
- R06/R08/R11/G1/G2: monotone native seed and bounds extension under head lock and expected route epoch, no change while acquisition unfinished, shorter seed aliases use existing affected cone propagation. Guarded scripts/run_recursive_article_indexed.sh retains original parser worker/finalizer and nonpromotion gates; native selection/acquisition/render/prepare/retrieval/reentry, 90s phase bounds, original artifact receipts, no load_state or legacy ledger mutation. Pending operation can be recovered from PG exact original selection bytes if local pointer lost; local pins/render/prepared/final receipt files are evidence/checkpoints, not graph authority. Existing production runner and acceptance remain unchanged. Split render archive interrupted writes hold explicitly; retrieval still re-derives source demands and currently tries source reentry before one retrieval unit. JMD independent input/replay/coverage and formal dispatcher not integrated; stop is acquisition-only, not proof closure. Native runner has not been executed.
- Remaining P0: live PG schema/EXPLAIN, Rust compile and rollback/replay tests; complete typed adoption for active/non-genesis history; source-local durable workset and progress/rate/ETA; exact registered revision/dependency/absence/discovery and reviewed joins, live frontier and JMD coverage scheduler; selective MP scoring and exact catchup coverage; original G5 cold/post-parser/replay/small-edit/new-source and workload gates. No production activation, large campaign, CI or Cargo.lock changes. Local environment lacks Rust/Cargo/psql/postgres and canonical DSN. 

- Final reconciliation readback: indexed MP uses the common `sl-core::shared_incidence::transport_binary_panel` operator, which subsumes retained pair transport; its set-wise posting receiver checks all requested entering-pair coordinates exactly once. The original `transport_binary_pair` remains a shared primitive. All prior acceptance holds remain unchanged.


### 2026-12-03 — durable source retrieval and authenticated registered-work handoff (R07/R12/R13/R16/R17)

- [0742b51b](https://github.com/chboishabba/slr/commit/0742b51b658835b2f8c01de362838a6c34d5fa6f), [591a8d6d](https://github.com/chboishabba/slr/commit/591a8d6d02c5c095656ae35676471ed8d2c77c5a): existing provider-record owner now includes derived operation-local workset/header and pending key index. Bind source revision, parser run, render hash and language to the original acquisition. Enumerate original source search demands and page subject once; advance a single pending key, validated terminal search expansion and exact immutable provider payload pointer. Pending continuations preserve the existing checked prefix; committed terminal outcome is reusable if interrupted before workset advance. Original provider CAS remains independent; workset advancement checks the current durable pointer under the same campaign head lock. Per-kind key caps 10000, total 20000; source-local final original report and same-transaction readset parity required. Missing requested workset, incomplete or foreign binding/readset holds publication. The workset is a derived scheduling projection, not another evidence store. Durable completed/known total keys and elapsed-wall-time throughput/ETA of known keys (not provider attempts or final unknown total); total may grow. Provider network leasing, large-workset/byte budgets and measured query locality still open; no exactly-once external execution claim.
- Reconciled concurrent runner: removed unreachable duplicate render-indexed arm and retained operation/render/prepare digest checks. The canonical indexed runner checks authoritative published step before local receipts, validates cached parser identity/finalizer coordinates, advances retrieval before reentry; no repeated full source-report trial before each provider attempt. Existing legacy default remains held. Prior raw render caches without the required bound receipt may require explicit recovery; original data not discarded. Existing seed/bounds and PG pin recovery retained. Original independent final source producer remains authoritative.
- [7ea72c5c](https://github.com/chboishabba/slr/commit/7ea72c5c137c800084af777d568a91579ea5a570): explicit record_native_registered_source_work_wake reopens sealed source-step/acquisition inverse and immutable nomination by exact work_ref in one serializable transaction. Reuses existing authenticated formal evidence, open demand, guarded licence/projection and wake-history owner. Checks consumer, demand, obligation, PNF revision, residual, proposition, statement digest, complete source and dependent refs before writes; retains nomination in causal wake record. Requires independently issued evidence and locator; no invented proof or consumer coverage. Source-written foreign-demand controls on two consumers. This is positive source-work handoff, not automatic dispatch or general revision invalidation. No new scheduler.
- [2435fb3f](https://github.com/chboishabba/slr/commit/2435fb3f56b63bafeed6263921426fafde672ef2): independent finite retrieval reference model executed locally: 65536/65536 cases (two searches x two page hit subsets over three entities, eight subject seeds, normal/interrupted terminal commit), exact terminal key set and no duplicate model provider call after committed result. This is reference model evidence only, not Rust/SQL/provider acceptance. Native compiler and PG unavailable; schema migrations and runtime not activated.
- Remaining: general producer-owned revision replacement/withdrawal, absence/discovery and changed dependency registration; actual affected-work scheduling and successor evaluation/currentness; JMD original input/replay/coverage integration; selective MP score/catchup receipt coverage; complete active/non-genesis adoption; audit remaining donors and native build/rollback/replay/economy gates. No default runner activation, CI, Cargo.lock, new production Python semantics or runtime merge. Preserve generic-only rule and original post-parser economy.


### 2026-12-03 — signed dependency-definition closure and revision currentness (R12/R13/R16/R17)

- [0f6857f1](https://github.com/chboishabba/slr/commit/0f6857f1f5c36d3f933d732473c735feb47afe87): existing legal_world::affected_proof_cone delegates to SharedIncidence directed closure. Existing ProjectedEnvelope::update_registered consumes exact old/new dependency row inverses (including absent vs present-empty), seeds every changed owner, validates successor dependency rows before committing, and keeps untouched original receipts. Native identity recomposition now uses this strict entry. The legacy update API remains a compatibility path. No new semantic engine. Producer completeness and original successor-evaluator authority remain explicit premises.
- Let D0,D1 be directed prerequisite->dependent relations and S include every owner whose incoming dependency row or membership changes, plus changed input coordinates. Reach(D0,S)=Reach(D0 union D1,S): any newly added edge has its target in S, so the old closure is already closed under new edges; the reverse inclusion follows from D0 subset of the union. This is a finite consequence of the existing AffectedDependencyClosureExact/DependencyDerivedMinimalInvalidationBidiExact route; it does not prove that a real producer registered every dependency. [45f4265a](https://github.com/chboishabba/slr/commit/45f4265a526bcce58e283d98faaf280f0b2a3e53): source-written exhaustive Rust old-vs-union regression. Independent finite model executed in local tool runtime: 32768/32768 graph-pair/root-set cases PASS (64 old x 64 new x 8 root sets over three vertices). Not native or formal-kernel acceptance.
- [698a8698](https://github.com/chboishabba/slr/commit/698a8698d6556153c1e103edd47fdbf117d0458a): query revision impact recognizes old and newly arriving revisions, explicit source refs, transitive registered dependencies, and observed original node provenance. Exact relevant signed changes bind the held candidate projection digest even if old visible nodes are unchanged; mixed unrelated changes do not contaminate that digest. Withdrawn provenance clears revision/span/manifestation refs conservatively because the legacy projection lacks paired inverse. Both revision-only and world-query paths filter stale formal witnesses by exact successor projection, refuse omitted required demand axes/semantic refs, and clear unscoped prior coverage on relevant source revision; temporal/jurisdiction changes retire corresponding paid and closed-unresolved axes. This conservative legacy coverage invalidation is not yet minimal per-axis receipt transport. New arrival, omitted-slice withdrawal, unrelated mixed batch and topology mismatch controls source-written. Existing graph-wide revision bridge and all callers still need parity audit.
- Remaining P0-A: bind this exact signed delta to actual producer-owned source selection/review/withdrawal and old/new snapshot coordinates, register stable absence/discovery and operation-version dependencies and axis ownership, execute same-transaction registered closure and existing durable demand/work dispatch. A historical source ingestion alone does not supersede another revision; do not infer revision replacement from article revision order or candidate adjacency. Existing positive work handoff requires independently authenticated locator/evidence and is not automatic consumer execution. Persistent retained-result transport and complete scheduling remain open. Cold reference query revision compiler still scans its supplied graph/dependencies; not a measured hot path. P0-B JMD, selective MP scoring/catchup, active/non-genesis adoption and remaining donors open. G5 exact-head native compilation, formal kernel and PostgreSQL acceptance still unpaid; no Rust/Cargo/psql/Agda/Lean binaries available here. No CI, default activation, Cargo.lock, production Python, runtime merge or campaign restart.


### 2026-12-03 — consolidation, consistency, performance and storage re-audit (G0/G5, R19–R22)

Pinned audit: #80 c4f49be23d61b1295acc348e5cef30f19fcd5695, #79 9b9f07f80108ae46e88ce0373b01b22739f17428, main 6c409a9e17965b20de10947086503700352c11d2. Open PRs 21 of original 52; 31 closed. Exact #1/#5/#12/#36/#72/#76/#79 ancestry verified on #80; remaining 13 donors not declared complete. GitHub #80 draft/not mergeable metadata; #79 draft/mergeable. #80 behind main 16 commits, ahead 597; reverse compare lists only docs/ROADMAP.md and this ledger on main side. Canonical ledger byte-identical but ROADMAP.md lacked main's donor reconciliation entries on #80. Reconcile actual ancestry main -> #79 -> #80 without merging runtime into main; preserve branch-local active sprint pointer.

Actual non-truncated Git tree tracked-file bytes (not packed Git, disk or DB allocation): main 782 files / 67,055,217 bytes; #79 793 / 67,324,379; #80 1,247 / 178,800,059. #80 distinct blob bytes 170,200,403; six repeated path instances 8,599,656 bytes (Git shares those blobs already). #80 artifacts 139,619,164; fixtures 21,227,403; crates 9,248,346 bytes. Largest tracked book manifest index 55,719,944 bytes. Preserve original artifacts and references; distinguish export amplification and duplicate checkout from semantic compression and physical DB size. Book window export receipt records 106 capsules / 6,730 selected regions / 330,658,352 capsule bytes, single read-only transaction, global MP/coverage not paid; summed export bytes are not database storage. No deletion or history rewrite.

Retained multilingual GWB actual native source compile receipts under artifacts/gwb/multiview-native/acquired/{en,es,simple}-native-receipt.json all have runtime_head=null and post_spacy_target_met=false. Parser process / full post-parser (seconds): en 25.95654 / 135.12038 (5.20564x); es 16.11972 / 58.58516 (3.63438x); simple 8.66723 / 47.46268 (5.47611x). Original <=0.10 ratio remains binding; historical measurements exceed allowed budget 52.06x, 36.34x, 54.76x respectively. L2 55.47/20.28/19.47 s, parser persistence 50.03/23.73/14.70 s; prioritize these original owners plus candidate persistence and auto-event before thread tuning. Historical certified GWB v0.1 timing vector in sl-core/runtime_metrics.rs (head 60777f63) total pipeline/parser occupancy 136.05845/127.91941 s (~1.064x); different boundary, not comparable to post-parser/actual parser process ratio or proof of current acceptance. Retain warm 3741-region/50200-factor zero-write prior milestone separately.

[52e6e3b9](https://github.com/chboishabba/slr/commit/52e6e3b9fc8fcb1079f74af66de214ea7431a714): extend original native_lexical_storage_audit read-only owner from 19 to 53 explicit physical relation names, including graph/route/workset/provider/history/import bytes/MP/formal owners, missing names explicit, total/table incl TOAST/main fork/index/TOAST subset, allocation split check. Selected database-wide allocations, not per-source physical attribution, entire DB size, bloat, WAL or write amplification; no partition descendant enumeration, no physical budget paid. Existing lexical dictionary and shared product audit remains; no source literal/parser artifact inverse deletion authority. Native PG execution outstanding. Need actual before/after relation/index/TOAST/WAL/read/write/peak memory/roundtrip metrics on same-head cold, replay, edit, same-domain and increasing unrelated-world sizes; include explicit audit separately. No guessed compression factor.

Release runner audit: run_recursive_p0_acceptance.sh still invokes legacy run_recursive_article_native.sh and run_recursive_jmd_native.sh, legacy report/gap-audit and articles/discovery-reentry.json full reference predicate. Guarded indexed lifecycle is not yet accepted by that runner. Same-head original cold/replay/edit/domain receipt gates retained; no weakening. Need indexed acceptance receiver with authoritative PG step/readset/moment/JMD/coverage parity and independently measured ordinary path, not a green legacy run as evidence of indexed economy. Current native performance/storage acceptance OPEN. No CI, large campaign restart, data deletion, Cargo.lock or runtime merge to main. No exact-head native execution in this audit.


### 2026-12-03 — binding default economy telemetry and PostgreSQL optimisation (R12/R16/R17/R19/R20/R22, C01, G0–G5)

Scope clarification: storage means the actual PostgreSQL physical and logical corpus economy first, not binary/repository size. Git/export figures above remain secondary historical observations. Reuse original native corpus-storage-budget and lexical storage audit, parser payload-owner binding/effective views, annotation symbol/residual codec and existing numeric PNF dictionary. The below-source-corpus physical budget remains an empirical goal: compare full retained canonical/producing source bytes against physical tables including TOAST and indexes, separately account raw archives, external copies, WAL and derived exports. Do not substitute a UTF-8 dictionary estimate, Git blob size or a synthetic compression factor for actual PG allocation. Reused roots and aliases must preserve exact original occurrence/annotation/provenance inverses. Parser annotation layout remains opt-in pending all raw-SQL readers (including #77), mixed-layout migration and native acceptance; no deletion/rewriting historical rows.

[4d975e64](https://github.com/chboishabba/slr/commit/4d975e6471e2cd36983993574ab1b97afe5f956b), [9dbd332d](https://github.com/chboishabba/slr/commit/9dbd332d92825f2777ccd51d711601a16fd97402): performance and physical economy observations are **default, like progress**, not a separate benchmark-only programme. Existing runtime_metrics owner emits monotonic operation elapsed time and outcome on stderr for native recursive and parser/finalizer entry points; indexed runner retains filtered operational lines in indexed-runtime-metrics.log, stdout/semantic receipts unchanged, terminal exit preserved. Existing worker and finalizer stage counters emitted (parser process/persist, M12, candidate writes/reopens/reuse, L2 scanned factors, review, auto-event). Source-report original transaction measures connect/begin, source projection, MP, stage/publish and commit; backend-local pg_stat_xact_user_tables sample inside savepoint, reports relation scan/tuple activity, not EXPLAIN examined rows or committed mutation counts. Sampling failures held unknown, no fabricated zero. Reuse actual corpus allocation receiver for bounded metadata-only before/after write-stage observations (parser worker/finalizer/prepare, selected native prepare/reenter/panel/migration/adoption/bounds/seed): native schemas, ordinary relation/partition leaf OID inventory, 2048 relation cap, short observation-connection timeouts, signed main heap/index/table/TOAST subset/total changes, concurrent/nonexclusive attribution explicit, separately measured sampling cost. No logical payload/dictionary scan in default samples; explicit full budget and physical query-plan reference audits separate. SLR_METRICS=0 is overhead-control only; default on. No source/graph receipt identity changes, build identity not fabricated from checkout. Existing progress/rate/ETA unchanged. Restored prepared cache parser/operation/render binding guard and removed duplicate render dispatch pattern. Executed isolated Bash mock of call() telemetry wrapper: stdout, exit status, opt-out, PG capture and diagnostic filtering PASS; Rust/SQL not executed. Physical before/after growth may include other workers; no exclusive marginal savings, WAL, peak RSS or full-corpus physical budget paid. Need isolated actual measured comparisons (telemetry on/off), statement/roundtrip/buffer/WAL and peak RSS metrics, exact-head stage/operation binding across restarts and actual corpus benchmark gates. No new production Python semantics.

[3f6016e2](https://github.com/chboishabba/slr/commit/3f6016e2868beecd8b8f9b6fac673d0dc1d42301): actual PG hot-path economy cut in existing formal_bridge owner: common row decoder; bounded ordered exact open-demand batch receiver uses one SQL statement over requested IDs with original open obligation and factor revision existence plus unchanged Rust demand validation. Source-publication positive registered work and indexed routing demand checks consume it. Replaces prior three SELECT statements per demand with one for nonempty batch (not wall-time claim); original selection and writes additional. Duplicate/missing/foreign IDs and closed/missing inputs fail closed. Source-written ignored local PG single/batch parity test, no native execution. Positive source-work nomination and independent authenticated wake remain the only paid implementation boundaries; not automatic general revision invalidation.

Current controlling goals, in parallel only where independent: A persistent producer-owned signed source/review revision/absence/discovery change -> scoped existing registered dependency closure -> durable affected demand/work -> successor evaluation and per-axis retained receipts; B complete native lifecycle incl historical adoption, JMD, MP catchup/score, review and remaining donor reconciliation; C recover parser persistence/L2/candidate and auto-event economy with default stage observations and original exact cold/replay/edit/domain gates; D PG physical optimization and below-source-corpus budget with exact inverse and all storage consumers (no activation/deletion without actual measured parity); E indexed acceptance runner using authoritative PG readsets/steps/MP/JMD proof and independent source workloads. Preserve original 10% full post-parser/actual parser-process target; historical 5.20564/3.63438/5.47611x remain failures, runtime_head null; no improved ratio until measured. Separate source-written, static/mock, native PG, formal-kernel and production acceptance. No CI, Cargo.lock, large campaign restart, runtime merge or native acceptance claim.


## Shared proof-bearing JMD importer — 2026-12-04

Original JMD importer and property semantics retained. DASHI Lean #125
a475ce57cab069f624d07d9f6cf4ef07bfd71d2b factors the original property constructor through an explicit
imported PKB and QID guard, with definitional equality and source-bound
transport back to the original RecordedItemPremise and RecordedQualifiedYearPremise.
The latter retains an original matching statement and the exact property witness.
SLR accepts the historical pin and this reviewed source pin; at the latter,
the existing entity batch emits one candidate module with one original JSON
literal, one named imported KB, one revision check, one property-check theorem
per distinct property/target and one named original proposition theorem per
distinct digest. Individual registered work receipts retain distinct theorem
names, source digest and demand coordinates. v2 is a candidate format only;
no independent verifier or receipt issuer is implied. A failing theorem may
hold the whole module; targeted single candidates remain available. Single
candidate validation still generates transient source per premise; no claim
of actual Lean reduction sharing or runtime improvement.

Next closed-loop cut: reuse the original dependency-derived minimal invalidation
and Pareto truth-maintenance owners; bind exact source/negative/discovery/coverage/
formal and authority readsets to compatible execution products, then integrate
the existing durable queue and independent referee. Historical mathematical
validity is not current consumer applicability; no cross-consumer access
relaxation. Require a two-consumer one-entity successor specimen with distinct
admissions, selective reopening and zero-work exact replay, then Vesper/legal
generality and the six original acceptance workloads. Existing storage targets
remain binding. Source-written only; no Rust/Lean/PG execution or CI.


## JMD preparation dependency currentness — 2026-12-04

Continue the existing native SLR tranche, not Vesper runtime acquisition. The original candidate owner now derives an explicit mathematical-candidate product identity from exact input bytes, source revision, pinned proof owner, emitted module, canonical statement digest and theorem name. Distinct theorem identities survive one shared module. Consumer/work/route and preparation origin do not enter that mathematical identity. This is a candidate identity, NOT an executable reuse key, cross-consumer access grant or admission.

The single inverse retains and rechecks the entire matching-job discovery projection (including absent/unready reports), checks selected report identity and provider pin, and compares presence/absence of the registered preimage (compatibility hydration expects presence). The bounded entity batch reopens each distinct preimage once after preparation, rejects changed positive or negative observations, and rechecks both present and absent report observations where report discovery was attempted. Targeted generation still does not depend on an unused report. Additional lookup count is reported separately. Existing exact plan/nomination and byte owners reused; no schema/lockfile changes. Manifest additions are additive, consumers must not confuse new metadata with kernel receipts. Existing candidate manifests produced before this cut remain historical, not currentness evidence.

Two source-written regression tests exercise discovery absence versus unrelated changes and mathematical identity versus consumer/statement coordinates. No Rust, Lean, PG or CI execution here. Rechecks span separate database snapshots: this is optimistic preparation revalidation, not a transactionally complete dependency observation or durable invalidation. Need batch preimage recheck SQL economy and atomic observation/publication guard, complete execution-level positive/negative/discovery/coverage/toolchain/authority readsets, actual shared execution and independent referee, signed successor durable affected queue and zero-work replay. Vesper remains a separate future provider, not a blocker for these existing JMD/SLR cuts.


## 2026-12-04 — coherent preparation snapshots and execution square

The existing indexed JMD batch now captures registered nominations, exact source pin and bytes, positive/negative proposition preimages and optionally observed report in one bounded repeatable-read transaction. The original open-demand batch receiver and byte store supply set-oriented preimage reads (two SELECTs for nonempty requests, deduplicated payload digests). Oversize is held rather than silently treated as absence. Source generation occurs outside the snapshot, then the same selected projection is reopened in a second coherent snapshot. Unrelated nominations and reports not used by targeted preparation are excluded. The former per-demand connections and optimistic per-field observations are removed for this batch path. No long transaction spans the producer. Single-demand inverse retains its earlier multi-snapshot boundary.

The whole lifecycle target is Update_delta(Eval(W)) observationally equivalent to Eval(W+delta), with exact retained obligations, authority and residuals, not identical schedules. Existing Agda DependencyDerivedMinimalInvalidationBidiExact derives axes from proof-bearing affected paths; DependencyDerivedRecursiveParetoTruthMaintenanceBidiExact compiles the diagnostic-only fixture, not an arbitrary universal execution theorem. Reuse them as the specification of least affected closure and preservation of surviving axes, with explicit completeness and policy equivalence obligations. The current snapshot equality is a sufficient preparation guard only; it does not prove the commuting square or make filesystem publication atomic with admission. Existing serializable authenticated referee payment/wake owner retained; no producer may self-certify.

Next: source-factored declaration dependency closure (exact artifact identity retained; independent checked declaration identity must include elaborated type/value, imports, axioms/toolchain); actual bounded external kernel execution and independent receipt issuer; immutable historical results versus current applications; durable signed affected queue and crash-safe admission. Avoid equating missing cache with mathematical absence, or factoring source text with checked computation. Two-consumer successor specimen expanded to additional declaration, independent failure, negative discovery, crash and denied referee. Vesper remains downstream. No new schemas or dependencies, Rust/Lean/PG acceptance or CI. Snapshot readback currently repeats source/report bytes; measure and optimize with exact immutable digest projections after proving parity. No end-to-end 90s guarantee yet (existing statement timeout per statement).


## 2026-12-04 — source declaration factorization within existing producer

The original shared emitter now has one base-body and one property/premise declaration-body constructor. The historical v2 whole-module path remains. Opt-in native jmd-compile-indexed-factored-batch uses the same registered preparation and snapshot but publishes v3 content-named Lean modules: base (original JSON, shared KB, revision proof), one property module per property/target, and one theorem module per canonical premise. Each imports its exact parent source digest via the module name. The manifest retains the exact DAG, topological order, leaf theorem identity and independent admission flags. Adding another theorem leaves existing source units unchanged; a distinct property cannot cause an unrelated theorem module's source identity to change. Original owner pin participates in base source identity. One exact entity closure per environment, since the original namespace is retained; no arbitrary cross-entity import union. The old v2 artifact remains distinct and valid as a candidate.

This is source-unit factorization, not an assertion of checked declaration identity or .olean portability. Kernel execution, trusted transitive import/toolchain identity, independent axiom and elaborated type/value extraction, and immutable checked-product storage remain gates. A failed property can only block leaves that require it in this DAG; actual independent execution/failure recovery is not yet wired. Filesystem batch publication remains per batch directory (source units stable but physical deduplication across directories unpaid). Added source-written expansion and snapshot comparison regressions. No CI, no Rust/Lean/PG run. Existing storage and wall-clock acceptance unchanged.


## 2026-12-04 — bounded factored candidate execution receiver

The existing native indexed runner now accepts jmd-execute-indexed-factored-batch CONSUMER CAMPAIGN OPERATION QID REV GOLDEN_HEAD GOLDEN_ROOT WORK_REF... --commit. It generates and publishes the same exact registered v3 batch, checks its source DAG, uses a fresh attempt directory and the pinned original Lean checkout, resolves Lake's search path and invokes Lean in topological order outside PG transactions. One process per source unit within one shared elapsed-time budget (68 seconds from initial checkout check, final checkout check additional; preparation, filesystem and DB calls not guaranteed within a total 90 seconds). Record source identity, parent identities, exit/elapsed, log digest and bounded .olean digest for successful candidate units. A failed dependency holds its descendants; independent branches remain eligible within the remaining budget. Each unit receipt written before advancing. No arbitrary externally supplied executable bundle, no cross-attempt .olean reuse, no self-issued referee or formal payment. A successful Lean process is explicitly a candidate; exact environment identity, independent type/value/axiom audit, authenticated admission/currentness, resource limits beyond subprocess clock and log/olean post-check, restart-safe reuse and PG durability remain unpaid. Existing extract_jmd_lean_declarations.py on Lean #125 is the recovered observation-only donor (#check/#print axioms; not proof transport); next lift actual elaborated environment and dependency closure, not pretty-printed strings alone. No Rust compilation, Lean run, PG run, or CI performed.


## Post-execution preparation currentness

Source-written only. The coherent preparation snapshot now emits a versioned
digest of the exact selected work, provider, input, positive/negative
preimages and observed report (including exit status). Unused reports and
unrelated nominations remain outside the projection. After factored execution,
the same PG owner reopens that projection and records current/changed/unavailable
in a separate attempt receipt. This observes currentness at reopening, NOT
atomic currentness at admission, and does not invalidate a historical theorem.
No persistent affected closure, durable fair resume or cross-consumer access
grant is implied. Post-execution PG observation is not yet covered by the
end-to-end 90s bound. No new tables or dependencies; fixtures source-written,
not executed. Independent declaration observation and referee remain outstanding.
Vesper remains a separate original-prover acquisition and downstream producer.


## Candidate elaborated declaration observation

Source-written. The existing factored runner generates a separate Lean
observer per distinct registered premise leaf, adapting the original
GwbGoldenStatement environment extraction. The observer elaborates an
expected original typed proposition ascription and extracts the imported
theorem's name, universe parameters and type expression representation.
The native receiver requires one correctly named structured observation,
retains its source, log and observation digests, and retains the original
axiom-print output. Observers consume the same bounded subprocess budget;
uncompleted leaves/observers remain held. This is a producer-side candidate
observation, not independent kernel verification, environment certification
or an axiom-policy verdict. Independent execution and trusted publication
still need to use the original formal referee authority. No cache admission,
new PG schema, dependencies or proof payment. Source fixtures not executed.


## Work-scoped preparation guard at authenticated admission — 2026-12-04

Source-written, not executed. The existing coherent preparation observation now also has an exact singleton projection for every registered nomination; an absent preimage retains the observed comprehensive report (including absence), whereas targeted input does not inherit a report used solely by another work. The singleton digest equals the corresponding singleton snapshot digest, so unrelated work completion need not invalidate a prepared sibling. A new explicit `jmd-referee-indexed-guarded CANDIDATE_MANIFEST WORK_REF --commit` route reopens that projection inside the original serializable independent referee payment/wake transaction. Changed or unavailable preparation fails closed before payment. The legacy source-bound referee route is retained for existing callers. This is a currentness guard, not a trusted candidate manifest, independent execution-product binding, or permission to issue referee evidence. The original independent demand-specific receipt remains mandatory. No new tables or dependencies. Source fixture covers singleton equivalence, unrelated work removal, report change and preimage change; live PG serialization/concurrency and all Rust compilation remain unexecuted. The next weld is independent product/axiom/environment certification plus immutable reusable retention, durable affected-closure invalidation and the two-consumer successor specimen. No end-to-end 90-second guarantee or commuting-square acceptance claimed.

The batch singleton projection factors shared byte hashing: one input hash, at most one report hash, one hash per present preimage, then small work-specific digest serialization. Singleton and batch methods use the same projection helper; the source fixture additionally compares all batch digests against individual derivation. This is a structural operation count, not a measured speedup.


## Independent checked product/application binding — 2026-12-04

Source-written consumer-side weld. Retain the original independently writable-only `formal.referee_receipt` authority. The guarded CLI now requires an exact checked-product SHA256 plus the candidate manifest and work ref; old digest-only guarded API returns held; original unguarded command rejects and historical fixtures must explicitly select `jmd-referee-indexed-legacy` (legacy API only discovers rows without modern bindings). No generic formal bridge API is globally retired. The selected bridge query preserves the original exact demand authentication and rejects duplicate matching selected receipts, while unrelated valid checked products no longer make selection ambiguous. Independently issued `slr_checked_product_binding` has schema `slr.checked-product-binding.v1`, checked_product_sha256 and product (schema `slr.checked-lean-product.v1`: candidate_product_sha256, statement_digest, theorem, leaf_source_sha256, artifact_digest, checker_digest, dependency_digest, toolchain_sha256, elaborated_type_sha256, proof_witness_sha256, axiom_policy, axioms). Checked identity hashes compact canonical serde_json product; application binding schema `slr.jmd-checked-application.v1` contains exact work_ref, demand_ref, preparation_readset_sha256, candidate_product_sha256 and checked_product_sha256. Same independently retained checked product can occur in different authorized application receipts. Candidate preimage and its original input are rechecked; preparation digest must match the independently issued application, not merely the current snapshot. Product artifact/checker/dependency/leaf source bind the original handoff. The explicit initial Lean policy permits only sorted unique Classical.choice, Quot.sound, propext (or empty); arbitrary axioms and sorryAx rejected. This is a receiver-side policy check of independent observations, not an independent kernel execution or issuer. Original referee issuer must obtain complete dependency/toolchain/type/witness/axiom observations in controlled execution before emitting these fields; producer cannot mint them. No new table/dependency, no cross-consumer authorization inferred. Source tests cover mismatched currentness and demand, axiom rejection. Remaining: issuer and trusted artifact reopening, persistent product/application dependency closure and scheduling, global bypass audit, signed revision convergence, multi-consumer successor and economy acceptance. No Rust/Lean/PG/CI run.


## Durable checked application notifications and signed source incidence

Source-written. The existing wake owner now retains compact checked application coordinates (not copied proof artifacts or product bytes) and, where independently bound, exact numeric query/policy/source scope. Generic wake calls reject modern receipts without the guarded checked-product context; legacy source-only paths retained. Reopening an exact authenticated, preparation-current notification can reuse the historical wake row without rerunning domain probes or inserting another attempt; this explicitly does NOT make the old domain result current. The reviewed source-selection transition derives direct signed incidence from retained checked applications in its exact consumer/query/policy scope, including historical notifications whose original obligation is closed. It records predecessor withdrawal and successor reentry nominations plus existing dependent/reopen refs in the original transition receipt; existing guarded licence withdrawal remains authoritative. Unscoped applications are not assigned inferred policy. This is durable direct incidence, NOT transitive affected closure, actual application convergence, generalized cache/scheduler recovery or a guarantee of output-sensitive DB plans. No new tables or dependencies. The independent issuer, compatible artifact reopening, formal-bridge global bypass audit, scheduling and concurrency acceptance remain open. No compilation/kernel/PG/CI run.


## Kernel declaration observation donor and two-application identity fixture

Source-written. Upgrade the original factored observer to v2 using Lean 4.28.0 kernel environment (`env.checked.get.find?`) and `Lean.collectAxioms` (actual recursively used axioms). Retain exact type and proof-expression representations in the original log, toolchain-bound structural type/witness SHA256 in compact observation, sorted unique axiom names, and actual imported module names from the environment. The full proof repr is not copied into application receipts. The original type ascription remains. These are candidate observations, not independent issuance or complete imported bytes authentication: the original referee must execute the observer in its own trusted environment and bind the full toolchain/transitive artifacts before publishing the checked-product contract. Add a source fixture demonstrating two distinct application coordinates can bind one product identity without weakening exact work/demand/readset checks. No Rust/Lean/PG/CI run; representation-specific identity, not cross-toolchain semantic equivalence.


## Whole-product acceptance terminal — retained proof versus current application

Do not promote the new receiver/observer fixtures to executed proof or product acceptance. The reference/incremental square compares supported and contrary conclusions, residuals, coverage/provenance, consumer authority, numerical results under the relevant exact/tolerance contract, and unresolved dependencies under compatible resource/coverage conditions, not equality of witnesses or histories.

| End-to-end event | Required terminal observation | State at this cut |
| --- | --- | --- |
| Two consumers request one exact proposition | One compatible independently checked product, two authorized applications | Identity fixture source-written; independent issuance/reuse open |
| Third consumer requests another property | Shared import, distinct declaration, actual measured kernel reuse | Factored source DAG exists; execution reuse open |
| Alternative valid proof appears | Exact product selection and governed Pareto frontier reconciliation | Exact selection source-written; portfolio convergence open |
| One execution fails | Other successful branches survive | Candidate DAG receiver source-written; restart-safe survival open |
| Crash after verification / before application | Reopen authentic product and pending application without unnecessary kernel execution | Original protected receipt and wake retention available; issuer and durable scheduling open |
| Source changes during execution | Historical product retained, stale application held | Guard and binding receiver source-written; concurrency acceptance open |
| Source changes during admission | Correct serialization and subsequent selective maintenance | Serializable guard and direct signed incidence source-written; transitive closure open |
| Previously missing evidence arrives | Reopen affected negative/discovery dependency paths only | Preparation readset comparison exists; durable reverse dependency index open |
| Support withdrawn/restored | Scope-specific signed transition, stale withdrawal rejected | Existing selection/licence owner retained; complete checked-application convergence open |
| Independent referee unavailable | No authenticated payment | Fail-closed receiver source-written; live acceptance open |
| Exact replay | No unnecessary writes or kernel execution | Historical notification replay source-written; full lifecycle physical economy open |

Next controlling implementation: controlled independent issuer and compatible artifact reopening, then durable reverse-index/affected closure with persistent scheduling and selective H3/H6/MP completion on the existing owners. Preserve exact scope, negative dependencies, and historical mathematical products. Run the complete specimen and six original workloads only after the source implementation is ready, with below-input schema/PNF and separately measured fulltext, post-parser <=10% of parser time, marginal physical storage/kernel cost per compatible consumer, and bounded 90s checkpointed operations. No new authority or Vesper acquisition prerequisite.


## Modern route enforcement and indexed affected-closure construction

Source-written. The exact jmd-recorded-premise-v1 language/target pair now
requires the selected checked-application persistence entrypoint. Generic
authenticated and legacy structural payment routes refuse that pair, and
unselected discovery returns no modern nomination. The existing PG guarded
receiver uses the selected bridge entrypoint after validating the protected
product binding and work-local currentness in the same transaction.
The selected receiver rechecks the independent exact locator/evidence.
Historical other-language routes remain unchanged. This is API-level route
enforcement, not a new security boundary: a privileged direct SQL caller
or caller misusing the explicit selected API still needs deployment controls.
Independent receipt issuance and mandatory domain guard at every direct
SQL path remain open.

The existing sl-evidential-reopen reverse-dependency owner now exposes a
reusable indexed, bounded transitive affected closure over explicit consumer
output incidence. Preserve exact scoped consumer keys and all retained
horizons, terminate cycles, reject over-budget closure without truncation.
A reachability nomination is not a proof invalidation or a changed output.
No string-based inferred edge, no new graph persistence owner. Persistent
output incidence derivation and scheduling/withdrawal consumption still
need the existing PG owners. Acceptance fixture covers a cyclic two-step
closure, unrelated consumers, bounds and absent edges. No new schema or
dependencies; no compile, kernel, PG or CI acceptance performed.


## Exact resolved import observations and independent issuer compatibility

Source-written. The existing Lean declaration observer now asks Lean's own
findOLean for each module in the observed environment header and retains the
resolved canonical path alongside the module name. Native
observe_resolved_import_bytes hashes the exact resolved .olean and existing
split .olean.private/.olean.server files, subject to explicit local search
roots, duplicate/inventory checks and a caller byte bound. Physical files
deduplicate within one invocation. It is a post-execution observation only;
the trusted isolated checker must bind the bytes actually loaded, pin the
toolchain/runtime, and independently verify the generated source. The helper
is not yet invoked by default in the bounded producer attempt: full import
hashing needs shared/checkpointed execution and an outer time budget.
Fixtures source-written, not executed.

Original ITIR formal_tools._handoff_eligible currently requires the transport
content digest, source digest and artifact digest to be equal. The original
agda_preflight Lean runner checks a source file in a Git checkout; it is not
an isolated generated module DAG runner. Do not pass a generated leaf as
though it existed at the original mathematical owner's Git path. A compatible
first issuer can use an actual immutable Git-located generated source artifact
(the legacy artifact digest remains its source bytes) with separately retained
compiled witness/.olean and environment digests in the checked product.
Alternatively an explicitly versioned generated-artifact authority contract
must preserve the Git owner anchor separately. No fake locator, no
actor-supplied successful flag, no new authority. Native independent execution
and receipt publication remain unpaid; no new schema or dependencies.


## Reuse the original DASHI Nix environment — native factored execution

Source-written. DASHI Agda master 57e509d29202b85cbea10964911bd100fa818d81 already exports lean-world-bin and lean-world under its existing flake.lock (nixpkgs b40629efe5d6ec48dd1efba650c797ddbd39ace0 supplies Lean 4.28.0, exact original golden lean-toolchain). Original Agda wrapper is scripts/run_agda29_parallel_check.sh; do not duplicate its compiler or lock. Existing scripts/run_lean_world_nix.sh and lean_world_compiled_local_closure.py are prior art, not new production Python semantics. Native factored execution now resolves the exact existing flake output offline without lock update or realization, requires the realized absolute Lean binary and checks original version. Require ordered SLR_JMD_NIX_IMPORT_PATH directories within realized Nix store objects containing the original JMD import; no mutable Lake or system Lean fallback. Retain normalized complete recursive Nix path-info NAR inventory (path, NAR hash, size, references), ordered imports, golden head, toolchain and Lake manifest digests. The generated attempt uses direct Lean with cleared environment and isolated HOME/TMPDIR (not an OS sandbox). This is an observed immutable base context, not a trusted derivation of original import artifacts: original source import closure is 14 RequestProject modules plus Mathlib/Lean, and the trusted provisioning/build must still establish package/source provenance from the original Lake manifest. No new flake, package version or dependency. Native helper fails closed on unavailable cache, version mismatch, nonstore roots or incomplete Nix closure. Unit fixture source-written. No independent receipt issuance, real Nix evaluation, local kernel check, Rust compilation, PG or CI performed. Preserve 90s execution budget; provisioning/realization is separate and not performed in a work unit. End-to-end bound remains outstanding.


## Reopen independently checked compiled products without kernel execution

Source-written. Same guarded registered-demand receiver now exposes a read-only serializable exact application reopening, with no payment/wake. The native CLI jmd-reopen-indexed-checked-product CANDIDATE_MANIFEST WORK_REF CHECKED_PRODUCT_SHA256 GOLDEN_ROOT ARTIFACT_ROOT reopens that protected independent receipt, then resolves the existing locked DASHI Nix context and compares the independently bound product.nix_environment_sha256. Requires separately authenticated product.compiled_artifacts (map of olean and optional olean.private/olean.server to bare SHA256) inside the existing hashed product; this keeps source/legacy artifact digest distinct from compiled bytes. Read back exact bounded immutable Nix artifact bytes including presence/absence of split parts, no Lean kernel invocation (version query only). Unavailable, incompatible or unbound bytes fail closed. No import into a new checker, no fresh application payment, no claim of automatic scheduler reuse or issuing a second consumer receipt. Independent issuer still must publish these coordinates from controlled execution and independently provision source-derived imports. Existing admission route remains separate and reopens currentness in its transaction. No new tables or dependencies, no real Nix/Lean/Rust/PG/CI run.


## Shared persistent execution and physical representation — 2026-12-04

Source-written, based on 948120a8 (mergeable at read). The original H3/H6 validity journal now invokes a common exact changed-atom reverse-incidence receiver `execution.slr_nominate_native_changed_atoms` using the original source kinds and durable horizon work queue. Its input is actual changed evidence/region/interface coordinates; no guessed demand-to-output edges. The old validity trigger's original first-positive filtering, debt retention and minimum-horizon behaviour are preserved; already pending work does not get rewritten. New independently authenticated guarded licences nominate the exact existing numeric horizon key in the same savepoint as licence/history issuance, only when the original run/document/source digest/consumer/query/policy interval exists. Replay does not re-nominate. Missing registration stays held; no cross-scope inference, automatic permanent stop or numerical authority. Existing reviewed source selection continues its scope-specific withdrawal and successor reentry. Direct nomination is NOT full transitive closure, late registration catchup, licence withdrawal scheduling, or proof of scheduler convergence. The existing lexical physical audit now includes formal referee, wake/licence, source selection, numeric validity and reverse-index/queue owners with disjoint schema totals of the selected relations (not corpus-attributed, and not a full physical gate measurement). No new tables or dependencies. Next: explicit produced-output incidence for MP/acquisition/formal and actual changed outcomes, automatic durable dispatch and late registration, trusted Nix issuer/import provisioning and reuse, archival inverse and corpus-wide physical gates, thin ITIR native calls and integrated specimen. G0–G5 all remain binding; six original workloads and legal/medical product exits retained. No Rust, SQL, Nix or kernel execution/CI performed.

The original rollback-only native horizon test now additionally checks duplicate/empty changed-atom replay (zero writes), unaffected/lower-horizon isolation and malformed parallel coordinate refusal. Default native allocation sampling includes the protected formal schema's metadata sizes; it never reads its proof payload or grants issuance authority. These are source changes only, not executed results. Formal-licence nomination and late registration require separate real independently issued integration acceptance.


## R1 PG-only selection recovery — 2026-12-04

Source-written. Indexed production shell now requires explicit consumer/campaign scope, recovers unfinished selection from PG on every invocation, and selects from the exact adopted PG residual inventory using `plan-indexed-pg`; historical file-input selector remains explicit comparator. Adopted frontier is immutable, not yet a live native frontier completeness result. Local active pointer is now an export only. Render persistence, old cache migration, prepared/finalizer projections, R2–R5 and full indexed acceptance remain open. Retain prior 3741-region/50200-factor warm baseline and original predicates. No runtime/SQL/CI execution.


## R1 immutable render recovery

New revision-bound rendering is retained through a single operation incidence into the existing immutable import byte owner (one new narrow PG table, no new database). Reopen exact bytes and original rendering binding before preparation; local HTML and receipt are exports. Historical unadopted render files fail closed, not silently promoted; historical migration remains open. Concurrent provider calls before first commit are possible; immutable conflicting render is rejected. Local prepared/finalizer projections and subsequent retrieval/reentry still require full cache-loss/authority audit. No runtime/SQL/CI execution. R2–R5 and full indexed acceptance remain open.


## R6 indexed pre-run diagnostic

Source-written `scripts/run_recursive_p0_indexed_diagnostic.sh`, also reachable via `run_recursive_p0_acceptance.sh --diagnostic`. Default checks exact checkout, executable digests (not build attestation), canonical adopted scope, two independent disposable-directory PG recovery projections and optional parser status. Explicit `--warm-commit` requires exact historical reference receipt coordinates and a completed parser queue, reopens the existing native finalizer without invoking parser or provider, compares source/revision/region/factor coordinates and selected original write counters. Logs and reference receipt are observations, not runtime state. Each subprocess uses at most 85s + 5s termination grace. No fallback to legacy runner, no full acceptance claim, no automatic parsing/acquisition. New read-only inspect-indexed uses existing route workset owner. Retrieval and publication now also reopen retained PG render bytes before work, and render recovery rederives exact original projection. Not executed against operator DB; old render adoption, all-cache-loss proof, build provenance, full R2/R3/R4/R5 and integrated acceptance remain outstanding.


## R1/R6 pre-run scope and nonvacuous recovery

Source-written. The indexed diagnostic now distinguishes empty recovery from
a retained unfinished operation; SLR_REQUIRE_UNFINISHED=1 holds on an empty
campaign. SLR_REQUIRE_RETAINED_RENDER=1 exercises two disposable render
projections (one absent, one deliberately stale) using the native
render-indexed --reopen route, which refuses to call the provider if PG has
no retained rendering. It compares exact HTML and original receipt bytes.
Warm finalization requires a canonical scoped parser membership witness
(sealed published campaign step or current unfinished acquisition with
exact persisted retrieval binding and render digest) before and after
execution. A historical unbound parser run is held for explicit adoption;
a preparation before retrieval binding is not inferred. No semantic
authority, no new tables, no migration performed. Still outstanding:
exact build provenance, complete PG physical write attribution,
prepared/finalizer projection recovery, migration role preflight, historical
adoption, integrated feedback/issuer/native ITIR execution. Source only;
no Rust/SQL/kernel execution or CI. The 3741/50200/zero historical baseline
remains an observation, not a new result.


## R6 exact-head local build observation

Source-written: bounded offline locked Cargo build from exact Git source archive,
head-specific resumable target cache, executable digests checked before and after
indexed diagnostics, per-stage timing and stderr retained. Not independent build
attestation. See indexed_p0_local_diagnostic_runbook_20261204.md. Warm finalizer
cold fallback and DDL, physical PG write attribution, schema/role preflight and
full acceptance remain unpaid. No compilation, runtime or CI executed.


## Strict warm reopening — source-written

`scale1_long_document reopen-warm PARSER_RUN_REF` uses one repeatable-read, read-only PostgreSQL transaction. Original source digest, structural partition and parser job coverage, canonical statement identity, actual candidate factor inverse, retained reconciliation receipt and original review/automatic-event handles are reopened; missing or incompatible required data holds. No DDL, completion, M12, repair or producer call. `--diagnostic --warm-commit` now invokes only this path (historical option name retained; no commit/repair). This checks historical retained products, not current consumer authority or independent proof issuance; reconciliation/event stage receipts are not a fresh semantic recomputation. Global tuple stats remain nonexclusive. No local build or PG execution performed. Live acceptance, old render adoption, complete cache-loss, R2/R3/R4/R5 and full release remain open.

Strict warm diagnostic now matches the original typed residual error, inventories all warm reader relations and records transaction-local user-table tuple mutation/fetch counters separately from database-global and physical telemetry. `--warm-read-only` is the preferred mode; old spelling aliases it. Original source regression added; no executed acceptance. Transaction-local zero tuple mutations are not zero physical WAL/page writes. Missing historical membership or schema remains held; no automatic migrations.


## Operator warm acceptance and historical active continuation (2026-12-04)

Operator reported successful native build and strict warm recovery: 3742 structural regions, 50200 factors, ~3.7s latest vs 9.95s initial, zero tuple mutations and no repair/parser/M12. Raw receipts not independently inspected; preserve 3741 prior baseline until region identity/classification reconciled. No speedup causality claimed. Sealed genesis adoption now accepts exactly one acquired unfinished active route, installs the committed acquisition/unpublished slot atomically with baseline, preserves historical attempt count and provenance, does not certify a fresh ranking or mark discovery complete. Other incomplete routes and active aliases without an exact route packet remain held. Original archived selection history stays immutable. Source-written regression only; actual PG adoption, artifact/prepare recovery, replay and publication not yet executed. R2–R6 still binding; no CI.


## Active continuation artifact and parser recovery

The original sealed artifact chunk inverse now reconstructs active render bytes, render receipt and prepared parser identity by exact historical route path, sizes and digest. For adopted active work, `render-indexed --acquire` migrates the sealed render through the original PG rendering owner (no provider call); `--reopen` remains read-only and requires it already retained. `prepare-indexed` checks the archived chart against the original canonical source and parser configuration in PG without schema installation or job enqueue; the indexed runner regenerates the prepared export and uses strict `reopen-warm`, never the repair-capable finalizer, for this historical continuation. This intentionally holds if the active parser is incomplete or missing, if legacy artifact bytes are absent, or if the exact requested config differs; no silent replacement. Existing indexed retrieval reuses sealed search/entity records and resumes missing keys. The first retrieval workset establishes its existing parser membership. Warm inverse repeats on later invocations; no performance claim or integrated acceptance. Local execution not performed. Run `pg-adopt` against the already sealed manifest on the exact original directory, then recover via `recover-indexed` in a disposable new directory. Use the indexed runner only after checking the recovered operation and no provider acquisition. No legacy completion or parser rerun.


## Exact active adoption replay and operator continuation

First adoption and exact replay retain the same operation, selection, outcome digest and historical attempt count (subsequent actual work may increase the live count). Replay checks the original immutable selection and outcome against the sealed packet, including after publication, without updating the head or incrementing attempts. A fresh reservation cannot declare itself a historical continuation. Rendering telemetry now distinguishes adoption of archived bytes from read-only reopen. The observed 3742/50200/~3.7s/zero-tuple result remains operator-reported. Source implementation only; no local execution, CI or raw receipt inspection. Unsupported historical alias and reopened completed-route cases fail closed. Pending incomplete parser or missing archived render/preparation also holds; no legacy fallback.


## Native retrieval stream and executed historical continuation (2026-12-04)

Operator reported b5541f04 native build, 2221 routes adopted, zero added attempts, exact replay, provider-free recovery/render, retained parser preparation and strict warm reopen; 1/7392 known keys completed, 7391 pending. Raw receipts not independently inspected. Preserve this existing workset and its original binding. Native retrieve-indexed now accepts bounded steps/time, default shell 128 steps/60s; one acquisition/preparation/render validation per stream, not per key; one existing durable CAS/advance per key/page. Pooled sequential Wikimedia HTTP session, 12s request timeout, conservative 30s dispatch margin, outer shell timeout remains backstop. Transient network/IO errors stop without terminalizing pending keys; no automatic retry; existing terminal errors remain historical. Emit step-level cache, provider operation (not exact HTTP request), success/failure/partial and live ETA metrics. No schema changes, no coverage pruning. Warm recovery still once per shell slice; SQL connections/transactions and full result prefix per page remain; exact physical/throughput acceptance unexecuted. Whole-product target: compare identical request/coverage against retrieval-only baseline, no unnecessary compatible requests/parsing, no full-document reopen per key, post-parser <=10%, schema/PNF below input, output-sensitive storage and writes. Direct QID/link and shared cross-campaign reuse require explicit coverage/freshness/access contract, not identity inference. R2–R5 advance independently of acquisition exhaustion. No CI.


## Retrieval workset acquisition audit

`audit-indexed-retrieval CONSUMER CAMPAIGN OPERATION` is read-only and reports exact current key counts by kind and completed/pending-live/pending-archive/pending-missing scope. Optional `AFTER_KIND AFTER_KEY LIMIT` (empty strings to start, max 128) opens digest-checked retained payloads in bounded pages (64MiB), distinguishes search continuation, terminal search, partial failure, recorded failure and entity revision record. It reports payload shape, not validated semantic coverage, and does not skip keys or silently infer identity. Scope is the existing consumer/campaign; cross-campaign compatible reuse and resolving links/QIDs against the original mention obligations remain distinct next payments. Each audit page is one snapshot; stop concurrent retrieval for a coherent multi-page audit. No DB writes/provider calls, no new relations. Source fixture only, not executed.

Native retrieval slice now reuses one PostgreSQL connection for current record read, CAS record, workset advance and progress read via the original transaction owners; initialization retains its original separate transaction. No external I/O inside a DB transaction; no loss of checkpoint granularity or new schema. Metrics classify already typed search/entity outcomes without an extra full JSON Value decode. Connection reuse is source-written, not measured; per-key commits, full search prefixes and once-per-slice warm inverse remain. No executed tests/CI.


## Indexed binding-only retrieval resume

Already initialized active workset resumes directly by canonical consumer/campaign, revalidating active predecessor, original render digest/projection identity, canonical source revision and completed candidate-only parser membership. No whole-document factor read, render/prepare export or packet reconstruction on fast path. Full warm inverse retained for historical initialization and publication; final report independently checks completed readset. No reset, new schema or authority payment. Incompatible binding holds. Source-written only; live fast-resume/kill/replay acceptance and provider-limited throughput comparison unexecuted. Cross-campaign reuse and direct-link/mention geometry coverage transport remain outstanding, along with R2–R5.

Provider stream follows Wikimedia published API guidance (https://www.mediawiki.org/wiki/Wikimedia_APIs/Rate_limits and https://www.mediawiki.org/wiki/API:Etiquette): meaningful project URL in User-Agent, one sequential pooled lane, 500ms minimum per-session dispatch interval (~120/min), maxlag=5 for Action API calls, HTTP-success rate/lag deferrals typed as retryable and reported Retry-After (at least 5s for explicit API deferral). No global operator quota or automatic retries claimed. Request dispatch attempts counted separately from key/provider operations (redirects/transport retries not measured). This is a conservative policy, not a throughput measurement. Multi-title revision lookup is supported by MediaWiki API but batching exact revision receipt/freshness and RDF recovery remain outstanding. Source tests written only; no execution.


## R1 acquisition geometry: batch exact revision coordinates

Source-written provider primitive: MediaWiki action=query prop=revisions with
multiple titles and rvprop=ids (no single-page-only rvlimit), exact requested
QID set, duplicate/foreign/continuation rejection, bounded response, missing
pages unresolved. Separate latest coordinate lookup from pinned RDF fetch;
retain existing throttling and deferral. Original workset coverage unchanged.
Provider docs: https://www.mediawiki.org/wiki/API:Revisions . Batch parser
fixtures source-written; no HTTP, Rust compilation, PG or CI execution.
Next weld: bounded pending entity inventory, exact-revision compatible retained
payload reuse and existing durable per-key CAS. No search pruning by label/QID.


## R1 bounded acquisition quotient — original workset preserved

Source-written: missing entity keys from existing current scoped PG workset
are batched (up to eight) for latest-revision coordinates; RDF still uses exact
revision and original per-key record/CAS/checkpoint. Coordinate read-ahead is
slice-local, unused coordinates can be looked up again on resume; no durable
latest cache or snapshot freshness claim. Missing/invalid batch response falls
back to the original single lookup; retryable deferrals hold. Compatible exact
revision RDF candidates from other adopted campaigns of the same consumer are
bounded and reopened by original typed receipt equality; stale revisions,
failed records and missing payloads do not pay acquisition. Same-consumer
immutable byte owner deduplicates canonical payloads, current campaign still
retains its own record. No cross-consumer access or authority transfer,
no search pruning or workset reset. Report batch requests, coordinates,
compatible reuses and unused read-ahead separately from completed keys.
Current-head Rust, PG, provider and performance acceptance unexecuted.
Outstanding: durable revision read-ahead, cross-consumer sharing with explicit
access policy, indexed exact revision inventory, demand coverage quotient for
linked/ambiguous mentions, retrieval-only benchmark, first publication and
R2-R5 integration. No new database or table.


## P0.1 source-local representation independent of discovery (2026-12-04)

Source-written `represent-indexed-source CONSUMER CAMPAIGN --commit` reopens canonical active workset, packet and render from PG; original full native source-report producer validates parser coverage and publishes sealed source-local candidate incidence (events, name/predicate incidence, original explicit links, observed page subject) with empty external ledger, no external request or authority. One new immutable operation-to-delta incidence binds original mention inventory digest/count, exact search quotient and direct subject seed to the existing workset in the same serializable transaction. All keys and completed results remain untouched; no terminal failure or missing search becomes evidence of absence. Repeat command reopens retained binding; full original external publication remains separate and still requires exhaustive workset completion; no campaign head advance, no independent proof dispatch claim. Existing source-local graph readers can use the sealed incidence, but campaign selection/registered formal work is still tied to full step. Explicit existing install-indexed-pg migration required once. Next: demand-directed key selection, signed incremental external incidence, decouple campaign head and registered work from discovery, durable revision coordinates and shared access-controlled acquisition; no runtime/CI execution. Preserve operator-tested 2221/3742/50200 baseline and existing workset. Proposed provider-relative ratio <=1.10 on equivalent coverage/cache/provider conditions complements, not replaces, post-parser <=10% and storage economy.


## P0.2 exact formal-event acquisition focus

`plan-indexed-acquisition-focus CONSUMER CAMPAIGN` derives an explicit read-only search frontier through original open formal demand/event dependencies, the sealed source-local participant/name inverse, and exact original mention inventory digest and seed membership. `retrieve-indexed-focus CONSUMER CAMPAIGN --acquire MAX_STEPS MAX_SECONDS` executes only those pending search keys through the same bounded stream/CAS and retains original entity nominations; unselected keys remain pending, never completed. No lexical exclusion or inferred identity. Empty/unanchored focus is not closure. This is direct event-incidence focus against adopted residuals intersected with live formal demands, not universal residual sufficiency; missing anchor, late formal registration, dynamic residual inventory and targeted entity follow-up remain open. The plan is rederived per focused slice, not yet an incremental persisted dependency index. Existing full exhaustive runner remains available; no automatic narrowing. No local execution or CI. Source-only publication does not yet advance campaign head or trigger sealed registered formal work. Next weld: separate active discovery from source-step head and durable scoped revision acquisition.


## Focused acquisition closure (source written)

Extend the existing exact formal-event search focus by reopening completed
focused searches from their original immutable PG completion digest and
checking every original page through MentionSearch::checked_pages. Nominate
only their QID candidates, reuse the existing entity workset membership and
per-key CAS. Resume reconstructs the focus closure without any new provider
calls. Scope revision batching to missing entities in this closure, not the
unrelated pending inventory. Partial pages remain pending until terminal;
terminal failures remain failures and do not pay acquisition sufficiency.
Focused frontier exhaustion is distinct from exhaustive discovery and
consumer completeness. No new tables; no Rust/PG/provider execution.


## M1/M7 conformance: reuse independently completed provider products in JMD

Existing investigation_acquisition_store is a typed REL-comparison sidecar (requires actual persisted comparison/residual), not a generic Wiki workset replacement. Preserve its owner; no invented REL comparison. Use existing completed operation-local provider key as independently sealed input incidence, with explicit immutable completion trigger and derived view unioning original final step provider rows and representation-bound completed entity rows. No new store/table, no authority. Exact JMD pin digest unchanged across early/full publication; planning, dispatch and admission check demanded QID/revision and raw digest, hold missing/failed/different revision and conflicting compatible pins. Legacy explicit replay requires unambiguous pin. Correct malformed source representation dollar quoting still present at cb3b40a8. Explicit existing install-indexed-pg required. This removes exhaustive discovery from compatible JMD input preparation, not from missing historical revision acquisition; latter must be routed by actual demand, not latest substitution. Source-written, no local compile/DB/CI. Original workset unchanged. Candidate lookup still consumer scoped; general shared acquisition and actual independent issuance unpaid.


## M1/M7 conformance: independent source head and discovery debt

Explicit `advance-indexed-source CONSUMER CAMPAIGN OPERATION --commit` reuses the original source-step CAS, exact acquisition/source binding, sealed representation delta and route nomination owner. In the same transaction it records the source publication and a one-time step reference on the existing workset. No new table or synthetic exhaustive readset. Historical replay never rewinds head; original discovery keys, completed digests, counts and attempts unchanged. Derived discovery-scope view allows current acquisition OR an exact source-only published operation (not arbitrary stale predecessor); the existing record/CAS, focus membership, inspect and batch readers share that scope. `inspect-deferred-discovery` lists retained operation-scoped debt, `resume-deferred-discovery ... OPERATION --acquire STEPS SECONDS` resumes through original bounded stream even after head advancement. Current active selector remains restricted to unpublished source slots; original exhaustive comparator remains available for operations not early-advanced. Explicit early advancement, not automatic runner adoption. Enrichment publication, selective deferred focus CLI, automatic live dependency dispatch and independent external coverage closure still required; exhaustive comparator cannot subsequently republish same source step. No compile/SQL/live DB/CI. Operator run hold retained.

Source review correction: literal PostgreSQL dollar delimiters restored and checked in fetched source, shared workset header guard preserves seed/binding/membership identity and one-time publication marker; source-only replay reads immutable step metadata, not full parser/render, and does not call sealed external readset proof. Reuse exact original event validator on old representation advance. Explicit deferred focus plan/stream uses same original operation and focused search-to-entity image. Late registered source work can be nominated on exact source-only published operation by existing sealed-anchor owner; live demand and independent proof checks retained. No new table. No execution; schema migration compatibility and view privileges need operator acceptance. Current source-only operation remains distinct from exhaustive discovery closure, and downstream enrichment publication still unpaid.


## M1 recurrent acquisition: persistent terminal-search enrichment receiver

One narrow incidence maps a terminal search and its exact immutable entity readset to the existing candidate delta. The serializable original publisher verifies source representation seed/binding, completed workset digests and source-only step anchor, seals new incidence without changing the source head or claiming discovery exhausted, and updates original route origins/depth/epoch. Indexed campaign neighbourhood includes these independently sealed contributions. Completed records reopen directly by retained digest, not mutable pointer. Existing provider and graph bytes unchanged. No new scheduler. Native typed producer/dispatch to follow in the same tranche; no local execution/CI. Failure or zero-hit contribution is bookkeeping, not a semantic absence proof.

Native `publish-deferred-enrichment CONSUMER CAMPAIGN OPERATION MAX_SEARCHES --commit` reuses original live formal-event focus, selects up to 32 completed unsealed searches, checks exact original pages and terminal QID image, and holds searches with missing entity completions. Reopens original immutable acquisition/render from PG, filters the original mention inventory to selected search keys, and uses the original typed mention/RDF fold and serializable source-report publisher. Exact completed search/entity digest incidence is sealed atomically with graph and route updates. No provider I/O, parser worker, new source step or proof authority. Readset includes terminal failures, never interprets failures as absence; partial search failures preserve available checked hits. New incidence is campaign-visible through existing bounded neighbourhood. This is one incremental producer, not total affected-consumer convergence: currently full source report and focus are reopened once per bounded enrichment batch; earlier incomplete search groups may hold later work in the fixed selection window, no partial-page or standalone subject enrichment, no signed withdrawal or complete discovery coverage acceptance yet. Source-written only. Preserve run hold; no compilation, database execution or CI.

Final readset hardening: moved original EntityCheckpoint wire type (unchanged fields/serialization) from example driver into native Rust bridge, reused by both. Enrichment publisher derives exact digests and entity image itself from borrowed original immutable bytes; no independently supplied ledger/readset mismatch. Pure source regression checks terminal failure, wrong language/key and unrelated entity rejection. Existing preflight enumerates new relations/views and physical allocation audit includes actual representation/enrichment incidence. Tests not executed; no CI or live DB. Operational runner remains held pending integrated acceptance and remaining M1/M7 obligations.


## M1/M7 conformance: existing contracts, not new architecture

Audit against docs/ROADMAP.md M1.1–M1.5, shared_user_world_runtime_20260922.md M7,
and G0–G4/R12–R22. Main and #79 retain the original Sprint1 five-cold-object
bound and generic producer controller. Campaign revision read-ahead uses that
existing bound conservatively (revision lookup is not itself a full physical
object transport receipt). Fix the legacy JMD exact-input and preparation
recheck callers to use the requested revision, not unqualified QID lookup.
Repair malformed SQL dollar delimiters in the existing native changed-atom
nomination and validity-trigger functions, absent from the older main/#79
file. This is a source repair, not executed migration or paid H6 acceptance.
No new scheduler, store, queue or policy. Remaining: route actual acquisition
through the existing producer/physical plan, shared public product reuse,
actual registered dependency joins on enrichment, signed successor/withdrawal
and output-sensitive dispatch. No native compilation, live PG or CI.


## G4/M7 exact positive source arrival through original registered work

New successful entity completion reuses the sealed provider inverse and
original formal_bridge registered-source index in the same serializable key
checkpoint. Nominate only demands actually registered against the exact
wikidata:Q:oldid:R source revision (not matching labels, candidate adjacency,
or unrelated article source). Reuse the existing registered work table and
PK; retain provider key/digest and representation anchor, validate original
RDF receipt and revision at nomination and generic wake/JMD planning readback.
Enrichment catches up original completed entities in its bounded readset;
no duplicate nomination on replay, no proof authority, no changed-output or
negative/absence/withdrawal payment inferred. Missing representation or failed
provider response holds. This is positive source arrival only, not a complete
persistent dependency closure. Late-registration catchup over already sealed
entity products and cross-consumer physical sharing remain open. Existing
schema installation must replace the view/guard; no new table. Source only,
no Rust/PG/provider/CI run.

## Pre-run A/D: provider-free workset initialization and source lane cutover

The existing seed constructor is now callable as initialize-indexed-retrieval
... --commit, sharing the exact original render, prepared-source and demand
inverse with retrieve-indexed. No provider session or request on initialization.
The existing runner publishes active represented sources through the shared
native publish-indexed-active-source operation (recover representation, nominate
registered work, advance source CAS). New sources initialize then publish;
existing worksets publish without a retrieval drain. Interrupted representation
and advancement recover via PG; local receipts are projections only. The
exhaustive native comparator remains explicit, not the ordinary source lane.
No new store or queue. Deferred reasoning/acquisition dispatch still requires
integration; source-lane exit 3 is not a paid recurrent loop. Source-written,
not compiled or executed. Run hold retained.

## Pre-run A/C: exact registered revision acquisition

Missing exact JMD pins nominate a canonical (QID,revision) key in the same
source-only published workset, guarded by the actual live registered plan.
Original QID keys, seed and completed products are unchanged. Dispatch checks
same-consumer retained products before requesting the exact historical RDF,
then checkpoints through the existing provider CAS/completion. Original sealed
JMD input lookup accepts both key shapes. Broad discovery holds on pending
exact keys instead of acquiring a latest substitute. No new table or controller.
Cross-consumer authorization, stale debt retirement, retry classification and
automatic dispatch remain open. Source-written regression, no compile/PG/CI.

## M1 shared producer guard for exact registered source acquisition

The existing Sprint1ProducerController now shares its original candidate-only
execution guard between registered owned and selected borrowed typed adapters.
Exact JMD identity acquisition lowers the actual registered residual/work and
revision into that ABI; the existing identity evidence constructor checks the
actual returned product, and the original RDF inverse checks exact revision
and bytes. Cache hits use the same guard, not a second producer. Retain raw
bytes for original PG CAS. Exact keys must belong to a source-published
workset even on record replay. Regression source rejects foreign plan before
fetch and wrong revision after fetch. Full route selector and physical plan,
ordinary discovery producer integration and cross-consumer access policy
remain open; not a new controller or storage owner. No tests executed.

## Pre-run B/C: guarded licence withdrawal into original horizon queue

Existing explicit withdrawal, failed revalidation, source-selection change and
projection-revision retirement now return the actual newly retired immutable
licence bindings, journal them and reopen the original registered numeric
interval/horizon work in the same transaction. Verify the original binding
hash and consumer, join exact persisted run/document/source/hash/demand/query/
policy, and set only already registered affected horizons pending, set-wise.
No new queue, no permanent SQL authority, no deletion of historical proof
products and no fabricated current successor. Duplicate withdrawal yields
no rows/work. Missing both numeric owners holds dispatch (no synthetic work);
partial schema refuses. This is one actual negative application event, not
all changed-output propagation. Source fixture for inverse/refusal; live
rollback, actual queue parity and selection successor acceptance remain open.

## Pre-run A/B: publish available terminal-search information without waiting for all alternatives

Reuse the original typed mention fold, which already distinguishes pending,
failed and retrieved entity alternatives. A terminal search can now publish
its candidate search edges and any completed entity members; explicit missing
entity keys remain debt. Extend the existing immutable enrichment incidence
PK with a contribution digest (old rows are terminal, retained unchanged).
A later observation must preserve the original search digest, old completed
members and original total image while strictly adding completed members.
The existing scheduler excludes unchanged partials, selects when a missing
member becomes completed, and excludes terminal-complete contributions.
Existing graph owner deduplicates exact associations; no new table or graph.
Source-only implementation; no partial search-page publication yet, still
full source report reopening per bounded contribution, and full signed
consumer convergence remains unpaid. Explicit migration/fixture acceptance
required; no Rust/PG/CI execution.

## Pre-run B/C: selected late-registration inverse and contribution hardening

Existing nominate-represented-source-work accepts an optional exact live
formal DEMAND. Reopen the original formal registry by key, then check only
its source revisions against the representation and sealed entity inverse.
Nominate that demand through the same immutable owner; no provider call,
full discovery inventory scan or synthetic evidence. Missing match holds.
This is an explicit receiver for the late-registration event, not automatic
registration-to-all-consumers dispatch. Tighten partial enrichment successor
check so each new entity must have belonged to the prior missing image, not
just preserve its cardinality. No new table/queue, no executed tests.


## Pre-run live formal focus (M1/M7)

The exact event-coordinate matcher in gap_world_routes now serves both historical residual binding and a live formal-registry projection. Focused acquisition uses actual protected open demands and their original pinned event dependencies, no archived residual membership prerequisite. Closed obligations excluded, unbound open demands retained, no invented residual/proposition or proof payment. Historical route comparator unchanged. This removes one concrete late-registration bypass; it is not general live numerical residual maintenance or transitive signed output closure. Source-written only.


## Pre-run C: automatic exact independent application discovery

Native jmd-admit-indexed-available MANIFEST WORK_REF --commit derives the compatible checked-product digest from the existing protected formal.referee_receipt store, after revalidating the exact current preparation. It requires unique digest, exact work/demand/candidate/readset, original privilege fence, original full authenticated receipt/axiom/product/application checks, and original guarded wake in the same serializable transaction. Absent application remains held; ambiguous/foreign receipt refuses. Existing explicit digest path unchanged. This closes operator-supplied digest selection, not independent issuance or cross-demand application authorization. A shared checked proof still requires a distinct independently authenticated application for each demand. No new store or privilege; no execution.


## Pre-run late-registration catch-up frontier

`catchup-indexed-registered-work C G OP AFTER_DEMAND LIMIT --commit` derives bounded pending late work from the actual protected open registry minus existing nominations, matching only article revisions or retained candidate entity keys. It reuses the same selected native nomination receiver with exact revision/digest validation under one serializable campaign lock. Foreign or missing exact revisions stay held; no candidate adjacency as formal authority. Cursor is an observation for bounded paging, never a second ledger. Full operation traversal/automatic registry event fanout remains distinct, including earlier-page arrivals, which require a fresh pass. No new queue or table. Source only.


## Pre-run native registered numerical dispatch

`dispatch-indexed-numeric C G OP --commit` selects an actual pending H6 work item with completed H3 against the exact source-only published operation, original registered source interval, source bytes/hash and numeric parser source/demand coordinates. Reuses original guarded H6 producer and advisory lock; checks current reviewed source selection before and after. Unsupported H3/H9, multi-demand scopes, missing registrations and stale source selection remain held. Report pending horizon counts; no false numeric closure. One source-scoped bounded unit, no new queue or authority. General changed-output transitive dispatch and all H3/H9 producers remain outstanding. Source-written only.


## Public physical product byte quotient (pre-run migration)

Use existing corpus.canonical_content as the physical byte owner for explicitly published exact public Wikidata products; the existing campaign byte relation retains consumer-scoped digest/FK incidence, with an additive optional canonical reference. A common scoped payload view reopens either original raw bytes or the exact shared canonical payload. Old imported rows are not rewritten; private rows are not scanned or exposed. Catalog contains only representation/QID/revision/digest/canonical coordinate, no consumer metadata. No new physical byte store. Explicit install migration, native producer/coalescing wiring follows; legacy raw copies and physical measured acceptance remain outstanding. No local DB/compile/CI execution.

Native ordinary and exact-registered RDF and JMD EntityData fetch paths now use the shared exact public product catalog. A nonblocking session advisory fence keyed by representation/QID/revision coalesces compatible requests before I/O; no transaction spans the network. Busy returns held, successful fresh public bytes are checked and sealed into existing canonical corpus bytes, compatible public hit requires zero corresponding RDF/EntityData requests, original consumer checkpoint stores only digest incidence for new public products. Existing same-consumer history remains local; no imported or private campaign payload published to the catalog, no search-term sharing. Original typed RDF/EntityData inverse remains required; no authority. Old consumer-scoped raw copies are not migrated, provider latest-revision lookup remains required where freshness demands, and cross-consumer mathematical execution still needs independently checked application issuance. Schema/physical and race fixtures unexecuted. No CI.

## Scoped recurrent operator fixture (not full release)

The existing indexed diagnostic runner now accepts `--indexed-cycle OP --commit [--acquire]`. It verifies exact local build bytes, reopens retained operation in fresh directories, advances only the explicitly selected active source if needed, checks retained discovery debt, dispatches bounded registered catch-up, focused enrichment, one eligible H6, and one available JMD preparation/admission. Explicit acquire enables bounded provider work/JMD replay. Native authority remains in original receivers. Observation files are not resume state. Empty work and held obligations are not payment; no global closure, independent issuance or workload acceptance asserted. No local execution. Full production gate remains held.

Scoped fixture receipt correction: require actual numeric `attempted` field (not a nullable alias) before/after the cycle; remove stale prior cycle receipts before read-only preflight. Source inspection only.

## Independent JMD issuance and exact checked-product reuse (source written)

Use a distinct trusted Unix service account/private root and dedicated PG
referee INSERT/SELECT role (no consumer demand/evidence/nomination write,
no referee UPDATE/DELETE/schema CREATE). The existing runtime reader cannot
issue. jmd-issue-indexed-independent regenerates the exact singleton factored
source from the current PG preparation, pins the trusted immutable Nix
environment digest, executes fresh isolated private units and original theorem
observer, refuses nonstandard axioms, binds resolved imports and compiled
artifacts, and retains immutable Nix artifact bytes. The existing protected
referee table stores a versioned generated-artifact locator (not a Git blob),
checked product and exact application. On a compatible protected product,
reopen immutable artifact bytes and issue a new application without kernel
execution; original serializable preparation guard rechecks currentness.
No runtime admission from issuer. Deployment of trusted role/OS isolation,
pinned import closure and immutable artifact retention/GC are explicit
prerequisites; generated locator is SLR-specific, not legacy ITIR Git fetch.
No Rust/PG/Nix execution yet. General independent Agda/Lean routing outside
JMD and complete recurrent numerical closure remain outstanding.


## Native ready application page and issuer privilege repair (pre-run)

The runtime command `jmd-admit-indexed-ready C G OP HEAD AFTER LIMIT --commit`
selects a bounded, ordered page of actual registered exact input/work tuples
from the original JMD plan. It regenerates singleton factored preparations
(the same shape as independent issuance) directly from PG and invokes the
existing serializable application receiver. Missing independent receipt or
missing preimage remains held while subsequent page members are visited.
A retained exact input with a stored preimage does not need comprehensive
replay first. The returned next_after is a paging observation, never a
completion receipt; fresh passes can discover earlier arrivals. Unexpected
source/guard errors refuse; previous individually committed applications
remain replayable. The scoped diagnostic uses a four-item native page instead
of a first-job manifest handoff. This is not yet global recurrent scheduling:
caller must traverse pages and retained operations and revisit held work.
The independent issuer role guard now also excludes column-level writes and
trigger privileges on the named demand/evidence/nomination tables, CREATE on
their schemas, and CREATEROLE. Deployment remains a separately administered
trust boundary. Source fixture checks deterministic ready paging and no
missing-input selection. No compilation, live DB, kernel or CI execution.

## Original horizon receiver re-entry

Audit original SensibLaw m110/m207: H3/H6 acknowledge only the original
represented scope; H9 is not acknowledged by that function. Add exact
planner-only H3 re-entry of an already observed candidate-only fibre; check
all current universe members, original membership inverse, authority and
prior outcome, then invoke the original H3 dependency/preference/advance
owners. H9 reopens original structural admission and physical request
coordinates without inventing external needs or marking H9 complete.
Named-topic/foreign H3 producer, multi-demand scoped advance, original H9
provider execution and automatic general signed convergence remain held.
Source-written, not compiled or executed.

### Exact independent execution coalescing

The original PG connection now holds a nonblocking exact mathematical
candidate/environment fence across compatible lookup, kernel execution and
protected application issuance. Interruption releases the fence; other
issuers hold instead of duplicating the expensive product. Reused product
is validated against its actual protected old application and handoff before
reopening immutable artifact bytes. No new table, no transaction during
kernel execution. Durable compiled bytes in the canonical corpus owner and
Nix-cache restoration still need to be wired; existing Nix root must survive
GC for reuse. Source-written, no executed acceptance.

## Canonical checked module bytes (pre-run)

Retain all generated compiled module parts by binary identity in the existing
corpus.canonical_content owner, in the same serializable transaction as the
protected application. The protected product binds the full module inventory.
On reuse reopen actual PG bytes, restore collected immutable Nix cache at
its original address, and compare every generated module before reuse.
No new byte table. Old products without complete inventory remain held.
Separate trusted issuer SELECT/INSERT on canonical content required; binary
encoding schema and Nix restoration require local acceptance. No run/CI.

## Partial-page candidate publication

Existing scoped enrichment now selects a retained live search prefix as well
as a completed workset digest, reopens original checked pages, publishes
candidate observations and explicitly retains continuation/entity debt.
The original terminal workset completion is unchanged. A successor must
extend the checked prior page prefix and preserve the earlier candidate
image and completed entity members; a pending prefix is never terminal.
Existing enrichment incidence gains two additive fields, no new table.
Terminal acquisition, identity and proof authority remain separate. Local
migration, exact replay, partial-prefix and concurrency acceptance pending.

## Selected numerical fibre advancement and interrupted prefix guard

The native m110 outcome evaluator has one shared SQL kernel with an optional
exact demand coordinate; the historical scope-wide public ABI delegates to
it unchanged. The registered H3/H6 dispatcher invokes the selected-fibre
m110 transition against the existing queue/outcome owner, so one ready
fibre never acknowledges or requeues an unrelated sibling in a multi-demand
scope. Native v13 migration guard. A final search record interrupted before
its workset completion is skipped by prefix publication and rechecked at
commit; source fixture distinguishes pending prefix from terminal image.
No database execution, full group parity and output-dependent convergence
still require acceptance. H9 external execution not paid.

## Native retained-operation recurrence (bounded dispatch)

The original native campaign driver now exposes dispatch-indexed-recurrent.
One unit selects an existing published operation through indexed PG keyset
traversal, then uses the original live catch-up, enrichment, numeric, formal
admission, exact source and focused acquisition receivers. Existing single
commands delegate to the same value-returning implementations. Page cursors
are observation exports, not durable scheduling state; an interrupted sweep
can restart from the live registry. No global closure is inferred at sweep
end, and provider/candidate replay requires explicit acquire permission.
Independent issuance remains the separately privileged worker. H9 original
provider execution, native numeric paging past held fibres, general signed
output propagation and nonvacuous reference fixtures remain open. No run/CI.

## Recurrent numeric keyset and original H9 request planning

The numeric receiver now exposes its exact horizon/demand/run/document/query/
policy keyset, so a held earlier fibre cannot block later pages in a native
retained sweep. H9 checks original source scope, compares actual active
contract-origin coordinates against the original m119/m120 admission image,
then invokes original compile/plan/cache-hit owners only when origins or
physical membership differ. No provider completion inferred. The original
snapshot-first leased provider adapter and full external evidence projection
remain to be ported/welded; not paid by planning. Add rollback-only reference
fixture over two real same-source demands: original m110 scope-wide vs
selected exact-fibre queue/outcome parity, sibling isolation, replay no-op.
Rust 1.78 compatibility correction for partial prefix. No executed tests.

## Independent issuer bounded ready traversal and replay

The separate trusted issuer now has jmd-issue-indexed-ready, one exact live
registered work item per unit, using the same original ready-page inverse
as runtime admission. Exact already-issued applications are checked directly
in the protected receipt owner and return no new receipt/kernel work; a
new compatible application reopens canonical module bytes. Restrict issuer
role memberships against writes on all original input schemas (except
INSERT on protected receipt and canonical byte owner), including column
privileges and schema CREATE. Source fixture checks compiled inventory.
Actual deployment account, trusted Nix closure and DB privileges remain
operator/admin prerequisites, not performed here. No tests executed.


## GWB-first release boundary and retained H9 discovery weld

GWB is the controlling integrated acceptance workload (historical adopted
2221 routes, 3742 recovered regions, 50200 retained factors and zero warm
mutations; not current-head measurements). Finish its actual registered
Wiki/book/temporal/H3/H6/H9/JMD/MP/ITIR dependencies before broader producer
coverage; no GWB-specific semantic rule. Other workloads and every possible
producer are subsequent acceptance, not GWB implementation blockers.

Connect original SensibLaw m103/m105/m113 H9 discovery (provider 1, default
eight candidates) to the existing source workset. Exact live numeric
observer, original registered interval, H6 outcome/stop gate, source hash,
review selection and English seed membership determine focus. The recurrent
phase reopens actual PG retained bytes and uses the existing typed raw-page
inverse, then projects bounded alternatives and completes the original
physical request/wakes its active observers in one serializable transaction.
No new store, no provider call in the projection, no source-age fabrication,
no identity or H9 closure. A positive freshness floor, missing seed,
unsupported property/identity request or empty/failed incomplete prefix
remains pending. Focus can use the existing explicitly authorized provider
stream for missing retained search pages. Page cursors are observations;
request state remains the scheduling authority. Pure inverse fixture
covers ordered alternatives, partial, empty and foreign records.

Remaining GWB blockers: actual live demand inventory (not observable from
Git alone), snapshot-first provider misses and property evidence projection,
registered book/source continuity, transitive changed-output convergence,
independent issuer provisioning and exact GWB reference-equivalence fixture.
No local Rust/PG/provider/kernel/CI execution; operator hold retained.


H9 retained projection hardening: preserve original numeric demand-region
coordinates; propagate unexpected selection errors instead of reporting a
held selection; intern the bounded QID image set-wise and invoke m105 in a
single statement. Expose actual H9 provider-native request coordinates,
active-observer state, revision and freshness floor in the native numerical
receipt. Separate H9 retained focus from formal provider focus: H9-exclusive
live misses do not acquire through the article stream before the original
snapshot-first adapter is connected. Independently authorized formal-event
acquisition continues unchanged; shared retained results may serve both.
This corrects the preceding source-only focus integration, not a new policy.
No local compilation or DB execution.


## Scoped native H9 transport and lease (GWB pre-run)

Native Rust worker ports the original SensibLaw m096/103/105/107/113/114
physical-request contract and ZelphCliSnapshotQueryBackend, using existing
PG request, world, candidate, evidence, canonical byte and wake owners.
Only actual registered source intervals with current active H9 observers
and a completed H6 predecessor can nominate provider 1 discovery/property
requests. Reprobe cache under request lock; acquire a bounded lease; no
transaction spans I/O; recheck exact lease, request coordinates, freshness
and reviewed source scope before atomic projection and original completion.
The recurrent dispatcher has an eighth explicitly authorized provider phase.
Configure SLR_H9_ZELPH_EXECUTABLE, SLR_H9_SNAPSHOT_MANIFEST,
SLR_H9_SNAPSHOT_REF and SLR_H9_SNAPSHOT_EPOCH with the actual trusted snapshot
manifest metadata. Snapshot floor is checked before I/O; live fallback only
on a successful snapshot miss or a too-old snapshot. Exact latest EntityData
uses the existing public byte coalescer. Native QID property evidence respects
best rank; snapshot supports original QID/integer values; dates, qualifiers,
other typed values, identity proof, empty images and errors remain unpaid.
No new durable semantic table. Provider counts in returned observations are
successful-path acquisition counts, not full transfer or failure metrics.
Actual snapshot pin/deployment, source-scoped SQL and local parity untested.
No CI or operator execution; no claim of GWB acceptance.


## Recurrent signed numerical output (pre-run)

Selected H3/H6 work records the actual checked identity projection in its
own transaction using the existing identity head/row/delta and envelope
owner. Changed output emits exact original object coordinates (source
object and changed represented object targets) to the existing m094
reverse-incidence wake receiver; unchanged output emits no new wake.
Initial publication and signed removals are output changes. The recurrent
runtime supplies the existing incremental envelope checker. Canonical
registered sources reopen bytes from the PG source owner instead of a
parser scratch file. Historical non-generic runs retain their legacy inverse.
This is an actual propagation edge, not global producer/cycle closure.
Remaining H9 property-to-context projection, non-planner H3, generic book
registration, MP/ITIR integration and live nonvacuous convergence require
further implementation/acceptance. No local DB or Rust execution.


## Retained generic source recurrence (book continuity)

Extract source/parser binding from the article receiver and share the exact
registered numerical and provider request owners with a generic retained
source entrypoint. dispatch-registered-source-recurrent C REV PARSER CURSOR
--commit [--acquire] traverses actual registered H3/H6/H9 and provider work
for a completed pinned generic parser run. No invented article operation,
source alias, demand or queue; the book and article sources keep their
existing consumer/query/policy coordinates. No source-specific semantics.
The receiver verifies original candidate-only parser/source binding and
numerical interval hashes. This continues already registered book work;
missing original registration or incomplete parser scope still needs its
original producer, not an automatic invented demand. No live GWB inventory
or local DB/compile execution performed.


## Recurrent original batch MP and snapshot pin guard

Add the existing indexed batch panel to article and generic source recurrence.
For an article with a sealed exact inventory, inspect the existing scope pin
and panel digest first; matching retained inventory requires no source rebuild.
Missing scope invokes the same indexed signed row producer. Generic sources
use the same original source report batch image (complete recorded parser
coverage required). Missing indexed migration remains a hold, not silently
created in the hot path. This is MP over original PNF batches, not a new
identity-conditioned feature model. Full reference audit still explicit.
H9 Zelph output is limited to explicit query markers; a banner QID is not
an alternative. Require local manifest bytes pinned by
SLR_H9_SNAPSHOT_SHA256 in addition to source-ref/epoch configuration; the
actual remote shard integrity and freshness metadata remain deployment
requirements. Source fixtures not run; no live PG or Rust toolchain here.


## Independent recurrent issuer and GWB-only integrated fixture

The trusted issuer now traverses retained operations with its own bounded
cursor, issuing or reopening one exact ready application per work unit via
the existing protected independent issuer. It is not run under the ordinary
runtime role. The original kernel/receipt and source-currentness checks are
unchanged. A sweep boundary is not global proof closure.

The GWB-only operator fixture is reachable through run_recursive_p0_acceptance.sh
--gwb --commit [--acquire]. It interleaves bounded original campaign and
pinned generic book steps, observes unchanged adopted attempt count, audits
original indexed MP, compares an explicitly supplied original book reference
publication with exact source/parser/hash pins and invokes the original typed
query consumers. The build receipt optionally includes the same-head native
CLI (SLR_BUILD_GWB=1). The fixture creates observations only and never
asserts acceptance: its terminal exit remains HOLD. No six-workload gate,
new campaign or parser execution. The original reference publication and
independent pair locators must be supplied from real evidence; the historical
partial book receipt cannot stand in for whole-document reference parity.

Remaining: live GWB registration inventory and unsupported H9 representations,
non-planner H3 producer execution, full transitive changed-output convergence,
complete book reference/source coverage, ITIR native integrated readback,
trusted issuer deployment, actual compilation and local PG/kernel execution.
No executed acceptance and no operator run release in this tranche.

## Binding acceptance scope correction — GWB and Vesper via JMD (2026-12-05)

The immediate integrated acceptance specimens are **GWB and Vesper via JMD**, not GWB alone. The GWB-only fixture above is a bounded leg of that acceptance, not its release gate. Preserve the adopted GWB operation and all already retained products; do not restart acquisition or require unrelated six-workload closure before these two specimens.

Use the already mandated M1/M7 and G0–G4 shared Rust/PG owners for both specimens: compatible physical-product lookup before production, exact residual-directed acquisition, canonical bytes and representation, actual signed changed-output recurrence, independent proof authority, guarded consumer admission and withdrawal. No Vesper-specific semantic store, parallel scheduler or synthetic proof producer. Shared mathematical products do not imply shared consumer authority.

GWB must retain its original article/book source and temporal/query reference requirements. Vesper via JMD must exercise actual original JMD/Vesper proof-bearing input, procedure, result/trace and claim/checker dependencies, with exact provenance and independently justified admission. Merely ingesting example playbooks, running the indexed Wikidata JMD lane, or proving the examples' mathematical subjects is not original Vesper execution. The existing [Vesper producer ledger](jmd_vesper_prover_20261204.md) records the unresolved original evaluator/export acquisition boundary; do not fabricate an ABI or treat structural validation as proof. Scope implementation to the actual demands of the two specimens, not universal producer coverage.

The integrated release requires nonvacuous observations for both legs, including restart/replay, compatible reuse where present, selective changed-output propagation, and the original relevant reference and authority predicates. The GWB-only fixture and independent issuer commands remain useful bounded components; no combined acceptance is implemented or executed by this clarification. Existing physical economy, provider-relative throughput, locality, and subsequent full-production gates remain binding.


## H9 original schema and typed value repair (joint GWB/Vesper P0)

The original m096 need row has no label_symbol_id. Both retained and provider H9 selectors now use m110 demand.lexical_symbol_id; property work additionally checks exact active P/axis. Reprobe includes original cache-hit state 2; stale scoped observer release preserves m113 dormant state. Snapshot scalar decoding uses the original exact QID/optional parenthesized label and nonnegative integer shape; unrelated trailing text is not evidence. Live exact EntityData also supports exact unitless integral quantities without coercing units, uncertainty or dates. Scoped node misses follow the original Zelph fallback boundary; non-query errors refuse. New pure fixtures source-written. No local PostgreSQL or Rust execution. Vesper runtime still absent from the newly audited studio tree 22120181; no synthetic producer introduced.


## Reenter original native anaphor candidate producer

The registered executor now recovers the exact original native anaphor focus from numeric demand/token/source owners (same original he/PRON/recency/open-world contract, not an invented universal anaphor model). The historical source-answer route and selected registered route share the same extracted occurrence, nominal head, morphology and binding bridge producer. Reopen canonical PG bytes for its source inverses. Separate native occurrence candidate_generation from planner membership in inventory classification. Reconcile actual desired H3 validity and current H6 journal, retire only original candidate-only debt under drained exact representation, use selected m110 queue owner for both historical and recurrent routes, revalidate native H3 before H6. Incomplete and unsupported fibres remain held. Partial signed changed outputs now publish journal/wakes too. Source-only implementation; no Rust, SQL, kernel or operator execution. Other original non-planner producer contracts remain explicit residuals.

## Correct H9 structural anchor after full migration audit

Correction to the previous m096-only schema note: m119 adds label_symbol_id
and anchor_object_id; m124/m128 derive the current ambiguity-safe occurrence
anchor. The m110 demand.lexical_symbol_id substitution is therefore NOT valid
for the actual migrated runtime. Restore the exact need label and additionally
require the live preferred structural anchor at both retained and live H9
selection. Retain the cache-state/typed-quantity changes. No lexical fallback
or new semantic heuristic. This supersedes the preceding schema assertion.


## Independent issuer deployment entrypoint and explicit GWB reference disposition

The source-written independent issuer preflight and dedicated one-step shell entrypoint verify an administrator-pinned executable, original Nix/Lean environment and Linux private root ownership, and retain a scope/environment-bound cursor. End-of-sweep null is a valid checkpoint, not a jq failure. New sweeps reopen current work; actual protected issuance and artifact recovery remain owned by the existing PG and Nix mechanisms. The GWB-only fixture now records explicit holds and a separate nonvacuous recorded-reference/typed-query-and-sweep disposition. This cannot pay semantic convergence, Vesper reference equivalence or joint acceptance. Vesper original deploy URLs remain inaccessible from this environment. No live provisioning, compilation, PG or kernel execution.


## Independent issuer provisioning and retained GWB restart fixture

Added administrator-only explicit issuer ACL provisioning and a separately administered Linux oneshot service definition using the existing native step entrypoint. No privilege changes performed remotely; native preflight, actual authentication and deployment remain local acceptance obligations. Added durable two-lane reference-fixture continuation bound to the exact executable, source, parser, campaign and acquisition permission; reference observation requires nonempty full MP inverse checks. This is GWB reference infrastructure only, not a joint release gate. Vesper original evaluator/exports remain unacquired, so Vesper semantic execution and joint reference equivalence cannot be asserted or substituted with Wikidata JMD. No Rust, PG or kernel execution.

Shell-only GWB cursor regression executed against the exact committed fixture blob e1792ccfbc6fb50c0047ab55bc7722faa0aa53c0: PASS for bounded restart, terminal replay, mode refusal, interrupted lane recovery, nonvacuous MP hold. Mock driver/CLI/git; not native or proof acceptance. Native issuer guard also protects algebra inputs and refuses reachable non-system SECURITY DEFINER routines. SQL provisioning refusal raises an error, rather than relying on a psql quit argument. No live PostgreSQL or kernel execution.


## Shared signed projection publication and all-producer evidence suffix wake

Move the exact object-coordinate wake from the selected recurrent dispatcher to the common checked projection journal receiver. All existing callers (direct, historical, recurrence, proof reentry) now publish their actual signed outputs and downstream nominations atomically. Include factor and object support through the original token inverse; no guessed factor source-kind or inferred semantic authority. Preserve both before and after target coordinates and skip unchanged revisions. Replace m139 row-local minimum-horizon evidence wake with statement-local actual inserted evidence/region/interface coordinates routed through the existing suffix receiver; m163 global evidence index remains independent. This repairs a concrete transitive propagation edge, not a proof of termination or complete coverage. No PG or Rust execution performed. Existing Vesper acquisition boundary unchanged.


## Original GWB C04 full recorded-reference comparator

Reenter the existing source report capsule/window owners against the committed C04 article inventory pin and the original 106-window book manifest (6,730 parser-job regions). Native reference-page command verifies manifest digest, exact source/parser/consumer and window partition, reconstructs and validates each original capsule inverse, compares input digests and records genuine differences without treating DB failures as mismatches. Bounded pages (1..128 windows) support localized diagnosis; only an actual full-page equality in one repeatable-read transaction pays same-snapshot full *recorded* reference equality. The fixture also verifies the original full article input digest and rejects missing/foreign references. A timeout, changed digest, or differing consumer remains a hold; no historical reference regenerated and no source reparse. These are the old recorded report inputs, not independent semantic proof, whole-world coverage, or joint Vesper acceptance. No Rust/PG execution in this tranche. The Vesper runtime remains external.


## Original reference regression and recurrent re-entry

Source-written regression exercises native full/reference-page equality, changed input, foreign scope, invalid cursor and DB failure against the existing manifest fixture. The original GWB fixture now explicitly permits a new sweep after both prior cursors exhaust (SLR_GWB_NEXT_SWEEP=1), preserving default idempotent completed-sweep observation and the adopted PG campaign. A successful snapshot H9 property query whose value image cannot be represented by the existing typed snapshot decoder now falls through to exact live EntityData instead of permanently holding potentially supported items/quantities. No partial snapshot facts are published; malformed query framing and provider errors still refuse, unsupported live values still hold. No new temporal symbol mapping or semantic claim invented. Tests source-written, not executed; full recorded book comparison may exceed the 85-second fixture stage bound and remains a hold rather than a cross-snapshot completion claim.


## Warm authority upgrade and original H3 producer re-entry

Require the enabled statement-local evidence suffix trigger, exact transition-table binding and receiver call, and absence of the enabled old m139 row trigger in both the install fast path and final integrity check. Prior warm databases therefore cannot silently retain the old minimum-horizon-only wake. Generalize the recurrent native anaphor selection from literal he to the original typed anaphor demand plus exact PRON token and existing source/recency/witness guards. Reuse the original predicate grammar to refuse unsupported participant roles before the native candidate producer writes, rather than aborting a sweep at a missing focus key. The historical named-topic/source-answer policy itself is unchanged. Nonempty exact original planner memberships can now serve a newly registered consumer without requiring a previously manufactured outcome for that consumer; empty first images, unknown owners and prior proof/sufficiency remain held. Tests written, not executed. The original document-scoped binding index still has focus-specific snapshots and must be reconciled for whole-system economical convergence; this does not prove all producer coverage, identity, or world truth. No DB or Rust execution.


## Affected numeric operation traversal through the original recurrence

The native driver now supports dispatch-indexed-affected-recurrent, choosing only published operations with an exact registered pending H3/H6/H9 queue coordinate. It reuses the full nine-phase original operation dispatcher (including H9/MP/JMD where authorized), no extra work table and no global closure assertion. Cursor binds affected/full mode and the existing consumer, campaign, golden head and acquisition authorization. GWB fixture preserves the mode across bounded restarts; SLR_GWB_NEXT_SWEEP=affected selects the sparse article lane after a completed traversal while the original book lane still executes. SLR_GWB_NEXT_SWEEP=1 keeps full traversal for nonnumeric work, including late formal/registration products. Newly reopened earlier operations may require a subsequent affected sweep; held H9 work is not terminal. No runtime proof of convergence, no live PG query cost measurement, no Vesper equivalence. Source only; compilation and tests pending.


Full MP/reference comparisons now run only after both retained traversal lanes exhaust, preventing repeated full book/reference scans during small bounded mutation invocations. Stage JSON validation refuses under conditional callers. Extended restart regression covers sparse restart persistence, refusal of mid-sweep restart and deferral of full audit work; source-written, not executed at this head. Runbook updated. No new schema or acceptance authority.


## Focus-local grammar eligibility and canonical binding inverse

The original predicate grammar depends on the closed region dependency
chart, not all earlier relation rows. Recurrent eligibility now reads the
exact containing sentence/region token chart (source hash, run, document,
PRON, closed region, unique IDs and closed heads) and uses the same original
grammar. The full prefix and canonical relation packet still get checked
by the existing producer before publication. Unsupported roles stay held.
Reopen original relation packets, current focus correspondence, relation
rollback probes, whole-source proof checks and original binding reuse
through the existing canonical PG byte inverse rather than scratch paths;
historical non-generic source fallback remains unchanged. No runtime tests.

The remaining multi-focus defect is explicit in materialize_native_binding_bridge:
the prefix digest keys physical anchors, and every distinct snapshot retires
all other document anchors and supersedes their builds. The pinned original
SensibLaw m009 query is document-wide with limit after accessibility/morphology.
Do not merely drop retirement or filter an already capped result. The next
weld must preserve exact source-anchor identity (including ordered support,
metadata and relation reduction payload), independent focus/snapshot membership,
and original scoped query parity before the cap. A shared physical anchor
is not a shared candidate fibre or semantic admission. Require A-B-A with
distinct prefix scopes, unchanged sibling builds, exact candidate/order and
inverse parity, no duplicated compatible anchor payload, and zero unnecessary
replay mutations. Existing legacy history and original binder must remain
reopenable. This tranche does not yet enable simultaneous active snapshots
or establish transitive convergence. Vesper external dependency unchanged.

Source-written regression checks closed-region focus eligibility against the original full grammar for distinct regions, auxiliary subjects, objects and unsupported pronoun roles. Not executed.

## Explicit original binder scope before candidate cap

The native producer and original binding inverses now pass the exact build snapshot to a scoped lowering of pinned SensibLaw m009, retaining the original declarations, accessibility CASE, morphology intersection, distance/factor order and LIMIT. Both reference and candidate incidence are restricted before ordering or truncation; filtering a capped document-wide result would be incorrect. The original unscoped query is retained for original non-native owners and historical single-chart databases. Additive function installation in the existing binding owner. This is the first executable edge of independent focus membership, not yet stable physical anchor sharing: the existing retirement guard remains until the shared membership owner and all current readers are welded. No SQL or Rust execution. GWB/Vesper scope unchanged.

## Shared physical anchor identity and independent live demand scopes (source-written)

Normalize the existing binding projection: physical anchor identity is bound to the exact run/document/source chart, full anchor metadata and object/token inverse, closure and original relation reduction digest, not the selected prefix. Two narrow incidence relations retain exact immutable scope members and current demand-to-scope heads; the existing factor/revision/span/morphology/constraint and projection owners retain the payload. Compatible demands with the same focus and prefix reuse a scope; distinct focuses can share physical anchors without sharing candidate fibres. Preserve old v2 synthetic factor ordering as an explicit per-scope alias, so equal-distance original m009 tie order and the 64-member cap are not silently changed. The old unscoped binder delegates to the same scoped kernel, preserving original nonnative behavior and refusing ambiguous native/foreign chart use. Check pinned donor policy before replacing its body. Keep retained v2 charts for their original inverses; do not retire siblings or fabricate historical adoption. A superseded demand head only releases its prior scope when no current demand uses it; unreferenced physical anchors retain history. Scope-aware current focus, demand, original reuse and relation inverses now use the common membership projection. Exact document-wide edit selection still explicitly holds if multiple incompatible packet scopes are present. Repeated relation-prefix construction/packet storage, legacy v2 transition authority, schema/ACL deployment and full transitive convergence require further work/acceptance. No local PG/Rust execution. No new semantic graph or scheduler. Vesper source dependency unchanged.

Scope query and inverse now enforce actual reference membership for shared charts, use exact scope cardinality instead of full document union scans, and verify ordered capped member readback. Warm installation checks the new view/function guards. Source-written, not executed.

### Multi-focus reference and replay fixtures

The rollback SQL reference fixture runs pinned m009 against isolated actual scope charts with former factor-order aliases, compares full and capped ordered images and persisted members for A/B/A, and refuses empty or nonshared scopes. The ignored native rollback regression reenters the actual original binding producer A/B/A on two already-materialized actual demands and checks sibling heads/builds/physical identity, no new binding evidence, and zero selected-owner tuple mutations. It is a retained-replay fixture, not initial cold production or full transitive acceptance. Both sources written, not executed; no DB/Rust tools available here. PostgreSQL version and grants for the security-invoker view and guarded binder ABI require local migration validation. No run release.

### Shared prefix fold and warm wake repair

The exact original paragraph/quotation prefix context is now folded once over ordered token offsets, reused by the nominal span and structural anchor producers. This removes repeated scanning from source origin per anchor without changing the nonoverlapping paragraph count or Unicode codepoint coordinates. The scalar wrapper remains for isolated probes. Source regression checks all offsets, out-of-range and negative refusal. Also correct the malformed statement-level native inserted-evidence trigger function dollar delimiter in the existing warm authority SQL; no policy change. Neither change has been compiled or executed. Whole-prefix relation reductions and legacy authority transition remain separate work.

### Exact incremental reduction reuse over overlapping prefixes

The existing native relation-reduction owner now indexes exact producer input and output digests. The original global atom-allocation fold is preserved, including relation ordinal and every atom role, full numeric parser token and original raw parser receipt for all role/head support. On later prefixes, lookup all compatible retained reduction rows set-wise before producing misses; independently reconstruct typed row shape and verify the original retained payload digest and agreement of all matching retained digests. The complete original relation packet and scope identity remain unchanged, question detection remains prefix-sensitive, and detached extended-policy reads may reuse only exactly matching reductions. Legacy unkeyed rows are backfilled only on exact original payload equality during normal publication. Reuse uses the existing payload rows, not a second cache store. This eliminates repeated reduction construction for compatible overlapping prefixes; token/receipt readset, grammar enumeration, scope packet assembly and per-scope payload retention remain costs to measure/eliminate. Source-written only, no PostgreSQL or Rust execution.

### Legacy binding authority transition

Historical v2 fallback now requires an actual completed original reference build on the exact source-bound focus token (or demand's exact object support), rather than any active document chart. Recurrent registered numerical entry checks actual still-supported native binding evidence whose original v2 build, reference anchor or provenance is stale/missing. It records the existing demand-local authority debt once, using the existing suspension trigger and reverse incidence; H6/H9 hold across that predecessor. No negative semantic evidence, proof deletion or invented independent receipt. Candidate-only H3 can regenerate its exact scoped carrier and the existing validity/reconciliation journal retires old atoms; admitted/sufficiency-bearing fibres remain held for their original independent owner. Debt creation enters the existing signed projection journal. This is a guarded source implementation of the legacy transition, not proof-owner revalidation or historical bulk conversion. Currentness of prior accepted authority cannot be paid by structural parity alone. Local DB upgrade and real legacy/candidate/proof-bearing regressions remain unverified.

### Automatic affected numeric recurrence, not traversal-as-closure

The checked identity journal continues to retain every exact input/preimage/context change and withdraw stale licences. Numeric wake incidence now distinguishes actual produced rows (signed horizons, original classes, outcome, target presence) and authority/outside-model gate changes from pure audit/preimage changes; no input-only cycle may self-wake numeric consumers. The original reverse-incidence receiver remains the only wake owner. Native article recurrence carries an advisory per-sweep progress bit from actual numerical, nomination, authenticated admission and H9 receipts; at traversal exhaustion it reopens the existing affected PG operation queue from the beginning when progress occurred. Generic book recurrence likewise revisits its same retained source after actual progress. Each invocation remains one bounded native step; held/no-progress frontiers are not declared globally complete. No new scheduler or queue. This implements automatic numerical resweeps, not universal cross-producer convergence: cross-article/book/campaign late wakes, arbitrary external/formal producer output propagation, and all original H3/H9 producer-specific revalidation still need joint actual GWB/Vesper acceptance. Regressions written for input-only vs output changes and progress discrimination, not executed. No local DB or CI.

### Joint GWB recurrence and formal-source receipt weld (2026-12-05)

The top-level native command router now reaches the existing affected recurrent receiver. The article recurrent progress discriminator also recognizes newly checkpointed JMD inputs, newly retained replay artifacts (not exact replay), and actual focused acquisition completion deltas. Authenticated modern historical-notification replay is excluded from the new-admission count. A sweep containing observed producer progress reenters the full existing published-operation registry rather than using a numeric-only selector that cannot see formal-only work. This is intentionally conservative; no new PG queue or semantic engine.

The existing bounded GWB fixture retains a joint round progress bit in its already-bound traversal checkpoint. On either lane's actual progress, both exhausted lanes reopen for a full registry round. An in-flight checkpoint before each mutation conservatively forces a subsequent joint round after an interrupted invocation even when replay cannot reproduce the original progress receipt. Cursor/budget and original acquisition permission remain unchanged. A no-observed-progress round is only a local observation, not a consistent PG frontier cut, global closure, or release acceptance. External writes after completion still require a fresh observation; arbitrary producer changes, enrichment/MP receipt coverage, formal-only durable scheduling, independent legacy proof revalidation and original Vesper execution remain open. Source regressions include late book wake after article exhaustion, crash-replay uncertainty, formal product vs historical replay, and held acquisition. No real Rust/PG execution or CI acceptance is claimed.

The resumed traversal mode follows the cursor's explicit Boolean `affected_pass`; the sparse command selects only the initial mode. A full producer-triggered fallback therefore remains full across bounded invocations, with a source regression for false/true and malformed cursor values.

### Post-run MP coverage cut (2026-12-06)

Operator reports exact head da106ebb: runtime tests 33/33, native build, recurrent fixture regression and indexed schema installation passed; article/book exhausted with a joint no-observed-progress round and unchanged attempt count. MP n=0, book full same-snapshot reference timeout and missing original positive family/publication remain held. Runtime observations are operator-reported, not reproduced here. Indexed migration can establish a structurally valid empty head; the existing sparse numeric selector does not inventory missing MP scopes. Targeted native `mp-catchup-indexed CONSUMER CAMPAIGN --commit` selects one published sealed operation lacking its exact retained MP source/parser/hash/inventory pin and invokes the original guarded panel writer. It rederives the missing scope each call; no new queue or cache. Empty selection is restricted to eligible sealed operations, not whole-campaign coverage. `mp-source-panel-indexed CONSUMER SOURCE_REVISION PARSER --commit` exposes the existing retained-source panel phase without unrelated numeric/H9 work. Actual panel transitions now count as recurrence progress; exact replay and holds do not. No semantic promotion, reparsing, new source or Cargo.lock edits. Book reference timeout, positive publication, arbitrary durable producer frontier, Vesper and proof-owner revalidation remain open. New source changes not compiled/executed.

GWB fixture now checks actual n>=2, nonempty eligible columns, and owner-count consistency as well as the existing nonvacuous audit guards. Regression sources distinguish a completely empty panel and a nonempty row inventory with no non-universal feature columns. The targeted catch-up command does not automatically retry held/failed scopes or assert global completeness. No new local execution claimed.

### Original book reference economy: bounded parser-support group

The existing same-snapshot reader now prefetches up to 256 contiguous original checked parser regions (four 64-region windows), retaining per-job exact parser product, token/entity, span and original tag validation. Each proper window reconstructs only its original fibre slice, local missing-tag and document-coverage residuals, ordering and counts, and then invokes the unchanged PNF projection and capsule verification. Whole-document/smaller windows retain the prior path. No historical digest, capsule inverse, timeout or transaction isolation relaxed; no parser invocation. For 106 consecutive windows this reduces token/entity retrieval query pairs from 106 to 27, a structural count rather than measured speedup. PNF factor reads and capsule inverse work remain per window. The timeout and digest equality are unverified on the actual book. Group prefetch is bounded by regions, not by a measured memory ceiling.

### Same-snapshot registered frontier and legacy authority owner inventory

Native `inspect-joint-registered-frontier ARTICLE_CONSUMER CAMPAIGN BOOK_CONSUMER` now opens one repeatable-read read-only cut of both consumers' original numeric queue states, registered demand-local authority debt (including admissibility, proof, sufficiency and blocked identity indicators), existing validated consumer-wide formal frontier and article provider/registered work counts. The original candidate-only-authority-absent predicate is observed, never used to clear debt outside the existing guarded producer. No proof revalidation, independent receipt or coverage fabricated. Missing required schemas fail closed; bounded debt/formal inventory refuses rather than silently truncating. This supplies an observed-owner cut, not the complete arbitrary producer frontier: typed H9 states, external jobs/leases, late dependencies and current authenticated proof decisions are not exhaustively classified. Separate invocations cannot establish durable quiescence. Actual DB execution remains outstanding.

The sequential reference receiver additionally bulk-opens original PNF batch metadata and factor products within the same four-window group, in existing 128-batch load slices. Each original window still filters exact region occurrences, checks the statement span, authority flags and parser-receipt binding, recomputes local ordered batch indexes and full capsule digests independently. Ordinary selective readers retain the old per-window path to avoid an unrelated future region widening their failure scope. This reduces repeated batch-loader statements but retains all historical comparisons. No actual performance or parity acceptance measured.

### Original positive GWB publication cut

The positive specimen is `artifacts/gwb/multiview-native/gwb-office-query-candidate-cohort-v1.json`: en served [93,99), simple was [85,88), es ejerció [147,154), all with original explicit revision/parser/source digests. The separate `gwb-native-view-inputs-v1.json` inventory is the negative control (served [211,217), flew, graduarse), not a positive donor. Original `tools/run_gwb_multiview_closure.py --stage numeric` and native stage already use checked inverse, bounded prefix, packet and readback owners. New native `publish-checked-relation-prefix-step SOURCE_REV PARSER_RUN SOURCE_SHA256 START END LITERAL --commit` composes exactly those owners: uniquely discover the original checked predicate, run at most one 64-sentence prefix slice, require exact parser receipts and drained scoped jobs, publish selected prefix and reopen exact persisted packet. Each transition uses existing guarded owner transactions. A timed-out invocation can leave a committed prefix or packet; next call reopens original state. This is candidate-only chart production, not a new family, proof, or independent authentication. Existing product-cut consumes original positive/negative specimens and still requires transferred exact indexed receipts, actual governed access and independent pair locators. No live database or authority credentials here; positive family and separate book publication remain unexecuted. The previous mention of missing chart pins from the negative inventory must not be read as evidence of the positive chart's live state.

### Exact legacy authority debt handoff

`inspect-native-authority-debt CONSUMER DEMAND_ID` now binds a read-only original owner readset, not just Boolean indicators: registered source intervals (including all registered sibling consumers), full bounded original admissibility events and latest records, frontier proof rows, sufficiency history, open-world state, blocked identity fibres, unsupported H3/H6 atoms and exact matching historical guarded query licences. An unregistered demand refuses. Row limits refuse overflow. No inferred proof locator, no cleared debt. `revalidate-registered-query-licence CONSUMER LICENCE_REF --commit` routes an explicitly chosen original guarded licence to the existing independent proof/domain revalidation owner and may withdraw it under that owner's existing rules. This is not a debt-clearing operation. The original authenticated numeric admission probe refuses suspended authority; do not temporarily remove debt to make it pass. Legacy admitted witness, frontier proof, closed-world and sufficiency successor reissuance/withdrawal still require their actual independent owner and a guarded transition that does not reactivate stale history. No live authority receipt supplied or revalidation executed.

The bounded GWB fixture now invokes the same-snapshot registered-owner cut after terminal reference observations. Validated readback records the distinct `registered_owner_cut_observed` and `numeric_queue_empty_at_cut` fields, with explicit holds for live numeric work, authority debt or observation failure. The stronger `consistent_pg_frontier_observed` and global acceptance remain false until the complete producer cut is covered. The source-only shell mock distinguishes exhausted traversal from a later observed pending queue. No real PG cut or shell regression executed here.


### Executed GWB cut and remaining MP source inverse (2026-12-06)

Operator-reported at da106ebb: 33/33 runtime tests, native driver/CLI build, recurrent regression, schema installation, exhausted article and book sweeps, joint no-progress round and unchanged attempt count. The committed 5d5c1b44 book receipt records 6,730 regions / 106 exact windows within one read-only snapshot. The positive cohort receipt records English, Simple English, Spanish, 3 sources / 6 directed comparisons, family relational-family:sha256:78ec2939b1c61fbacde673a58d673c296e3c69bdb9f26a03380b643493c4d1de, smaller context capsule and zero capsule residual. Operator reports consistent registered cut with no pending numeric work and no authority debt. These receipts supersede the earlier book timeout and absent candidate family, not the absent independent signed pair evidence. The observed MP n=0 is unpaid. No live DB inspection by this change.

MP catch-up now selects the union of exact published sealed native campaign steps and the existing published provider-workset representation path. It does not pretend that adopted archival route incidence constitutes native sealed deltas. A matching scope pin with no retained rows and nonempty original batch inventory cannot suppress re-observation. The new read-only mp-audit-source-indexed CONSUMER SOURCE_REVISION PARSER command compares original checked batch IDs against the exact retained scope, reports missing/extra rows, and requires nonempty equal keys; it does not claim feature-value equivalence or whole-campaign coverage. The direct registered-source MP leg now uses the existing original full checked batch projection, source/parser/digest binding and indexed panel transaction without the unrelated name-demand scan. No alternate feature policy, no reparse, no campaign reset. This repairs concrete selection and redundant work defects, not proof that the actual zero panel is fixed; the exact live cause and full book MP runtime remain to be tested. No Rust, SQL, CI or live issuer execution performed in this tranche. Vesper original evaluator remains external.


### Grouped original MP population and independent feature inverse

Direct registered-source panel now reuses the validated 256-job original parser/reference group and checked PNF batch loader. Each region token inverse, original region batch coverage, exact global batch inventory, global batch-ref order and original predicate row indexing are checked before the existing indexed moment transition. No window-local digest is substituted for the original full inventory; the same original full batches/answers digest is recomputed in global order. No graph publication or name-demand scan. Source-level mp-audit-source-features-indexed recomputes original feature sets in a single read-only snapshot and compares every retained row (including missing, extra, changed features, original inventory pin and row digests). Nondegenerate consumer panel is reported separately; the existing full indexed audit still verifies panel/postings/frequency/transpose. No actual PostgreSQL/Rust execution; book grouping bounds parser load but full inventory assembly remains in memory. Original source feature equality is not a calibrated MP null, world truth or whole-campaign coverage.


### Direct authenticated pair discovery for the retained positive family

Native relational-family discover-reciprocal-referee-pairs FAMILY QUERY nominates original independently issued direct pair receipts in the existing protected formal.referee_receipt store, reopens the authenticated source-bound receipt and exact current family/revision/observation/comparison/answer binding, and distinguishes already paid from exact independent receipt awaiting guarded payment. The unpaid branch checks the existing open formal demand, original independent receipt discovery and exact locator. Missing or ambiguous pairs hold; no signs inferred from candidate observations, no transitive pair licence. GWB year/day query harness defaults to discovering already paid locators when no explicit locator file is supplied; retains pending payment inventory and the exact used locators. The original guarded payment receiver remains mandatory; this does not issue a theorem, register a missing demand or confer proof authority. Existing controlled multilingual evaluation remains a candidate handoff. No live DB or kernel execution performed.

### Original multilingual independent proof source production

At 91cf067d, original positive family and 106-window book reference remain paid at their reported run head; MP population and source-feature equivalence still require actual PG execution. The independent indexed JMD issuer is not a multilingual pair issuer: its preparation route currently consumes sealed indexed entity work. The original Lean donor `Wikidata.Slr.GwbMultilingualOffice.exactPairAnswer` already proves the bounded direct answer given original full-lead and selected predicate checks. Native `relational-family prepare-gwb-office-pair-proof-sources FAMILY` now reopens the current original positive family, canonical text bytes, exact original source revision/parser/predicate pins and current comparison coordinates in one read-only serializable scope. It produces three reusable original-source witness modules and six direct pair theorem source modules; full source strings are taken from PG, not caller answer JSON or fabricated lead text. Source and bundle hashes are candidates, not a registered formal statement digest. Year pairs prove positive/positive; day pairs prove explicit Option unavailability where appropriate. Source witness proofs use kernel `decide`, not `native_decide`, so the existing independent axiom policy is not bypassed. Actual elaboration, kernel reduction economy on full canonical texts, independent statement/registration binding, regenerated source readset under the isolated issuer, and issuance are outstanding; no proof or receipt asserted. Do not treat this preparation bundle as an issuer capability or receipt. Retain Vesper V0 external source hold.

### 2026-12-06 — original pair source DAG and protected checker weld

The three original GWB source witnesses and six direct year/day pair theorems now lower into the existing content-addressed JMD factored executor, with only leading generated imports rewritten. The expected bounded pair proposition is independently reconstructed from the original fixed proposition constructor and type-ascribed by the existing structured Lean declaration observer. The protected diagnostic `jmd-check-gwb-office-pairs FAMILY GOLDEN_HEAD GOLDEN_ROOT` regenerates current PG source preparation under the existing issuer/environment fence, checks the DAG through the existing bounded executor and reopens the source preparation afterward. It does not register demands, publish checked products, issue receipts or pay proof. Entity issuer product/application coordinates remain entity-specific: do not pass GWB work through that admission path. Remaining: exact registered pair obligations and canonical statement preimages, checked-product retention/reuse and guarded source-bound receipt issuance, authenticated application and recurrence. MP population/feature/panel acceptance and original Vesper V0 acquisition remain mandatory; no full-product G0–G5 gate is closed. Source-written only, no local PG or Lean execution.

#### Exact protected issuer access boundary

The source audit found an actual deployment incompatibility: `prepare_gwb_office_pair_proof_sources` calls `require_operator_scope`, which requires membership of both the exact scope and consumer roles, while `provision_independent_jmd_issuer.sql` currently refuses any role membership for the issuer. Its existing SELECT grants also omit the relational family, acceptance selector/consumer, checked PNF/parser and S29/INV read dependencies. Do not bypass the operator gate or grant broad write access. The next authority weld is an explicitly administrator-authorized, read-only scoped membership/ACL closure, checked across all reachable roles and affected schemas, while the independent protected receipt append role remains separate from demand registration/payment. Reuse the exact existing role naming and currentness checks; do not substitute caller-generated manifests for independent regeneration.

The formal bridge's `persist_formal_demand_tx` requires existing legal_controversy.proof_obligation and algebra.factor_revision coordinates; `register_formal_proposition_preimage` already retains exact canonical statement bytes atomically with registration. The relational family currently materializes semantic.investigation_acquisition_obligation, not automatically an existing formal proof obligation. The original pair/query-to-obligation/factor correspondence must be derived and registered explicitly, not guessed from proximity or an unrelated reviewed factor. Existing entity issuance is not interchangeable: it enforces jmd-recorded-premise-v1, a single Wikidata revision and sealed entity work. Preserve both source revisions and the exact answer/both directed comparisons in the original reciprocal binding. These are outstanding source implementation obligations, not user-run tasks. No ACL was modified or independent receipt issued.


### 2026-12-06 — original six-pair registration, independent issuance and authenticated recurrence

Source implementation at `61877ef0`: exact scoped issuer grants (`dce82ec9`), typed nonlegal demand anchors in the original bridge with legacy FK preservation (`f338aa8f`), canonical statement preimages and six-pair registration (`ca26b4cb`), common protected checked-product publication (`e8869521`), bounded independent issuer and product reuse (`b4b20252`), guarded whole-cohort payment and both affected query frontier recomputations (`61877ef0`). No extra proof store or alternate executor. The independent operator protection export now includes source-pair rows and a separate global open pair commitment; the legacy single-pair entrance refuses typed pair receipts. This is the bounded original positive three-view/year-day specimen, not generalized successor-family proof discovery.

Original donor: Lean PR #125, `a475ce57cab069f624d07d9f6cf4ef07bfd71d2b`, `Wikidata.Slr.GwbMultilingualOffice.exactPairAnswer`. Reuse three original source witnesses across six pair declarations. Exact current registered demand, source bytes, product identity, isolated issuer and guarded consumer application are distinct. Day unavailability is not denial; no semantic authority, claim truth or legal applicability is promoted.

Acceptance remains unpaid: exact-head Rust build; migration and legacy FK negative controls; scoped issuer ACL deployment and refusal controls; six real independently checked receipts and compiled byte readback; guarded 6/6 payment; unchanged replay zero new checks/payments; affected year/day query output equivalence; native MP population and source-feature equality for original three views and book; nondegenerate full panels; actual Vesper evaluator V0 and integrated original producer run. No local PG, Lean or Rust execution performed here. Full G0–G5 remains open. Do not request a partial tranche as integrated acceptance.
