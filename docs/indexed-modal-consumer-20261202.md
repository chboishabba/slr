# Candidate-only indexed modal receiver

Golden Agda PR: https://github.com/chboishabba/dashi_agda/pull/1563.
Original sources: Nuel Belnap (1977), J. Michael Dunn (1976), Chance Chapman
(2026), DOI 10.31979/2151-6014(2026).170205. Chapman owns the published modal
specification/results; DASHI owns the existing signed ternary and evidence
carrier and independently authored mask/coverage weld. JMD's documented
geometry prompts and North Star remain distinct from DASHI formalization.
This Rust code is a receiver of that golden contract, not a new logic authority.

The public sl-core::modal_consumer::evaluate_modal_candidates interface consumes
canonical EvidenceObservation objects, with explicit claim, logical-negation,
scope, accessibility and snapshot identifiers. Qualification and domain receipts
are external references, not verified proofs. Every observed row represents a
fixed valuation in that snapshot, not a partial support update. Changing the
valuation requires a new snapshot or upstream qualified reconstruction.
Reject duplicate contexts, wrong scope, invalid evidence revisions, undeclared
contexts and empty provenance. No parser inference or source truth promotion.

Four-bit order T,F,B,N. Distinct observed valuations yield candidate witness
IDs even with incomplete declared coverage. UniformOnDeclaredDomain is ONLY
a relative finite result, not global necessity. Missing contexts are returned
for acquisition; empty domain is explicit. Existing canonical evidence is
retained, not replaced by mask. Rust tests source-written; execution pending.
No Cargo.lock or dependencies changed. No SensibLaw/Python implementation.
Next: bind qualified valuation producer and verified domain coverage to persisted
world and native ITIR caller; route missing-context IDs through residual planner.
Learner must consume as auxiliary evidence, not a mandatory generation dependency.

## Persisted-world / proof-frontier / auxiliary cut

- sl-pg-source-store::modal_world reads existing source statements, exact corpus
  spans and qualified PNF observation links in a repeatable-read read-only
  transaction. Context qualification references bind claim, negation, scope,
  accessibility, snapshot, polarity pair and exact statement/observation/revision/span
  coordinates. They must be deposited by an independently reviewed producer;
  computing the hash does not constitute admission. Missing links remain residual.
- sl-proof-search-loop::modal_frontier uses existing ProofFrontier, ProofResidual,
  ResidualRouting and select_for_proof_residual. Only declared context targets
  with exact source/object and discovery parent can compete; unknown targets
  remain Underidentified. A closed modal consumer does not pay other gaps.
- sl-core::modal_consumer::modal_auxiliary_readout retains mask and coverage
  residual even after positive diversity closure. This is a learner-facing
  interface, not integrated model training or a truth label.
- No new tables, dependencies, Python semantics or Cargo.lock modifications.
  Persisted source qualification producer, live DB replay, native ITIR binding
  and actual learner integration still unpaid. No kernel/Rust runtime claim.

## Explicit review and native CLI

Revised admission: original statement-observation links are immutable and must
not be rewritten. A modal qualification digest is the semantic ref of a new
existing-workstation ClaimContestation ReviewItem. The prepare command creates
pending items only; operator Qualify is required. The read command checks the
current qualified item and an explicit persisted qualify receipt, then reopens
the original source/span/observation links in one repeatable-read transaction.
No new evidence schema; source/claim review is not truth or authority.

Native ABI: sensiblaw indexed-modal prepare REQUEST.json (explicit mutation:
creates pending review items); sensiblaw indexed-modal read REQUEST.json
(read-only, schema slr.indexed-modal-receipt.v1). Request schema
slr.indexed-modal-request.v1. JSON input has scope, declared_contexts,
domain_receipt_ref, bindings (context_ref, supports, countersupports, evidence
list with statement_ref, observation_ref, source_revision_ref, exact_span_ref),
consumer_ref, frontier_ref, targets (context_ref, source_or_object_ref,
discovery_parent_ref), salience. Output retains qualification and operator
receipt IDs, valuation witnesses, exact residuals and auxiliary coverage.
No Python semantics. Tests source-written, no live DB or compiler run.
Open: actual ITIR caller, live source-backed acceptance, automatic recursive
candidate discovery and active unified learner training. The explicit operator
gate is intentional, not an automated truth decision.
