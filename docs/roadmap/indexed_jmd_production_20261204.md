# Indexed JMD replay — first production cut (2026-12-04)

Source-written; compile, golden Lean and PostgreSQL acceptance OPEN. No CI.
Original JMD mathematical owner: the pinned `dashi_lean4/tools/JmdAllPropertiesRunner.lean` and its JMD modules. SLR owns only source transport, exact report inverse and candidate checkpoints. No new Wiki semantics or ITIR runtime.

The indexed campaign can explicitly replay one sealed entity readset from a published acquisition, without loading the legacy world state. The existing original EntityData fetch/parser pins the RDF checkpoint's QID and revision; the existing report inverse checks every original statement, rank and scope. PG reuses immutable campaign byte storage; the two new derived checkpoint indices store input and report digests. Input is checkpointed before invoking Lean. Exact checked/held reports are reopened and revalidated; transient failures retain local attempt logs and are retryable. Cache sharing is same-consumer across campaign/operation, not yet cross-consumer. Concurrent duplicate computation is possible; conflicting publication is rejected. No automatic formal admission, source alignment, truth promotion or completion claim.

Explicit commands (after existing candidate schema, on the native Linux operator):
- `recursive_world_campaign ROOT jmd-install-indexed --commit` (explicit schema install)
- `recursive_world_campaign ROOT jmd-replay-indexed CONSUMER CAMPAIGN OPERATION QID GOLDEN_ROOT GOLDEN_HEAD --commit`

The Lean process is bounded to 75s plus 2s kill grace; git checks bounded separately. The overall multi-phase command is not certified as a 90s wall-clock operation; network and PG phases have separate bounds. A future scheduler should split phases and use the existing 90s outer checkpoint policy. Cache is an untrusted local execution observation until independent authentication, even if the report inverse passes.

Remaining controlling work: automatic demand-to-entity selection using original live registered residuals, source-local pending/lease/retry indices, exact archived input/replay reuse, cross-consumer deduplication, recursive property/linked-entity acquisition and expanded JMD typed semantics, independent authenticated referee publication and existing registered-work wake, selective invalidation/reentry, original exact-head workload acceptance. Do not request a production run before these welds and native acceptance gates are source-ready.

Acceptance fixtures required: sealed versus unsealed/foreign entity, exact raw JSON mismatch, rank/report tamper, missing/changed golden head, timeout/retry, reconnect after input checkpoint, exact report reopen with zero Lean calls, competing artifact conflict, cross-revision separation, no formal payment or licence from cached replay.

## Registered source-work dispatch (2026-12-04)

Source-written. The operation-local plan reads the original sealed registered-work rows, validates immutable nomination hashes, batch-reopens actual open formal demands and compares all original coordinates. Only explicit `target_prover = "jmd"` routes (this is a new explicit opt-in convention; existing generic Lean demands are not silently reclassified). Exact `wikidata:QID:oldid:revision` source references are grouped into reusable entity jobs with all consumer demands retained. The sealed RDF provider record is revalidated before each dispatched acquisition/replay. Split acquisition and replay commands perform at most one external unit per invocation. Existing replay caches are marked reopen rather than scheduled indefinitely. No new schema beyond prior checkpoint indices; no referee issuance or numerical payment. Missing revision/provider, closed work, other prover and mismatched pin are held, not guessed. Scope is existing operation nominations only, not consumer-wide live frontier; demand registration and source publication timing matter.

Commands: `jmd-plan-indexed CONSUMER CAMPAIGN OPERATION GOLDEN_HEAD`; `jmd-dispatch-indexed CONSUMER CAMPAIGN OPERATION GOLDEN_ROOT GOLDEN_HEAD --commit` (driver ROOT prefix as above). Dispatch has no durable claim/lease, no fairness across held or retry-failed jobs, and does not yet handle exact historical readback of cached jobs automatically. The phases still require outer 90s process enforcement; phase termination during Lean before report publication can require replay. Native/PG acceptance remains open. Next: fair persistent source-local cursor/claim and exact independently generated demand-bound proof statements; existing authenticated referee publication and wake; missing linked property acquisition and selective MP. No CI or production execution.

