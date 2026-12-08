# Indexed P0 local diagnostic runbook (source-written; not executed)

Do not run the legacy full acceptance comparator. No CI, acquisition, parser
workers or destructive migrations. Use the operator's private existing PG
connection and exact adopted campaign identifiers. Do not infer scope from
filenames or create a fake campaign to pass.

## Build and scope

Pin SLR_EXPECTED_HEAD to the exact reviewed checkout. Set SLR_BUILD_ROOT to a
private directory outside the checkout. The source archive is exact-head;
the offline locked build uses the existing local toolchain/dependency cache.
Re-run the same build command after a bounded timeout to reuse completed
Cargo intermediates. This is a local build observation, not independent
attestation. Preserve the same build configuration and avoid concurrent
modification of build files.

```sh
bash scripts/build_recursive_p0_indexed_diagnostic.sh
export SLR_P0_BUILD_RECEIPT="$SLR_BUILD_ROOT/$SLR_EXPECTED_HEAD/build-receipt.json"
```

Set SLR_CONSUMER_REF, SLR_CAMPAIGN_REF and SLR_P0_OUT explicitly.
The diagnostic requires the local build receipt.

```sh
bash scripts/run_recursive_p0_acceptance.sh --diagnostic --preflight
SLR_REQUIRE_UNFINISHED=1 bash scripts/run_recursive_p0_acceptance.sh --diagnostic --preflight
SLR_REQUIRE_UNFINISHED=1 SLR_REQUIRE_RETAINED_RENDER=1 bash scripts/run_recursive_p0_acceptance.sh --diagnostic --preflight
```

Use distinct output directories for each specimen. The latter two commands
require real unfinished retained work; the third also requires already-retained
render bytes. An empty campaign does not pay nonvacuous recovery.

## Warm retained-world specimen — strict read-only diagnostic

Set SLR_WARM_REFERENCE, SLR_WARM_PARSER_RUN and SLR_WARM_SOURCE_REVISION
from the exact historical receipt and canonical campaign membership.
Historical unbound products require reviewed adoption. The prior 3741
regions / 50200 factors / selected zero writes are historical, not a new
result. Use only the strict warm path below; the old finalizer is explicitly
repair-capable and is not a substitute. If any retained receipt or exact
membership is missing, stop and report the hold; do not rerun the parser.

```sh
bash scripts/run_recursive_p0_acceptance.sh --diagnostic --warm-read-only
```
The former --warm-commit spelling is a read-only alias.

Each diagnostic stage retains timing and stderr observations and exact
executable digests. PostgreSQL schema/role checks, physical write
attribution and complete cache-loss recovery remain outstanding.

## Remaining source gates

R1: old render/prepare adoption and complete PG-only recovery; R2: actual
changed-output feedback, withdrawal, late registration and dispatch;
R3: controlled independent Nix issuer and automatic compatible reuse;
R4: exact archival inverse and physical economy; R5: native ITIR journeys;
R6: integrated runner, original six workloads and reference parity.
Retain <1x PNF/schema and separately measured fulltext, <=10% post-parser,
zero unnecessary replay work, 90s work-unit and locality gates. Vesper is
not a prerequisite. No acceptance is claimed by writing this runbook.

## PostgreSQL preflight and observations

The native inspect-indexed-pg command inventories required relation presence
and the exact runtime role's table privileges without migrations. Missing
relations/read access hold. Database-global cumulative insert/update/delete
observations before and after the diagnostic are recorded, but may lag and
include unrelated sessions; never treat these as worker write attribution.
Parser status and strict warm reopen now run read-only. Schema inventory
includes the original retained stage owners. The warm transaction records
its own user-table tuple mutation and fetch counters; physical WAL/page
writes, RLS validation, historical migration and live acceptance remain
open. Missing relations/permissions are a hold, not automatic DDL.


## Strict warm reopening — source-written

`scale1_long_document reopen-warm PARSER_RUN_REF` uses one repeatable-read, read-only PostgreSQL transaction. Original source digest, structural partition and parser job coverage, canonical statement identity, actual candidate factor inverse, retained reconciliation receipt and original review/automatic-event handles are reopened; missing or incompatible required data holds. No DDL, completion, M12, repair or producer call. `--diagnostic --warm-commit` now invokes only this path (historical option name retained; no commit/repair). This checks historical retained products, not current consumer authority or independent proof issuance; reconciliation/event stage receipts are not a fresh semantic recomputation. Global tuple stats remain nonexclusive. No local build or PG execution performed. Live acceptance, old render adoption, complete cache-loss, R2/R3/R4/R5 and full release remain open.


## Active continuation artifact and parser recovery

The original sealed artifact chunk inverse now reconstructs active render bytes, render receipt and prepared parser identity by exact historical route path, sizes and digest. For adopted active work, `render-indexed --acquire` migrates the sealed render through the original PG rendering owner (no provider call); `--reopen` remains read-only and requires it already retained. `prepare-indexed` checks the archived chart against the original canonical source and parser configuration in PG without schema installation or job enqueue; the indexed runner regenerates the prepared export and uses strict `reopen-warm`, never the repair-capable finalizer, for this historical continuation. This intentionally holds if the active parser is incomplete or missing, if legacy artifact bytes are absent, or if the exact requested config differs; no silent replacement. Existing indexed retrieval reuses sealed search/entity records and resumes missing keys. The first retrieval workset establishes its existing parser membership. Warm inverse repeats on later invocations; no performance claim or integrated acceptance. Local execution not performed. Run `pg-adopt` against the already sealed manifest on the exact original directory, then recover via `recover-indexed` in a disposable new directory. Use the indexed runner only after checking the recovered operation and no provider acquisition. No legacy completion or parser rerun.


## Exact active adoption replay and operator continuation

