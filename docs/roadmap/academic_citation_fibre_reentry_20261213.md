# Academic citation fibre re-entry — P0

Parent: [native source-store API](../../crates/sl-pg-source-store/src/lib.rs).
Formal owner: [DASHI #1595](https://github.com/chboishabba/dashi_agda/pull/1595).

## Scope and design

Reuse the canonical long-document source and region records, existing immutable revision and statement stores, DB-native parser evidence checks, and M12 candidate PNF compiler. No second parser, database schema or evidence authority. The old Digital ESD scholarly prototype is a structural donor, not a native acceptance receipt. Its verification function does not establish exact node/span/facet membership merely from matching digest and flags.

- Retain exact canonical UTF-8 text digest and Unicode scalar offsets.
- Structured provider observations (e.g. JATS bibr xref/rid or GROBID TEI bibl ref) must map to exact canonical source ranges. The adapter validates those ranges; it does not parse XML, resolve DOI or admit evidence by itself.
- Bounded fallback: scan balanced parenthetical groups, split at depth-one semicolons, compare whitespace-normalised literal markers with explicitly anchored bibliography aliases. Keep zero/multiple matches and incomplete regions. Narrative, numeric and other grammars are not silently claimed covered. Alias-to-entry matching is not target-work identity.
- Candidate statement association requires full group containment, not nearest sentence. A candidate can have zero/multiple statement anchors.
- Selected target sentence enters the existing checked DB-native PNF compiler with ResearchReentry origin. Persist using existing statement and candidate stores. Batch sharing is scoped to one pinned target source and parser run; retain distinct demand/obligation records. No support or truth flags promoted.
- Actual source acquisition, provider-specific anchor decoding, source identity review, proposition-to-obligation review, World frontier integration and durable citation-use persistence remain explicit next steps. Do not infer negative evidence from failed extraction/access.

## Acceptance

Source-written Rust unit tests cover Unicode coordinates, multiple markers, unclassified groups, duplicate aliases, malformed input, provider anchors and invalid statement attachment. Native Rust toolchain/DB not available in author environment, no CI or schema migration run. The independent Python oracle in DASHI tests the bounded grammar and actual retained Getenet paper, not native execution. No certification against any cited ISO/NIST standard is asserted.

Next: run exact native unit tests and existing DB-native long-document/re-entry fixture; require same parser receipt and canonical statement identity, no truth promotion, one candidate batch per target in scoped demand batch, all use records preserved, and explicit residuals on failed source/parse/review. Attach governed World frontier and actual reviewed evidence reducer only after those acceptance gates.

## Attribution

Johl Brown/DASHI/SLR owns this adapter; source attribution policy applies. NISO JATS 1.4 (ANSI/NISO Z39.96-2024) [ref-type](https://jats.nlm.nih.gov/archiving/tag-library/1.4/attribute/ref-type.html) and [ref-list](https://jats.nlm.nih.gov/publishing/tag-library/1.4/element/ref-list.html); GROBID [PDF coordinates](https://grobid.readthedocs.io/en/latest/Coordinates-in-PDF/); Crossref [reference matching](https://www.crossref.org/blog/reference-matching-for-real-this-time/). These are structural precedents, not a claim of full standards conformance or parser accuracy.

## ESD migration: native World ingress

The legacy residual exporter in DASHI emits one candidate-only missing-fulltext
row per retained source. The native [ESD ingress](../../crates/sl-world-expansion-runtime/src/esd_retrieval_ingress.rs)
reads that contract directly, rejects contradictory replay and promotion, and
projects resolved rows into the existing [physical acquisition machine](../../crates/sl-world-expansion-runtime/src/sprint1_acquisition_machine.rs).
Unresolved rows (including rows without URLs) survive. A candidate URL is not
access permission. The persisted REL investigation queue is not an appropriate
prerequisite for initial document acquisition: its database owner requires an
existing persisted comparison. Retain the original screening and metadata
ledger separately.

The shared machine previously silently retained the first record for conflicting
logical/physical identifiers. It now rejects conflicting descriptors before
coalescing; identical requests remain idempotent. This preserves separate
logical bindings when multiple demands share the same physical object.

Remaining: connect governed provider/route resolution and bounded scholarly
transport to this ingress, attach canonical materialisation/PNF and citation
re-entry, migrate the ESD orchestration caller, and run native DB acceptance.
The ingress does not grant access or validate a provider's authority receipt.
Rust tests are source-written; no native execution or certification claimed.

### Replay integrity refinement

Transport digest v2 binds the ordered logical-to-physical relation and acquisition
path, not merely the set of requests, physical objects and fetches. Swapping the
targets of two demands while retaining the same object set changes the receipt.
Historical v1 digests are not rewritten or claimed equivalent to v2. Consumers
must retain the original historical receipt; new receipts use v2. The ESD
resolution-owner lookup now builds one ordered set instead of scanning the
retained corpus for every resolution. Native regression tests remain unrun.