## Independent referee receiver

Added explicit `jmd-referee-indexed CONSUMER CAMPAIGN WORK_REF --commit`. Reuses the original sealed registered-work inverse, open-demand loader, read-only independent referee discovery, strict authenticated formal evidence persistence and registered wake in one serializable transaction. Missing receipt holds; invalid/ambiguous/writable referee store fails closed. No JMD report is promoted to kernel-certified proof, no receipt is minted by SLR. Any nomination mismatch or wake failure rolls back formal payment. No numeric coverage checker is supplied by this command: existing wake outcomes retain numeric holds. Actual original JMD demand-specific theorem generation and independent issuance still outstanding. Source-written only; no runtime acceptance or CI.

## Demand-specific source production — exact original item and qualified-year premises

Golden Lean PR #125 commit [3fd59cb6](https://github.com/chboishabba/dashi_lean4/commit/3fd59cb6536490370b36e669236a90f1417755c4) adds source-relative premise constructors directly to the original GwbWorldGraphProof owner. Existing JMD property and same-row qualifier witnesses are reused; no new ontology. New explicit convention: target_prover=jmd, statement_language=jmd-recorded-premise-v1, requested_result_kind=formal-proof. Statement digest is sha256: + SHA-256 of serde serialization of the typed Premise enum (fixed field ordering); only a matching preimage is admitted to generation. No digest inversion or reinterpretation of legacy reviewed-pnf statements.

`jmd-compile-indexed CONSUMER CAMPAIGN OPERATION WORK_REF GOLDEN_HEAD STATEMENT_JSON --commit` reopens actual registered work, sealed source pin, exact original input and validated all-properties report. Generates immutable-by-convention content-addressed candidate Lean source and manifest under campaign root. Full exact original JSON is escaped into the source, not a caller theorem or a manufactured reduced snapshot; the original Lean constructors must prove the specific premise by kernel reduction. The generated source uses by decide, not native_decide, and axiom print. Lean parser/reduction performance and compilation are NOT verified; if reduction fails, hold and implement a proof-producing exact parser/constructor path rather than trusting native computation. The current proof-owner pin is exact 3fd59cb6; newer heads require review/repin. Source generation is not referee issuance or authenticated evidence. Actual operator registration of typed statement preimages, automatic generation from registered typed storage, independent publication, retry/fairness, expanded ontology and recursive acquisition remain open. No CI, lockfile edit, local execution or acceptance claim.


## Storage and proof-product factorisation (2026-12-04)

The same exact inverse boundary governs PNF representation, typed proposition reopening,
JMD execution reuse and future Vesper claim bindings. Preserve original JMD mathematics
and Vesper ownership; DASHI owns formal/geometric extensions, SLR native persistence
and execution, and the independent referee owns proof admission.

Extend the existing native corpus storage budget (not a second telemetry system).
The inspected relation-role subtotal distinguishes known PNF, parser support,
canonical payload allocation and unclassified bytes. Unknown includes possible
shared representation dependencies, historical payloads and proof state; it is not
an infrastructure-only remainder. Existing whole-local-relation total and canonical
denominator are retained. These are diagnostic ratios only: exact original artifact
denominators, full dependency-closed role classification (including partition
ancestry), physical scoped acceptance, and external archive accounting remain open.

A typed proposition preimage must be reopenable through the original PNF/proposition
owner, with language/version and exact digest checked. A digest alone is not an inverse.
Reuse immutable source and compatible replay/theorem products across consumers,
but retain individual demand, dependencies and independent admission coordinates.
Vesper claim anchors are source coordinates, not a separate proof authority.
No new proof semantics, storage migration, source omission, kernel receipt or
production acceptance in this tranche. Native source edits are not compiled or run.


## Consolidated formal proposition inverse (2026-12-04)

Source-written; acceptance OPEN. The shared registered demand owns the consumer, proposition, statement language and digest. Canonical raw-SHA-256 statement preimages now reuse the existing immutable consumer-scoped campaign byte owner; no new table, duplicate proposition inventory or new proof authority. `register_formal_proposition_preimage` registers demand and bytes in one serializable transaction through the original bridge; `retain_formal_proposition_preimage` hydrates an existing open demand; `load_formal_proposition_preimage` reopens exact bytes under the live scope. Existing schemas must already be installed. Reviewed-PNF factor digests are excluded from this raw-byte inverse; their own factor inverse remains a separate outstanding weld.