First adoption and exact replay retain the same operation, selection, outcome digest and historical attempt count (subsequent actual work may increase the live count). Replay checks the original immutable selection and outcome against the sealed packet, including after publication, without updating the head or incrementing attempts. A fresh reservation cannot declare itself a historical continuation. Rendering telemetry now distinguishes adoption of archived bytes from read-only reopen. The observed 3742/50200/~3.7s/zero-tuple result remains operator-reported. Source implementation only; no local execution, CI or raw receipt inspection. Unsupported historical alias and reopened completed-route cases fail closed. Pending incomplete parser or missing archived render/preparation also holds; no legacy fallback.

### Operator commands for the already sealed active checkpoint

Use the newly reviewed native binaries, exact genesis consumer/campaign and
original sealed manifest. Keep the original legacy directory immutable.
Do not create another import or finish its active route through the legacy
runtime. Set `SLR_LEGACY_ROOT`, `SLR_MANIFEST_REF`, `SLR_CONSUMER_REF`,
`SLR_CAMPAIGN_REF`, `SLR_WORLD_DRIVER`, `SLR_NATIVE_WORKER` to the actual
existing values; do not guess them.

```bash
timeout --kill-after=5s 85s "$SLR_WORLD_DRIVER" "$SLR_LEGACY_ROOT" \
  pg-adopt "$SLR_CONSUMER_REF" "$SLR_CAMPAIGN_REF" "$SLR_MANIFEST_REF" --commit
# Repeat the identical adoption command; compare operation/selection/outcome
# refs and attempted count before running any other campaign work.
mkdir -p "$SLR_WORLD_ROOT"
timeout --kill-after=5s 85s "$SLR_WORLD_DRIVER" "$SLR_WORLD_ROOT" \
  recover-indexed "$SLR_CONSUMER_REF" "$SLR_CAMPAIGN_REF" > "$SLR_WORLD_ROOT/recovery.json"
pin="$(jq -er '.pin' "$SLR_WORLD_ROOT/recovery.json")"
timeout --kill-after=5s 85s "$SLR_WORLD_DRIVER" "$SLR_WORLD_ROOT" \
  next-indexed "$pin" --acquire
timeout --kill-after=5s 85s "$SLR_WORLD_DRIVER" "$SLR_WORLD_ROOT" \
  render-indexed "$pin" "$SLR_WORLD_ROOT/adopted-render" --acquire
```

Require `provider_called:false` for both operations. The first render call
may adopt the existing sealed artifact; a second call with `--reopen` must
reopen it from PG without a provider call. Use a separate fresh runtime
directory (not the original legacy directory). Run the existing
`run_recursive_article_indexed.sh --commit` with the exact historical
parser version/model/config and PG scope. It strictly reopens the
retained completed parser and then resumes one bounded retrieval key at
a time (exit 3 denotes continuation/hold; inspect the receipt before
resuming). Do not treat an exit 3 as completion. If the held active
operation lacks an exact archived receipt, stop; no reacquisition,
reparse or repair is authorized for this specimen. Run the diagnostic
with `SLR_REQUIRE_UNFINISHED=1 SLR_REQUIRE_RETAINED_RENDER=1` before
publication if testing fresh-directory recovery. Warm campaign membership
is established after the retrieval workset is initialized or publication
is committed; don't bypass that gate.


## Retrieval workset acquisition audit

`audit-indexed-retrieval CONSUMER CAMPAIGN OPERATION` is read-only and reports exact current key counts by kind and completed/pending-live/pending-archive/pending-missing scope. Optional `AFTER_KIND AFTER_KEY LIMIT` (empty strings to start, max 128) opens digest-checked retained payloads in bounded pages (64MiB), distinguishes search continuation, terminal search, partial failure, recorded failure and entity revision record. It reports payload shape, not validated semantic coverage, and does not skip keys or silently infer identity. Scope is the existing consumer/campaign; cross-campaign compatible reuse and resolving links/QIDs against the original mention obligations remain distinct next payments. Each audit page is one snapshot; stop concurrent retrieval for a coherent multi-page audit. No DB writes/provider calls, no new relations. Source fixture only, not executed.

```bash
# Existing operation_ref is in the recovered pin; no new workset.
op="$(jq -er '.operation_ref' "$pin")"
timeout --kill-after=5s 85s "$SLR_WORLD_DRIVER" "$SLR_WORLD_ROOT" \
  audit-indexed-retrieval "$SLR_CONSUMER_REF" "$SLR_CAMPAIGN_REF" "$op"
# Optional exact retained payload classification page:
timeout --kill-after=5s 85s "$SLR_WORLD_DRIVER" "$SLR_WORLD_ROOT" \
  audit-indexed-retrieval "$SLR_CONSUMER_REF" "$SLR_CAMPAIGN_REF" "$op" "" "" 32
# Resume same workset with native streaming; do not repeat adoption.
SLR_RETRIEVAL_STREAM_STEPS=128 SLR_RETRIEVAL_STREAM_SECONDS=60 \
  bash scripts/run_recursive_article_indexed.sh --commit
```
A retryable provider hold leaves the current key pending; honor reported
retry-after before explicitly resuming. Do not treat failed terminal keys
as acquired evidence. No claim of full source publication or full P0
acceptance.


## P0.2 exact formal-event acquisition focus

`plan-indexed-acquisition-focus CONSUMER CAMPAIGN` derives an explicit read-only search frontier through original open formal demand/event dependencies, the sealed source-local participant/name inverse, and exact original mention inventory digest and seed membership. `retrieve-indexed-focus CONSUMER CAMPAIGN --acquire MAX_STEPS MAX_SECONDS` executes only those pending search keys through the same bounded stream/CAS and retains original entity nominations; unselected keys remain pending, never completed. No lexical exclusion or inferred identity. Empty/unanchored focus is not closure. This is direct event-incidence focus against adopted residuals intersected with live formal demands, not universal residual sufficiency; missing anchor, late formal registration, dynamic residual inventory and targeted entity follow-up remain open. The plan is rederived per focused slice, not yet an incremental persisted dependency index. Existing full exhaustive runner remains available; no automatic narrowing. No local execution or CI. Source-only publication does not yet advance campaign head or trigger sealed registered formal work. Next weld: separate active discovery from source-step head and durable scoped revision acquisition.

