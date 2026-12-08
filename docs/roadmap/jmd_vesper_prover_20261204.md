# JMD Vesper original prover acquisition and production weld — 2026-12-04

Controlling goal: reuse JMD's actual proof-producing/evaluating machinery, not formalize the mathematical subjects of the example playbooks. The supersingular/Weierstrass work (Agda #1570, Lean #129) remains independently useful as acceptance material; it does not implement Vesper. The existing indexed JMD Wikidata producer (Lean #125, SLR #80) is a separate producer, not Vesper.

## Audited original sources and acquisition boundary

* [Vesper Studio README and examples](https://github.com/meta-introspector/vesper-studio/tree/820c230bc729a892d69abdd79eb7018f41dba361): sole main branch; README, licence and examples, no evaluator/parser/proof-codec implementation in the tree. README documents formula/staging -> playbook execution -> rendering, explicit macro phase, lower-stratum-only meta rewriting, prospective frame mutation, fuel-bounded shader evaluation, and library arithmetic recomputation.
* [Hesper Studio archived UI](https://github.com/meta-introspector/hesper-studio/tree/832c51448e4d3d60dd2ac326d4c42478720c163a), blob 85a2bbd3674c0863c1aa3a4511d60c58aa7b2f58: proof codec pane describes formula and staging as inputs, playbook as procedure, clip as output. Export YAML/IPDL/XML/CSV/text/JSON/envelope, import/compare, conformance, stego. The visible status is VALID · structure, not theorem validation. The MHT is HTML/CSS, not the executable producer. Searches for btnProofEnvelope, btnConformance and autoseek found only the UI/README.
* https://vesper.cicada71.net/ and https://hesper-beta.cicada71.net/ could not be opened by the available web access. No live deployment bundle, sample exported proof object, runtime version or semantic evaluator ABI acquired. Do not invent any of these.
* [Hesper Lean GPU project](https://github.com/meta-introspector/hesper/tree/38fba72000a0d39a0421c5911378df9d28f6aca9) is a separate source tree with circuit and verified-operator machinery. No identity with Vesper's runtime established.
* [Kant original proof codec](https://github.com/meta-introspector/kant-zk-pastebin/blob/13d92d97b9b89f9af94a35cb70436035bd2fd05a/web/docs/CODEC.md), [domain](https://github.com/meta-introspector/kant-zk-pastebin/blob/13d92d97b9b89f9af94a35cb70436035bd2fd05a/web/docs/DOMAIN.md) and actual [JS codec](https://github.com/meta-introspector/kant-zk-pastebin/blob/13d92d97b9b89f9af94a35cb70436035bd2fd05a/web/kant-codec.mjs) blob 6d7da2cdcd6259d1e7d0a71edd0c701b2e381260 are adjacent JMD exchange owners, not demonstrated to be Vesper's implementation. Canonical value trees preserve ordered/duplicate keys and arbitrary integers; syntax, structure, type and semantics differ. The codec does not prove claims. The feature/lean branch owns the fuller codec/domain proof spec per lean-gate README; do not infer it is in the currently inspected branch. The WASM gate concerns extracted content-addressed operations, not arbitrary mathematical proof generation. The server/lean-relay.mjs authentication code expressly contains placeholder checks; not an independent referee. The paste-to-proof skill documents an orchestrator but the original named proving scripts were not found by the repository search. Do not represent documentation as executed capability.

## Exact production cut

V0 acquire the original Vesper parser, macro/meta evaluator, proof-object constructor, semantic checker and codec/import/compare implementation, pinned to their actual source revision (or an explicitly versioned deploy artifact). Obtain unmodified exports of one proof object in every supported format plus conformance report and original input/playbook/output trace. Establish which entrypoints are actual proof generation, finite checking, rendering, or structural validation. No guessed wire format, no new theorem-specific Vesper engine.

V1 derive source-language semantics from those implementation owners. For program P, environment E, resource/seed/runtime coordinates R, keep actual Eval(P,E,R) -> (output, trace, errors, residual). Macro expansion and stratified prospective rewrites are part of execution identity, not merely rendering decoration. Prove/check original transition preservation and exact trace replay, including exhaustion and incomplete coverage. For sampled visual observations do not claim universal mathematical validity. Preserve source and failed/unresolved executions. Arbitrary JS, browser/time/network dependencies and unbounded work must remain explicit, never execute untrusted scripts in the SLR process.

V2 use native Rust SLR interfaces for exact registered demand -> original producer invocation -> candidate proof object, retaining original bytes and input/procedure/output dependencies. Reuse the existing formal proof bridge, original immutable byte store and registered-demand currentness; no new persistence schema. Derive the contract from V0, not a synthetic JSON struct. Keep candidate producer outputs distinct from independent kernel/referee evidence. Use the original codec only after actual cross-format conformance is established; independent verifier must resolve the exact claim and checker, not a status string or hash.

V3 share the actual proof-bearing computational trace (not just input reopen or repeated generated source) across demands with compatible producer/semantic/checker/dependency coordinates. Reuse DependencyDerivedMinimalInvalidationBidiExact, DependencyDerivedRecursiveParetoTruthMaintenanceBidiExact, FRACTRAN trace/consumer distinction and the existing SLR scheduler. Separate proof validity from current consumer use. Retain negative, discovery, coverage, formal and authority dependencies. Reuse existing authenticated H3/H6 reopen path only after referee admission.

V4 acceptance: same original Vesper executable, at least two distinct registered goals sharing a producer execution, exact proof-object roundtrip, independent validation, adversarial false claim with structurally valid export, resource exhaustion, changed parameter/dependency selective invalidation, and unchanged replay with zero unnecessary recomputation. Elliptic and non-elliptic playbooks are workloads only. Demonstrate native Rust integration and bounded 90-second checkpointed operation; no CI. Measure real computation and storage separately.

## Current status

V0 partial: interface and adjacent codec owner recovered; actual original Vesper runtime and exported proof bytes not acquired. V1–V4 blocked at original runtime boundary. No implementation or kernel acceptance asserted by this document. The prior indexed Wikidata shared module is retained unchanged. This is an explicit priority correction: do not close the Vesper prover goal by verifying further example mathematics or by adding a speculative adapter.

## Immediate integrated acceptance scope — 2026-12-05

Operator correction: the immediate SLR integrated specimens are GWB **and Vesper via JMD**. V0–V4 remain the existing original-producer contract, scoped initially to the actual Vesper demands needed by this specimen. GWB-only observation and indexed Wikidata JMD proofs cannot substitute for this leg. Recover the actual original producer/export first; use common PG acquisition, representation, proof-product retention, issuer/admission and changed-output owners without a second execution architecture. Full unrelated producer coverage is not a prerequisite to the bounded two-specimen run. No new implementation or executed acceptance asserted by this scope correction.

### V0 recheck (2026-12-05)

Studio main advanced to [22120181](https://github.com/meta-introspector/vesper-studio/tree/22120181fcb3bd96994ee7b0acdee9de7af8bca9).
The full tree still contains only README, licence, playbooks and example
support files. The releases list is empty. The deployment URLs still cannot
be opened with the available web access. No original evaluator or exported
proof object acquired. No invented producer ABI or structural-as-proof
substitution. The joint acceptance hold is a real external-source boundary,
not a reason to expand unrelated source semantics.


### V0 recheck (2026-12-06)

Studio main now at [bae1ab3b](https://github.com/meta-introspector/vesper-studio/tree/bae1ab3b8e2319ef91b97da37903c5a199214b56). The complete recursive tree remains example JS/playbooks, supporting markdown, licence and README, including new visual proof and symmetry examples. No original interpreter/checker/export implementation in that tree. The external acquisition hold remains; examples are not independent evidence or executable V0 contract. No speculative adapter added.