JMD `prepare_indexed_candidate` is now a reusable runtime library function, with the example retaining argument parsing and candidate file publication. `jmd-compile-indexed CONSUMER CAMPAIGN OPERATION WORK_REF GOLDEN_HEAD --commit` can reopen a registered preimage without external JSON. The previous optional STATEMENT_JSON form is a compatibility hydration path only: canonical typed encoding, exact digest and original source/replay inverse are checked before retention. Missing preimages hold; no inference from hashes, no fabricated source or independent proof admission. Initial typed registration from PNF remains open; generic factor-to-proposition decoding, global access-aware product deduplication, exact-head compile/PG tests and referee execution remain unpaid. Candidate files remain individually published, not yet atomically grouped.

Acceptance: exact byte roundtrip; whitespace/key-order tamper; foreign consumer, language, digest, closed demand; transaction rollback and no duplicate byte write; same operation source/replay; typed source-relative kernel and independent admission. No CI or operator run requested.


## Registered nomination incidence preservation

Source-written correction: unique formal-demand IDs now drive the existing batch inverse, while each distinct source-publication work reference retains its own nomination. No silent overwrite of multiple nominations per demand, and no duplicate demand IDs sent to the strict batch loader. Exact repeated work coordinates deduplicate, conflicting duplicates fail closed, and job incidence retains the nominated source revision. Existing 4096-row/entity bounds remain; an additional explicit 65536 retained nomination incidence cap rejects oversized expansions without truncating them. Durable fairness, revision-selective provider dispatch, and exact-head PostgreSQL acceptance remain open. Unit fixture source-written; not executed.


## Historical reviewed-PNF inverse (common producer cut)

Source-written, not executed. The original reviewed-PNF writer and new read-only inverse now share the exact length-framed factor-revision encoding; persisted revision replay checks its digest as well as its coordinates. The native `reopen_reviewed_factor_proposition` follows the actual open obligation/residual/fibre -> reviewed evidence -> original review, source/span, graph/factor revision, source statement and original candidate batch, including the existing shared product inverse. It recomputes the registered factor preimage and original statement ancestry/digest without storing another proposition payload. It is specific to the existing reviewed-PNF/legal evidence ancestry; it does not claim a general semantic or theorem-text inverse or translate reviewed-PNF into JMD. Missing or changed coordinates fail closed. Generic typed factor-to-premise adapters and independent kernel verification remain open. No new schema, lockfile, CI or execution.


## Source-derived typed JMD preimage recovery

Source-written. For an already registered jmd-recorded-premise-v1 demand lacking canonical bytes, the native candidate compiler now reopens only compatible ready jobs and their exact original input/report inverse. It selects direct item-property or same-row qualified-year candidate coordinates against the existing digest, roundtrips the typed encoding and invokes the original Lean source compiler. No new demand is inferred; no arbitrary hash inversion or proof claim. Year coordinate extraction is candidate-only; the Lean owner checks all semantic conditions. No additional byte-cache write for source-derived preimages. Explicit compatibility hydration remains available; unsupported, absent, ambiguous and over-budget cases hold. Operational caps: 16 ready entities and 16384 total original report rows; per-job network/PG/outer-clock bounds still require the scheduler. Complete direct/derived property coverage, generic PNF semantic adapters, atomic bundle publication, durable fair execution and independent kernel/referee acceptance remain unpaid. Two pure source fixtures cover exact digest selection and no cross-row qualifier assembly; not executed.


## Signed source selection common owner

The shared scoped-source selection receipt now distinguishes predecessor-only, successor-only and both-revision open formal incidence. Reopening the current selection refreshes direct incidence for late registration. These are nominations only: query/policy binding and independent referee currentness remain separate. The existing signed evidence fibre supports exact in-memory withdrawal without collapsing conflicting or repeated support. See the controlling world roadmap. Source-written only.


## Bidirectional reviewed-PNF registration