### Source-local publication and explicit focus (source-written)

After exact-head build, explicitly apply the existing `install-indexed-pg`
migration (one new immutable representation incidence; do not re-adopt).
Use the same existing consumer/campaign coordinates and workset.

```bash
timeout --kill-after=5s 85s "$SLR_WORLD_DRIVER" "$SLR_WORLD_ROOT" install-indexed-pg --commit
timeout --kill-after=5s 85s "$SLR_WORLD_DRIVER" "$SLR_WORLD_ROOT" \
  represent-indexed-source "$SLR_CONSUMER_REF" "$SLR_CAMPAIGN_REF" --commit
timeout --kill-after=5s 85s "$SLR_WORLD_DRIVER" "$SLR_WORLD_ROOT" \
  plan-indexed-acquisition-focus "$SLR_CONSUMER_REF" "$SLR_CAMPAIGN_REF"
# Explicit opt-in; does not drain the complement or pay discovery:
timeout --kill-after=5s 85s "$SLR_WORLD_DRIVER" "$SLR_WORLD_ROOT" \
  retrieve-indexed-focus "$SLR_CONSUMER_REF" "$SLR_CAMPAIGN_REF" --acquire 128 60
```

If focus is empty, retain all unresolved work; do not equate this with no
missing information. Focus currently covers exact event-linked searches only,
not their targeted entity follow-up. The existing exhaustive runner is still
the full campaign publication route. No release acceptance claimed.

## Superseding source-lane instructions (source-written)

The earlier exhaustive runner instructions above are historical. The ordinary
indexed source runner now initializes the original workset without provider
I/O, then uses publish-indexed-active-source CONSUMER CAMPAIGN --commit to
represent and advance the source while retaining discovery debt. Existing
worksets take this path directly. Exit 3 means continuation, not discovery or
reasoning completion. Explicit deferred plan/retrieve/publish entrypoints use
the original OPERATION coordinate; do not recreate the workset or re-adopt.
Do not launch the integrated campaign until shared residual dispatch, formal
issuance and the complete acceptance fixture are ready. Exact-head build and
schema installation remain unexecuted.

### Additional source-written pre-run checks

The original indexed source lane no longer drains retrieval before publication.
Use the existing exact adopted operation and preserve the completed key digest
inventory. A registered JMD missing historical revision now has a distinct
(QID,revision) key in a source-only published workset; dispatch through
jmd-dispatch-indexed, never substitute latest or drain broad discovery to pay
that demand. An exact compatible retained input should require zero network.
Check foreign revision refusal and duplicate checkpoint recovery. Verify all
three guarded licence retirement paths reopen only original matching registered
numeric horizons, including later registered horizons, and that repeated
withdrawal writes no additional rows. These are acceptance requirements, not
executed results. Existing exact-head build/schema migration and integrated
run hold remain binding.

## Scoped cycle: local diagnostic after exact-head build and migration

This is not full production release. Keep the existing adopted consumer, campaign, and operation. Stop concurrent writers during the observation. Build with `scripts/build_recursive_p0_indexed_diagnostic.sh`; set `SLR_P0_BUILD_RECEIPT` to the resulting exact-head receipt. Resolve `SLR_WORLD_DRIVER` from `.driver_path`; apply existing `install-indexed-pg --commit` and `jmd-install-indexed --commit` explicitly with the operator migration role; use the ordinary runtime role afterward. Run the existing `--diagnostic --preflight` first. Then:

```bash
bash scripts/run_recursive_p0_acceptance.sh --diagnostic --indexed-cycle "$op" --commit
# Explicitly permit bounded acquisition and registered JMD replay:
bash scripts/run_recursive_p0_acceptance.sh --diagnostic --indexed-cycle "$op" --commit --acquire
```

`op` is the original operation from the recovered pin or exact deferred workset, never a new adoption. Set `SLR_GOLDEN_LEAN_ROOT` and `SLR_GOLDEN_LEAN_HEAD` to the original pinned checkout. Each stage has an external timeout, native persistent checkpoints, private observation receipts; `cycle.json` marks only a scoped cycle observation, never completion of proof or discovery. Repeat against PG state; retain candidate exports for independent referee. Do not mistake an empty focus, held numerical producer, or absent independent receipt for success. Existing full integrated hold remains binding. Source-written, no local execution.

### Independent JMD issuer deployment (not yet executed)

Separate trusted Unix account, private 0700 root, independently pinned
SLR_TRUSTED_JMD_NIX_ENVIRONMENT_SHA256 and SLR_JMD_NIX_IMPORT_PATH, exact
golden checkout and referee-only PostgreSQL login (SELECT on original inputs,
INSERT/SELECT on formal.referee_receipt; no runtime write privileges). Invoke
native jmd-issue-indexed-independent CONSUMER CAMPAIGN OPERATION QID REV
GOLDEN_HEAD GOLDEN_ROOT WORK_REF --commit under that account, never by passing
issuer credentials to the ordinary runner. It regenerates source, independently
checks or reopens a compatible immutable checked product, and writes the
protected application. Ordinary runtime uses jmd-admit-indexed-available.
Preserve immutable Nix artifacts against GC; this is an execution cache, not
an alternate semantic ledger. Exact-head build and role provisioning tests
are required before use. No independent issuance claimed by source alone.

### Native recurrent step (source written)

Existing driver accepts dispatch-indexed-recurrent CONSUMER CAMPAIGN
GOLDEN_HEAD GOLDEN_ROOT CURSOR_JSON --commit [--acquire]. Empty cursor starts
an indexed retained-operation sweep. Each receipt supplies next_cursor;
null marks the end of the traversal, not closure. The original database
owners are authoritative; deleting exports cannot lose completed work.
Without explicit acquire, provider and candidate replay stages hold.
Independent issuer remains a separate trusted account. Do not release the
integrated workload on the basis of a completed sweep alone.

### Trusted issuer ready step

