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