The original Mabo-compatible demand constructor is now native bridge-owned. PG reverse registration reuses the same reviewed-factor inverse in one transaction before persistence, deriving original source/factor/digest coordinates from the actual obligation and residual. This is the reviewed-PNF route, not an automatic JMD/Vesper typed obligation constructor. Source-written; acceptance open.


## Targeted versus comprehensive execution; recovered proof-search donors

Known canonical typed premises now generate from the sealed original EntityData directly. Unknown preimages retain the comprehensive original replay inverse. Candidate receipts distinguish these paths, recheck registered nomination/input identity and mark execution dependency completeness unpaid. All-property report digest is null on the targeted path; consumers must not interpret null as comprehensive coverage. Original Lean proof-owner head and constructors unchanged. The existing scheduler now supports exact multi-gap Pareto coverage; native dispatch/calibration still open. See controlling world roadmap for original FRACTRAN/JMD, Aristotle/DA51, Ibrahim, trace, zkperf/zkSEC and dependency-derived Pareto owners. Source-written only; no compile/kernel/PG/CI acceptance.


### 2026-12-04 — operation-local entity fibre preparation

The native JMD owner now exposes a bounded one-entity batch of exact registered work references. One sealed original EntityData reopen; one preimage lookup per distinct demand; one optional validated comprehensive replay; one hash-indexed traversal of the requested missing premise digests (same candidate extraction as the historical single inverse); at most one generated Lean source per distinct canonical premise, content-addressed source bytes and separate work receipts. No report required when all typed preimages exist; missing/other-source premises remain held. Recheck original provider, nomination, input/report identities before returning. The existing campaign wrapper exposes jmd-compile-indexed-batch and atomically publishes the immutable directory via staged rename and exact replay verification. Operational limits: 64 work references, 16384 inverse rows, 64 MiB generated-source total. This is consumer-scoped preparation, not cross-consumer cache or kernel sharing. Distinct generated theorems still embed original EntityData and may independently reduce it; actual timing/storage economy, kernel/referee, scheduler dispatch, complete dependency currentness, persistent signed withdrawal and full acceptance remain open. No new tables or lockfile. Source-written regression compares batch and single inverse, not executed.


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


## Vesper prover — priority correction (2026-12-04)

See [JMD Vesper original prover acquisition and production weld](jmd_vesper_prover_20261204.md). The target is the original producer, evaluator, proof object and semantic checker, not further Weierstrass or supersingular proof work. The original public Vesper tree exposes examples and documentation only; archived Hesper UI shows structural validation and export controls but not executable implementation. Source acquisition and original proof-object specimen gate native invocation; no invented ABI or proof promotion. Preserve the existing Wikidata producer independently and reuse the formal bridge only after source-specific producer contracts are recovered.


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


## R1 source acquisition geometry audit

Source-written: audit-indexed-mention-geometry CONSUMER CAMPAIGN reopens the
current scoped PG workset and the original full page-demand producer, groups
exact literal/language keys, compares the complete immutable search seed and
reports repeated occurrences, lexical-only witness keys, parser entity and
named shape incidences. Categories can overlap; lexical-only is a witness
classification, not proof of irrelevance. No provider, no writes, no workset
reset, no omission authority. Original nominal span producer deliberately
includes lexical nouns; do not silently replace its exhaustive candidate
search coverage with a named-entity-only policy. Need explicit alternative
coverage and retained unresolved residuals before any such scheduling change.
Current-head compile, PG audit and retrieval benchmark not executed.


## P0.1 source-local representation independent of discovery (2026-12-04)