Under the separately administered referee login/private root, native
jmd-issue-indexed-ready CONSUMER CAMPAIGN OPERATION GOLDEN_HEAD GOLDEN_ROOT
AFTER --commit selects one current exact work item; use the returned
next_after to traverse this observed page and begin a new sweep for later
arrivals. The role requires SELECT and INSERT only on formal.referee_receipt
and corpus.canonical_content, SELECT on original inputs, and no other write
privilege on the protected runtime/input schemas. The ordinary runtime
must have no direct/inherited/SET ROLE access to the issuer privileges.
The trusted Nix import closure and executable identity are administrator
pinned, not inferred from the candidate worker. No deployment performed.

## Binding integrated acceptance scope: GWB and Vesper via JMD

The operator's immediate integrated acceptance target includes both GWB and Vesper via JMD. The existing --gwb fixture is a bounded GWB-only observation, not the combined release command. Preserve all original adopted GWB coordinates and progress. Do not run unrelated producers or reset the campaign to manufacture acceptance.

The Vesper leg must use the actual original JMD/Vesper producer and independently justified claim/checker path described in [the Vesper producer ledger](jmd_vesper_prover_20261204.md), reusing the existing native PG acquisition, formal bridge, protected issuer and currentness owners wherever compatible. The existing indexed Wikidata JMD prover and original Vesper evaluator are not interchangeable. The latter's original runtime/exports remain unacquired in the documented audit; no fabricated command, proof receipt or completion is authorized. Retain the integrated hold until both actual legs and their reference/authority fixtures are implemented; local execution and economy measurements are separate acceptance steps.


### Independently pinned issuer service entrypoint

`jmd-inspect-issuer-environment GOLDEN_HEAD GOLDEN_ROOT` reports the exact original immutable environment digest under the dedicated issuer role and private Linux root; it does not issue anything. The administrator must independently verify the closure before pinning it. `jmd-preflight-independent GOLDEN_HEAD GOLDEN_ROOT` compares the pin, checks the database fence and non-root private directory ownership. The actual issuer uses the same checks. `scripts/run_independent_jmd_issuer_step.sh --commit` is an administrator-owned one-step entrypoint; supply only protected environment and explicit existing campaign coordinates, not actor input. Pin executable SHA independently (not from a candidate build receipt). The cursor is a resumable observation, not proof or closure. Deployment still requires a trusted separate OS account, credentials and correctly granted PG privileges; no live provisioning or acceptance has occurred. The Vesper original evaluator remains unacquired; this is the existing JMD issuer only, not a Vesper proof adapter.


### Administrator provisioning and resumable reference observations

After migrations, the DB administrator can apply scripts/provision_independent_jmd_issuer.sql via psql -X -v runtime_role=ACTUAL_LOGIN -f FILE on the existing database. It provisions only the separate slr_jmd_issuer login and exact read dependencies, append access to protected receipts and canonical bytes, checks role graph and effective write privileges (including PUBLIC), and refuses reachable non-system SECURITY DEFINER functions for review. It does not edit HBA, remove existing grants, install credentials, or weaken the runtime. A dedicated Unix account slr-jmd-issuer must be mapped to that login using administrator-controlled local peer authentication; no runtime credentials in the issuer service. Admin must install a root-owned copy of the existing step script under /usr/local/libexec/slr/, pin an independently built driver and immutable golden/Nix environment, and use root-owned /etc/slr/jmd-issuer.env with actual scope/config values. deploy/systemd/slr-jmd-issuer.service is an opt-in oneshot, not automatically enabled. Golden checkout and immutable import paths must be outside protected home directories and readable to issuer. Verify native preflight and negative runtime access before service use. Existing issuer cursor predating driver pin must be archived before replaying a fresh sweep. No actual provisioning has been performed.

GWB fixture now persists a bound two-lane cursor under the existing private observation directory, atomically after each native step. The bound build/consumer/campaign/book source/parser and acquisition mode must match on restart; changing them requires a fresh observation directory (not a new PG campaign). This fixes the previous inability to traverse >1000 work units across invocations. Explicit MP reference checks now reject empty retained panels and nonmatching audit schema. A finished sweep still cannot prove convergence or Vesper equivalence.

Local shell-only regression: bash scripts/test_gwb_recurrent_fixture_restart.sh scripts/run_gwb_indexed_recurrent_fixture.sh. Verified the committed fixture blob e1792ccfbc6fb50c0047ab55bc7722faa0aa53c0 using bash -n and a mocked native/CLI/git harness: two bounded steps resume, a completed cursor does not dispatch again, acquisition-mode changes refuse, an interrupted second lane preserves the first lane checkpoint, and an empty MP owner inventory stays held. No native, DB, provider, or proof verification was simulated as real acceptance. The native issuer guard includes algebra inputs and reachable non-system SECURITY DEFINER functions at runtime, not just at provisioning. SQL refusal paths raise an actual error under ON_ERROR_STOP. No live SQL execution.


### Affected recurrence and reference economy

After both prior GWB lane cursors exhaust, SLR_GWB_NEXT_SWEEP=affected explicitly opens a sparse numeric-driven article recurrence and the original book lane; the selected mode survives interruption and ordinary bounded resume. Unset the restart authorization on later invocations. SLR_GWB_NEXT_SWEEP=1 requests the original full sweep (required for nonnumeric work). No new campaign is created. Full MP and recorded-reference comparisons are deferred until both traversal cursors exhaust, rather than performed on every small mutation step. Invalid JSON stage output refuses even when called in a conditional. The extended mocked regression is committed but not run at this head; full Rust, DB, temporal proof and Vesper acceptance remain outstanding. Affected scope exhaustion is not a fixed point.

### Targeted MP catch-up after empty indexed migration

