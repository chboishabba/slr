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