Source-written `represent-indexed-source CONSUMER CAMPAIGN --commit` reopens canonical active workset, packet and render from PG; original full native source-report producer validates parser coverage and publishes sealed source-local candidate incidence (events, name/predicate incidence, original explicit links, observed page subject) with empty external ledger, no external request or authority. One new immutable operation-to-delta incidence binds original mention inventory digest/count, exact search quotient and direct subject seed to the existing workset in the same serializable transaction. All keys and completed results remain untouched; no terminal failure or missing search becomes evidence of absence. Repeat command reopens retained binding; full original external publication remains separate and still requires exhaustive workset completion; no campaign head advance, no independent proof dispatch claim. Existing source-local graph readers can use the sealed incidence, but campaign selection/registered formal work is still tied to full step. Explicit existing install-indexed-pg migration required once. Next: demand-directed key selection, signed incremental external incidence, decouple campaign head and registered work from discovery, durable revision coordinates and shared access-controlled acquisition; no runtime/CI execution. Preserve operator-tested 2221/3742/50200 baseline and existing workset. Proposed provider-relative ratio <=1.10 on equivalent coverage/cache/provider conditions complements, not replaces, post-parser <=10% and storage economy.


## P0.2 exact formal-event acquisition focus

`plan-indexed-acquisition-focus CONSUMER CAMPAIGN` derives an explicit read-only search frontier through original open formal demand/event dependencies, the sealed source-local participant/name inverse, and exact original mention inventory digest and seed membership. `retrieve-indexed-focus CONSUMER CAMPAIGN --acquire MAX_STEPS MAX_SECONDS` executes only those pending search keys through the same bounded stream/CAS and retains original entity nominations; unselected keys remain pending, never completed. No lexical exclusion or inferred identity. Empty/unanchored focus is not closure. This is direct event-incidence focus against adopted residuals intersected with live formal demands, not universal residual sufficiency; missing anchor, late formal registration, dynamic residual inventory and targeted entity follow-up remain open. The plan is rederived per focused slice, not yet an incremental persisted dependency index. Existing full exhaustive runner remains available; no automatic narrowing. No local execution or CI. Source-only publication does not yet advance campaign head or trigger sealed registered formal work. Next weld: separate active discovery from source-step head and durable scoped revision acquisition.


## Source-local registered formal work (source written)

Migrate the existing immutable registered-work FK from the campaign step to
its acquisition, guarded by either the original sealed published step or the
new sealed source representation with current acquisition/head binding at
insertion. Existing work identities survive final discovery publication;
new demand rows only are inserted. Source representation transaction nominates
open registered demands; explicit represent-indexed-source replay performs
late-registration catch-up while active. The shared sealed-anchor view is
used by generic wake and JMD planning; independent authenticated live-demand
checks remain unchanged. JMD entity preparation still needs the original
sealed step-provider readset: no early proof execution or payment inferred.
Explicit schema migration required. Full independent campaign advancement,
post-publication enrichment, durable changed-output propagation and global
late-registration scheduling remain outstanding. No Rust/PG/CI execution.


## M1/M7 conformance: reuse independently completed provider products in JMD

Existing investigation_acquisition_store is a typed REL-comparison sidecar (requires actual persisted comparison/residual), not a generic Wiki workset replacement. Preserve its owner; no invented REL comparison. Use existing completed operation-local provider key as independently sealed input incidence, with explicit immutable completion trigger and derived view unioning original final step provider rows and representation-bound completed entity rows. No new store/table, no authority. Exact JMD pin digest unchanged across early/full publication; planning, dispatch and admission check demanded QID/revision and raw digest, hold missing/failed/different revision and conflicting compatible pins. Legacy explicit replay requires unambiguous pin. Correct malformed source representation dollar quoting still present at cb3b40a8. Explicit existing install-indexed-pg required. This removes exhaustive discovery from compatible JMD input preparation, not from missing historical revision acquisition; latter must be routed by actual demand, not latest substitution. Source-written, no local compile/DB/CI. Original workset unchanged. Candidate lookup still consumer scoped; general shared acquisition and actual independent issuance unpaid.


## M1/M7 conformance: independent source head and discovery debt