Migration can initialize an empty head; this is not source materialization. After exact-head native build and consumer migration, the existing native driver supports `mp-catchup-indexed CONSUMER CAMPAIGN --commit` (one eligible sealed article scope per invocation, rerun until `sealed_mp_catchup_exhausted`; absence of eligible scopes is not global completeness). The generic book uses `mp-source-panel-indexed CONSUMER SOURCE_REVISION PARSER --commit` with the exact registered book coordinates from the retained receipt. A held/failed step is not exhaustion; inspect its exact producer receipt rather than looping it unconditionally. The original full-source panel producer remains bounded by the invocation supervisor; timeout remains a hold. Read back each consumer using `mp-audit-indexed`; non-universal feature columns and at least two rows are required by the GWB fixture. Neither path reparses or replaces the original reference. Do not weaken same-snapshot book comparison or substitute an unlicensed candidate family for authenticated queries.

### Original positive checked chart step

Use the exact positive cohort `artifacts/gwb/multiview-native/gwb-office-query-candidate-cohort-v1.json`, never the negative `gwb-native-view-inputs-v1.json` as a replacement. Native CLI `numeric-pnf-native publish-checked-relation-prefix-step SOURCE_REV PARSER_RUN SOURCE_SHA256 START END LITERAL --commit` performs one bounded original-parser numeric prefix slice, and when ready publishes/reopens the selected chart. Held prefix jobs remain explicit. The `publication` object in a successful receipt is the original prefix publication shape (not a whole-family receipt). Keep existing governed access and transferred indexed proof checks in `scripts/run_gwb_product_cut.sh`; no candidate chart establishes independent proof. No new parser execution. Existing wall-clock supervisor remains required, since compile, publication and readback are separately bounded owners and their total may exceed 90 seconds.

The GWB fixture now retains `joint-registered-frontier.json` at terminal traversal, using the existing native `inspect-joint-registered-frontier ARTICLE_CONSUMER CAMPAIGN BOOK_CONSUMER` receiver. Numeric pending rows and authority debts remain explicit holds even after a no-progress round. `registered_owner_cut_observed` does not certify all producer frontier completeness. For a debt coordinate, `inspect-native-authority-debt CONSUMER DEMAND_ID` returns the exact original authority-owner handoff. `revalidate-registered-query-licence CONSUMER LICENCE_REF --commit` invokes the existing revalidation owner, including withdrawal on failed currentness; it is not a general legacy debt retirement command. Do not issue synthetic successor receipts or bypass the debt guard.


### Targeted MP recovery after the recorded GWB positive/book cut

The original book comparison passed and positive three-view candidate family was published at the reported 5d5c1b44 head. Preserve the campaign and family. The existing native driver command mp-catchup-indexed now considers published sealed native campaign steps as well as deferred provider worksets. Exhaustion is only a sealed-native-delta observation, not archival coverage. For exact retained source/parser coordinates (original positive cohort manifest and book v8 receipt), mp-audit-source-indexed CONSUMER SOURCE_REVISION PARSER observes original versus retained batch row IDs in one read-only transaction. The existing mp-source-panel-indexed CONSUMER SOURCE_REVISION PARSER --commit materializes the original checked source batch image directly, without the unrelated name-demand scan. Use the actual authorized consumer, not an inferred alias; audit each scope and the existing full mp-audit-indexed afterward. Key equality is not feature-value equality. No synthetic rows or source reparsing. New code remains uncompiled and unexecuted; full book materialization can still exceed the bounded stage deadline. Do not claim whole-campaign or proof-cohort acceptance.

### Original GWB direct declaration diagnostic (source-written)

The existing native driver has `jmd-check-gwb-office-pairs FAMILY GOLDEN_HEAD GOLDEN_ROOT` for the actual retained positive family under the ordinary runtime account and its writable observation root. No separate issuer login, protected issuer root or SLR_TRUSTED_JMD_NIX_ENVIRONMENT_SHA256 is required. The exact clean golden checkout, locked Nix Lean and SLR_JMD_NIX_IMPORT_PATH immutable original import closure remain mandatory. This regenerates the current sources from PG, compiles all nine source nodes, validates exactly six original declaration/type observations and the standard axiom policy, then regenerates the source snapshot and retains local-check.json. A timeout, missing or foreign declaration, changed source preparation or disallowed axiom is a hold. This is local mathematical evidence, NOT a registered formal demand, independently authenticated receipt or payment. Keep the issuer role fence exclusively for issuance and payment. Original MP source feature parity remains `mp-audit-source-features-indexed CONSUMER SOURCE_REVISION PARSER` after native checked-source population, then full `mp-audit-indexed`; preserve the nondegenerate panel requirement. Original Vesper evaluator acquisition remains external.


### Original GWB pair cohort production source path (unexecuted)

Exact retained positive family is `relational-family:sha256:78ec2939b1c61fbacde673a58d673c296e3c69bdb9f26a03380b643493c4d1de`; Lean donor pin `a475ce57cab069f624d07d9f6cf4ef07bfd71d2b`. These are development/acceptance coordinates, not an instruction to execute an incomplete integrated tranche.

- Authorized migration owner: `relational-family install-gwb-office-pair-anchors --commit` after original bridge/family schemas exist. Scoped runtime: `relational-family register-gwb-office-pair-demands FAMILY GOLDEN_HEAD --commit`. Both are native.
- Existing independent issuer SQL supports explicit `gwb_scope_role` and `gwb_consumer_role` psql variables for the exact governed role names, not broad membership. Use existing protected environment and private root. Service step selects `SLR_ISSUER_GWB_FAMILY` and optional `SLR_ISSUER_GWB_LIMIT` (default 2). Native step: `jmd-issue-gwb-office-pairs FAMILY GOLDEN_HEAD GOLDEN_ROOT LIMIT --commit`. Each step must be bounded; a timeout/hold is not acceptance.
- Runtime consumer: `relational-family inspect-gwb-office-pair-payment-plan FAMILY GOLDEN_HEAD`, then guarded `relational-family pay-gwb-office-pair-cohort FAMILY GOLDEN_HEAD EXPECTED_PLAN_SHA --commit` only after all six receipts present. Replay with newly observed current plan must produce zero new payments; independently issued unchanged products must avoid new kernel work. Check both query frontiers and all six current bindings. No legacy single-pair admission for typed demands.
- Reconcile exact original three-view and book MP scope using `mp-source-panel-indexed` and `mp-audit-source-features-indexed`, then `mp-audit-indexed`; do not substitute an empty or universal panel. Runtime must have correct explicit original consumer/source registration. Retain prior 6730-region/106-window reference result at its actual run head; not a result for this head.
- Source-pair migration, scoped ACLs, product reuse, issuer/consumer separation, authenticated payment, recurrence, MP and original Vesper integrated acceptance all still require actual local execution. The original Vesper evaluator/export bytes remain unacquired. No GitHub CI.


