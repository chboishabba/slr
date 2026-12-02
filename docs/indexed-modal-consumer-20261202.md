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
