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