### Corrected P0 acceptance boundary (2026-12-06)

G0–G5 remain binding. Computational acceptance and authenticated authority are separate axes. Ordinary kernel checking and original native computation do not require independent referee deployment; no issuer credentials or role changes for those tasks. Preserve the independent issuer role, pinned environment, immutable checked-product fence and guarded payment transaction for governed admission only.

| Phase | Required acceptance | Current evidence |
| --- | --- | --- |
| P0.1 | Latest-head Rust/PG regression; nine-node/six-declaration exact local check with no authority writes | Source change and negative regression written; unexecuted |
| P0.2 | Cold/warm computational product reuse with exact source, declaration, imports and environment identity; no authority promotion | Owner-local module and declaration observation reuse source-written; independent cache remains separate; cold/warm and changed-coordinate acceptance unexecuted |
| P0.3 | Original three-view and book MP row and feature inverse equality, nondegenerate panel | Native source producer and audit exist; execute on retained original coordinates, not synthetic rows |
| P0.4 | General successor recurrence: reopen precisely changed dependency closure, retain unaffected products and original campaign | Existing full-registry/affected recurrence corrected for enrichment, MP and authority/input wakes; sparse exhaustion falls back to a full pass; selective proof DAG reuse implemented for GWB; generalized dependency-indexed nonnumeric selection and mutation acceptance still outstanding |
| P0.5 | Original Vesper runtime/evaluator acquisition and native JMD integration | External evaluator/export unacquired |
| P0.6 | Full original GWB + Vesper computational acceptance at pinned current HEAD | Unexecuted; authenticated authority separately held |

Earlier 33 Rust / 67 PG tests and proof-only report at 5277be8d are historical, not current-head acceptance. Do not rerun an incomplete integrated tranche or trigger GitHub CI. Report local mathematical verification, native computational integration and independent authority independently.


### Ordinary computational product reuse (source-written)

The original `jmd-check-gwb-office-pairs` route now uses an owner-private `jmd-local-computation-v1` directory under the existing writable observation root. Exact immutable Nix environment digest, source content digest, recursively bound dependency artifact inventories, and observer source plus module product identity select the reusable computation. Each complete entry is published by staged directory rename; all reopened payload bytes are bounded and hashed. The local cache is an ordinary-account trust boundary, not signed evidence: the independent issuer never reads or writes it. No PG authority record or credentials are needed. A corrupt cache entry is rejected and recomputed, with a diagnostic; it is not silently replaced. A new root gives a cold run, the same root a warm run. Compare `kernel_invocations`, `local_module_cache_hits`, `local_observer_cache_hits`, exact declaration coverage and current source geometry. The unchanged target is nine module and six observer hits and zero new kernel calls; a changed witness invalidates its reachable pair leaves and corresponding observers only, unless the golden environment changes (then all are invalid). The acceptance receipt explicitly distinguishes fresh execution from retained local replay; never report a warm replay as fresh kernel verification. Source-written, no execution/CI. Full cross-producer successor recurrence and MP/Vesper acceptance remain unpaid.


### Native original-scope computational fixture integration

At the existing joint traversal boundary the GWB fixture now calls the ordinary six-pair checker using a durable observation root, materializes the three original office scopes under the original product-plan consumer and the original book scope under its registered consumer, and runs each original feature inverse before the full panel audit. The office panel is audited after all three source scopes. The runtime does not substitute the adopted campaign consumer for the separately registered office family consumer. All stage calls remain under the existing bounded supervisor. Authentication checks are opt-in with SLR_GWB_CHECK_AUTHORITY=1; governed debt and query authentication are tracked in authority_holds, not computational holds. The existing legacy combined reference field remains strict; computational_reference_checks_and_sweeps_observed, local_pair_computation_observed and original_scope_mp_inverse_observed are separate observations. No fixture exit status promotes full integrated acceptance. This GWB-only fixture still returns 3, and Vesper is external. Source-written; actual build, PG, Lean and feature parity unexecuted.


### Recurrent owner progress correction

The existing recurrent driver omitted committed enrichment contributions from progress and restricted full-registry fallback to an incomplete producer list. The corrected route recognizes newly sealed search contributions, MP updates and all other actual nonnumeric progress, and routes numeric authority/input/validity changes to a full pass. Pure numeric output change can first use the existing sparse numeric selector; empty sparse selection or eventual sparse exhaustion always leads to a full-registry pass. Unchanged full passes terminate, held observations are not progress, and cursor mode persists. This is conservative coverage, not a claim of minimal nonnumeric dependency selection or global closure. The existing owner scheduler is reused; no new queue or authority semantics. Regression assertions source-written; execution unpaid.


### Whole-programme owner cut (2026-12-07)

Pinned recovery audit: #79 6d8a5f27 (base of #80), #80 c0a52c8a, #83 f54c0d2a, #85 6d786d45, main 91126da3. Reuse existing source and owner coordinates; no reset, new parser, second scheduler, proof authority inferred from computation, or replacement Vesper evaluator.