Explicit `advance-indexed-source CONSUMER CAMPAIGN OPERATION --commit` reuses the original source-step CAS, exact acquisition/source binding, sealed representation delta and route nomination owner. In the same transaction it records the source publication and a one-time step reference on the existing workset. No new table or synthetic exhaustive readset. Historical replay never rewinds head; original discovery keys, completed digests, counts and attempts unchanged. Derived discovery-scope view allows current acquisition OR an exact source-only published operation (not arbitrary stale predecessor); the existing record/CAS, focus membership, inspect and batch readers share that scope. `inspect-deferred-discovery` lists retained operation-scoped debt, `resume-deferred-discovery ... OPERATION --acquire STEPS SECONDS` resumes through original bounded stream even after head advancement. Current active selector remains restricted to unpublished source slots; original exhaustive comparator remains available for operations not early-advanced. Explicit early advancement, not automatic runner adoption. Enrichment publication, selective deferred focus CLI, automatic live dependency dispatch and independent external coverage closure still required; exhaustive comparator cannot subsequently republish same source step. No compile/SQL/live DB/CI. Operator run hold retained.

Source review correction: literal PostgreSQL dollar delimiters restored and checked in fetched source, shared workset header guard preserves seed/binding/membership identity and one-time publication marker; source-only replay reads immutable step metadata, not full parser/render, and does not call sealed external readset proof. Reuse exact original event validator on old representation advance. Explicit deferred focus plan/stream uses same original operation and focused search-to-entity image. Late registered source work can be nominated on exact source-only published operation by existing sealed-anchor owner; live demand and independent proof checks retained. No new table. No execution; schema migration compatibility and view privileges need operator acceptance. Current source-only operation remains distinct from exhaustive discovery closure, and downstream enrichment publication still unpaid.


## M1 recurrent acquisition: persistent terminal-search enrichment receiver

One narrow incidence maps a terminal search and its exact immutable entity readset to the existing candidate delta. The serializable original publisher verifies source representation seed/binding, completed workset digests and source-only step anchor, seals new incidence without changing the source head or claiming discovery exhausted, and updates original route origins/depth/epoch. Indexed campaign neighbourhood includes these independently sealed contributions. Completed records reopen directly by retained digest, not mutable pointer. Existing provider and graph bytes unchanged. No new scheduler. Native typed producer/dispatch to follow in the same tranche; no local execution/CI. Failure or zero-hit contribution is bookkeeping, not a semantic absence proof.

Native `publish-deferred-enrichment CONSUMER CAMPAIGN OPERATION MAX_SEARCHES --commit` reuses original live formal-event focus, selects up to 32 completed unsealed searches, checks exact original pages and terminal QID image, and holds searches with missing entity completions. Reopens original immutable acquisition/render from PG, filters the original mention inventory to selected search keys, and uses the original typed mention/RDF fold and serializable source-report publisher. Exact completed search/entity digest incidence is sealed atomically with graph and route updates. No provider I/O, parser worker, new source step or proof authority. Readset includes terminal failures, never interprets failures as absence; partial search failures preserve available checked hits. New incidence is campaign-visible through existing bounded neighbourhood. This is one incremental producer, not total affected-consumer convergence: currently full source report and focus are reopened once per bounded enrichment batch; earlier incomplete search groups may hold later work in the fixed selection window, no partial-page or standalone subject enrichment, no signed withdrawal or complete discovery coverage acceptance yet. Source-written only. Preserve run hold; no compilation, database execution or CI.

Final readset hardening: moved original EntityCheckpoint wire type (unchanged fields/serialization) from example driver into native Rust bridge, reused by both. Enrichment publisher derives exact digests and entity image itself from borrowed original immutable bytes; no independently supplied ledger/readset mismatch. Pure source regression checks terminal failure, wrong language/key and unrelated entity rejection. Existing preflight enumerates new relations/views and physical allocation audit includes actual representation/enrichment incidence. Tests not executed; no CI or live DB. Operational runner remains held pending integrated acceptance and remaining M1/M7 obligations.


## Pre-run C: automatic exact independent application discovery

Native jmd-admit-indexed-available MANIFEST WORK_REF --commit derives the compatible checked-product digest from the existing protected formal.referee_receipt store, after revalidating the exact current preparation. It requires unique digest, exact work/demand/candidate/readset, original privilege fence, original full authenticated receipt/axiom/product/application checks, and original guarded wake in the same serializable transaction. Absent application remains held; ambiguous/foreign receipt refuses. Existing explicit digest path unchanged. This closes operator-supplied digest selection, not independent issuance or cross-demand application authorization. A shared checked proof still requires a distinct independently authenticated application for each demand. No new store or privilege; no execution.