* Fixture: 5730842d repairs the displaced original MP loop and removes only the duplicated legacy tail; 86262208 adds a mock regression for all three office scopes plus original book, ordered population/inverse, local mathematical check and separate authority deferral. Actual shell/PG/Lean execution is a distinct gate.
* Source parity: original historical 6,730 regions / 106 windows and three-view candidate family remain retained. The native grouped source producer and independent inverse own exact original inventory, row and feature equality. Require nonempty expected original batch keys, missing/extra/changed rows zero, exact scope and inventory digest, and nondegenerate original panel. An empty queue cannot discharge this.
* Recurrence: source_report_provider_records.rs owns published operation traversal, the numeric pending interval join and the exact sealed MP delta selector; source_report_registered_work.rs owns explicit positive registered formal nominations (candidate incidence is not dependency); indexed_lifecycle.rs owns bounded nine-phase dispatch. #83 factory_cycle.rs and factory_journal.rs supply CAS-before-effect / reconcile-after-unknown as donor invariants, not a second campaign or queue. Preserve #80 owner-specific transactions.
* Remaining selective weld: form the union of actual consumer fibres for each committed changed output and current registered dependency, including formal demand, acquisition, H9, enrichment and MP. Project only to their exact phase/operation/source coordinates, distinguish input currentness/authority from numerical delta, retain unchanged output products. The exact MP delta selector already handles campaign steps as well as provider worksets and detects stale zero-row scopes; do not regress to the older provider-only operation selector. Unknown or incompletely indexed dependency coverage forces the existing full traversal. A bounded cursor is not durable acknowledgement; lost checkpoint must safely replay existing PG owners. Do not narrow traversal until coverage is proved.
* Acceptance lemma (conditional): with a fixed registered inventory and complete reverse incidence, a quiescent unchanged full pass plus consistent empty registered owner queues gives a fixed point of the observed deterministic owner transitions, not global semantic closure. If reverse incidence is complete, selective traversal preserves this point under fair bounded replay. Neither arbitrary termination nor completeness under external source arrivals follows. Check late wake, stale currentness, same-output input change, changed output, uncovered dependency fallback, crash before checkpoint and independent authority debt. Compare original full and selective outputs and counts; no synthetic proof payment.
* Ordinary proof: reuse original #125 theorem and nine-node/six-declaration cache; check exact pinned environment, changed witness reachable leaves, warm 9/6/0 target, no issuer required.
* Vesper: upstream meta-introspector/vesper-studio 9bb47c13 remains a playbook/interface corpus. Organization code/commit search found specimens, not original executable. Both vesper.cicada71.net and hesper-beta.cicada71.net remained inaccessible to available web retrieval on this audit. V0 remains acquire original evaluator/checker/export implementation and unmodified traces; no guessed ABI or substitution of example mathematics. Follow JMD Vesper roadmap V0–V4, pinned provenance and upstream attribution.
* Final cut: exact-head local build, shell restart regression, historical reference replay against same snapshot, nondegenerate original MP, ordinary Lean cold/warm and mutation checks, source/producer recurrence, then actual Vesper execution. Separate independently authenticated six-pair registration/issuance/reuse/payment and debt checks; they must not block ordinary computation. Bound each operation; report held or unknown separately. No CI invocation.

Status: fixture repair and regression source committed; generalized selective nonnumeric indexing and V0 acquisition still open; no current-head Rust, PG, Lean, shell regression or integrated acceptance asserted here.


### Native campaign-step MP recurrence weld

Commit df772d5e attaches the existing next_indexed_mp_catchup_delta and materialize_native_candidate_delta_panel_if_needed owners to the terminal full-registry recurrent boundary. This closes the provider-only traversal blind spot at source level: a sealed campaign step without a provider workset is now eligible in bounded recurrence. Each invocation materializes at most one selected delta, retaining the scope, authorization mode and changed-product bit in the traversal cursor. Drain exact selected deltas before conservatively reopening the existing full registry once. If the same selected delta persists after a no-progress observation, refuse rather than loop or mark it exhausted; a changed external state can reopen the existing owner. No new durable work queue. Empty sealed-delta selection is not evidence of adopted archival source coverage, original feature equivalence, or global semantic closure. Existing ordinary numeric affected mode still falls back to the full registry.

Required regression: sealed campaign-step-only delta, mixed provider/campaign inventory, exact replay, stale zero-row scope, no-progress hold, late changed MP wake, interrupted cursor replay, exact-head and acquisition-mode refusal. The new cursor test is source-written. Rust/PG execution and shell mock regression remain unpaid. Formal/H9/enrichment exact dependency-phase selection remains the next implementation cut; do not mistake the conservative full-registry fallback for minimal selection.

Additional upstream search: meta-introspector organization code queries for playbook, btnProofEnvelope, cicada71.net and proof codec did not expose an original executable Vesper evaluator. direct_ast_codec.rs at meta-introspector/meta-introspector ada38a03 is a lossy illustrative Rust AST codec (reconstructs canned bodies), not a verified Vesper proof codec. Preserve attribution; do not consume it as exact Vesper semantics.


### W3–W7: existing owner frontier union (2026-12-07)

Starting from 3020b2e4, rechecked #79 6d8a5f27, #83 f54c0d2a, #85 6d786d45 and common main 91126da3. The attached prior W3–W7 owner cut remains binding; no new scheduler, persistence schema, authority payment, or synthetic source. The original formal nomination owner already queries live open registered demands minus immutable nominations, with actual article source incidence or a sealed provider entity candidate; its typed RDF receiver checks the exact revision before nomination. The enrichment owner already selects retained search payloads minus terminal publication, plus changed missing-entity readsets. H9 retained discovery has a pending H9 fibre prerequisite, covered by the existing numeric interval/queue join.

* W3: share the registered-catchup candidate predicate between the original serializable owner and its read-only operation projection. The plain entity key is only a candidate; exact source binding remains mandatory. Initial patch had an escaped replacement defect; c5b1138c restores the literal anchored regex and original unduplicated source tail from 3020b2e4.
* W4/W5: cd15af5a factors the original numeric and enrichment predicates without changing the original focused enrichment executor's selection. The combined selector uses one read-only repeatable-read SQL statement over the published workset inventory and the OR of existing numeric, registered nomination and enrichment candidate predicates. 51271847 consumes it in the existing sparse dispatch. Numeric-only API is retained for existing explicit callers; the command/cursor field affected_numeric_only remains a legacy mode coordinate, not a claim that the expanded sparse pass contains only numeric work. The new affected_selector receipt identifies the union.
* The selected operation still traverses existing bounded owner phases, each independently checking scope/currentness. The enrichment arm intentionally uses all retained seed keys as a conservative candidate superset; exact live focus, byte validation and current typed dependencies remain with the existing enrichment owner. Unchanged outside-focus candidates must not count as progress. An unregistered/missing acquisition key is not truth or authority. No additional provider I/O is authorized by selection.
* W6/W7: retain the original full fallback after sparse exhaustion and nonnumeric changes; never claim global closure from a candidate union. Campaign-only sealed MP catch-up remains at the full boundary. For a fixed owner snapshot let N, F, E be the operation projections of the respective owner predicates; the new statement computes the first element of N union F union E strictly after the cursor in C collation. Under stable isolated coordinates, traversing the ordered union gives the same candidate set as independent owner replay. This is a selection-equivalence statement, not a proof that arbitrary owner transitions commute or converge. Candidate selection is not yet minimal dependency/phase invalidation.
* dcc9e97e adds the opt-in read-only PG differential regression at crates/sl-pg-source-store/tests/indexed_recurrent_owner_union.rs. Compare the single statement's ordered traversal against independent numeric and nomination selectors and per-operation original seed enrichment selectors before/after a stable isolated replay. Require distinct formal-only and enrichment-only controls. The test refuses oversized fixtures and does not write proofs or invoke providers. This is source-written; execute only against an isolated fixture, not production.

Remaining exact weld: indexed live formal preimage/admission readiness for already nominated work (including independently issued arrivals), precise formal-focused acquisition entity keys and newly registered source/demand invalidation, H9 provider/retained payload transport outside the numeric pending predicate where applicable, enrichment exact focus projection, phase-level rather than operation-level pruning, same-output/changed-output/currentness mutation differential, bounded crash/restart and final same-snapshot owner cut. Reuse existing ready_application_page, plan_indexed_jmd_registered_work_tx, focused_search_plan, scoped_h9_discovery_rows and per-key CAS/checkpoint owners; no invented dependency edge or skip on absence of unproven coverage. Keep original Vesper acquisition separate; no new V0 evidence in this tranche. Run exact-head Rust/PG/Lean and shell fixtures locally, no CI. No actual runtime acceptance or performance gain asserted.


### Actual terminal acceptance, not empty-dispatch success (2026-12-08)

Operator-reported execution at 66096167: exact-head Rust build, 74 PG source-store unit tests passed, 1 ignored fixture; owner-union integration compiled but not run (no formal-only/enrichment-only original fixture); affected/full dispatch approximately 108/118 ms, both exhausted sealed MP catch-up, no provider or authority mutations. These are reported execution observations, not original workload acceptance. Operator subsequently reported 4cf2ad75 issuer provisioning and 24/24 focused native tests, but pinned Lean/Nix realization exceeded 120s. Latest audited preceding head 9ffbff0e contains this repair plus unrelated spectral owner work. Preserve both.

The four requested terminal milestones must be backed by real evidence. Per-step numeric_progress is an event bit (legacy name includes nonnumeric owner progress); a final unchanged full pass must not pretend to have changed a row. Retain actual observed positive signed numeric output changes cumulatively, independently of final quiescence. An issuer preflight or an ordinary local mathematical check is not an independent receipt. A paid six-pair bounded cohort is not global world truth or original GWB + Vesper integrated workload acceptance.

Source additions:
* e5a290f5 restores fail-closed use of validated GWB role-name/isolation predicate before GRANT and rejects unauthorized existing membership/admin option. No weakened role isolation or fallback authority.
* 8b1cf954 and f69f9441 weld existing runtime registration, payment-plan inspection, exact guarded cohort payment and current six-payment readback into the bounded GWB fixture with explicit SLR_GWB_ADVANCE_AUTHORITY=1. Registration can execute before the external independent issuer. Missing receipts produce an authority hold, not a computational hold. New guarded payment reopens the original article/book recurrence; crash/unknown payment is conservatively rechecked. The read-only query consumer replay is automatically requested in this mode. Family ref is now pinned in the checkpoint binding; retain old observation directories and start a new one for a changed head or family. Cumulative numeric_output_delta_observed is set only on an actual numeric phase receipt with positive changed_numeric_output_rows; independent_pair_receipts_observed and guarded_pair_cohort_payment_observed are independently checked, not asserted by the runtime.
* 0bff6709 extends the shell-only restart regression with mock incomplete issuance, real guard-coordinate handoff shape, zero-payment replay, late numeric change, historical progress retention and family substitution refusal. Mocks are not actual proof or DB evidence. Source-written; current-head shell/Rust/PG/Lean acceptance not yet run.

Operational cut: administrator deploys existing anchor schema, exact issuer account and pinned Nix closure outside the 85+5s work-unit bound; ordinary runtime registers six original pair demands; separately administered issuer runs existing bounded GWB pair issuance until six independently checked applications exist; runtime handoff uses the native serializable guard, rechecks all six paid, then reenters existing recurrence and typed query consumers. Do not fabricate a new demand or reset an existing output just to produce a progress bit. If real original demand changes do not project to numeric fibres, recover exact registered dependency and numeric transport; signed family workbench reentry alone is not a numerical row change. Native terminal joint cut currently reads article/book numeric, formal and historical authority inventory plus aggregate article workset counters; it omits complete producer/office-consumer coverage. The Vesper evaluator and its export/checker remain unacquired. Full workload acceptance and global frontier flags remain false until actual registered coverage and original Vesper acceptance are established. No CI, no source resets or synthetic receipts. The separate Blaze r14 notebook d4ac80c91a belongs to dashi_agda #1560, not this PR; do not use it as SLR evidence.
