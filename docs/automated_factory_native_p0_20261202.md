# Automated factory native P0 — proof -> dev -> run

2026-12-02. Production owner SLR/Rust only; ITIR-suite glue only. Worked objective: finish SMII against its original corpus, including actual CAD/3D observation and correction, not a software ticket. Canonical general factory phases: [ITIR #75](https://github.com/chboishabba/ITIR-suite/pull/75). Golden first: [Agda #1566](https://github.com/chboishabba/dashi_agda/pull/1566), commit 07ac637753896b3caaa33cb59c214c52d560a258, AutomatedFactoryAttemptWeldExact. No new axioms, source-written, kernel check pending.

## Reused owners and delivered native slice

- Existing sl-proof-search-loop frontier selector, CandidateMove and apply_assessments are reused; no replacement scheduler. Existing world_expansion_runner demonstrates prepare / execute / commit against the acquisition-specific state. Factory cycle is the multidomain specialization, not an authorization to replace legal acquisition.
- `crates/sl-proof-search-loop/src/factory_cycle.rs`: bounded recurrence, source/proof/context refs and retained residual coverage, exact action coordinate and trusted admission, durable fresh CAS before new effect, pending/held read-only reconciliation, actual artifact/observation and independently configured scoped verification, refuted repair and retained feedback, re-entry into existing candidate frontier. Accepted means the supplied trusted scoped check passed, not theorem payment or automatic merge. Candidate payments remain experimental_candidate_only; no global completeness claim. Verified checks without satisfied targets may count as scoped observations, NOT as verified progress for five-cycle acceptance.
- Existing scheduler/frontier types are now serializable for exact native replay. Scheduler reuses already-workspace-locked serde; Cargo.lock updated only for this direct dependency edge, not a new package/version.
- `crates/sl-world-store/src/factory_journal.rs`: explicit migration in the existing PG WorldStore, objective-keyed state and append transition rows, atomic exact bytes+sequence CAS. No new database, SQLite, file ledger or automatic migration. The first native cut stores full snapshots to preserve restart fidelity; later optimize sparse transition/delta retention only after actual P0 evidence. Administrator-owned schema/role, actor roles must not write; role provisioning and acceptance not yet executed.
- `crates/sl-world-expansion-runtime/src/factory_runtime.rs`: canonical versioned snapshot encoding and journal adapter; immutable objective and policy, no overwrite. `factory_ports.rs`: bounded native configured child-process transport, distinct orient/admit/dispatch/reconcile/verify profiles, no shell or actor-selected executable, environment allowlist, typed result; timeout/error on effects => unknown, never resend. Configured programs and verifier principals are trusted deployment boundary, not authenticated merely by a string; no general sandbox or child-descendant cancellation guarantee. Actual source-bound formal receipt payment remains the existing sl-formal-proof-bridge owner's responsibility.
- `sl-factory` native operator CLI: explicit install-schema, init, status and run; no schema/write or effect on status. run bounded to 100 steps; each configured port call <=90s. Whole-run elapsed/progress and resource scheduling not yet bound. Configure local serialized coordinator, not parallel effects.
- ITIR #75 adds read-only `itir.ao.factory_status` invoking this native binary, operator-configured single objective. No new Python production logic or remote mutation endpoint.

## Exact correspondence and remaining P0

| Weld | Written now | Actual missing composition |
|---|---|---|
| W0 objective/frontier | typed campaign + existing candidate frontier/selector | real complete SMII source inventory, original intent and current frontier producer |
| W1 context | source/proof/reopen refs + retained residual coverage gate | native SLR/PG materializer, revision and source digest validation, actual provider window reconstruction |
| W2 action | native admitted attempt + exact durable CAS; bounded external tool ports | bind to real T3/ChatGPT operation IDs, existing #64 queue/event source, migrate provisional Python ACP/AO lifecycle into Rust, bind actual CAD execution tools and protected profiles |
| W3 observation | exact attempt/artifact/environment + separate scoped check interface | real independently authenticated verifier receipt, formal proof bridge payment, actual SMII rendered/mesh comparison and existing gates |
| W4 continuation | native recurrence, failure feedback, candidate frontier transition, PG history | actual producer/reopen dependency cone, new residual creation/reopening, live recovery and no blind resend across real provider, five actual verified advances |

The original CAD goblin diagnosis remains a withheld target for the actual acceptance agent, not a hardcoded planner. Reuse SMII's existing renderer/lineage scripts and receipt readers. Do not ask operator to run an incomplete campaign; complete the real source, action and referee adapters before end-to-end invocation. Existing Python ACP and AO launch prototypes remain provisional and are NOT approved production paths. No need to expand Karp or any other independent maths programme.

## Written local acceptance instructions (not request to execute now)

After the above real adapters and authorized deployment profiles are complete, use the existing Agda sanctioned `scripts/run_agda29_parallel_check.sh` entrypoint against the exact golden module/head (consult repository script options; no bare agda). In SLR:

```sh
cargo test --locked -p sensiblaw-proof-search-loop factory_cycle
cargo test --locked -p sensiblaw-world-store factory_journal
# Explicit isolated DB only, never the user's production corpus:
cargo test --locked -p sensiblaw-world-store factory_journal_exact_cas_two_connections -- --ignored
cargo build --locked -p sensiblaw-world-expansion-runtime --bin sl-factory
```

The ignored live PG test requires SLR_FACTORY_TEST_DATABASE_URL explicitly pointed at a disposable database. It uses two independent connections and tests exact-byte/sequence CAS, no overwrite, stale writer rejection and append history. Source-written tests cover five candidate advances plus rejected repair, stale artifact, actor self-check, dropped context, unknown effect reconciliation, failed before/after-effect CAS and serialization authority boundary. Test port fixtures are not real SMII results.

Native CLI contract (operator-owned environment and profile, not agent payload):

- `sl-factory install-schema` explicit migration, SLR_FACTORY_ENABLE=1, approved coordinator DB role. Do not run on existing production schema until owner approval.
- `sl-factory init OBJECTIVE` reads one typed Campaign JSON from stdin, initial Ready sequence 0; source inventory/frontier produced by actual SLR intake, not fabricated from fixture.
- `sl-factory status OBJECTIVE` read-only, no implicit create; expose in ITIR with ITIR_SLR_FACTORY_BIN and ITIR_SLR_FACTORY_OBJECTIVE.
- `sl-factory run OBJECTIVE STEPS` SLR_FACTORY_ENABLE=1 and SLR_FACTORY_PORT_PROFILE absolute protected JSON path. Profile defines orient, admit, dispatch, reconcile, verify, verifier_ref. Each command port: absolute executable, fixed args, cwd, timeout_seconds (1..90), explicit env_passthrough. Request JSON `{"schema":"slr.factory_port.v1","kind":"...","input":...}` on stdin; one typed JSON response on stdout. Orient returns WorkProposal array, admit exact key/admission_ref, dispatch/reconcile EffectResult, verify ScopedCheck. No actor DB credentials, no actor write to profiles/independent verifier/journal. Local configured program is not sandboxed by cwd; real physical effects require separate approval and safety.
- Unknown outcomes hold and reconcile read-only; never delete rows to retry. No actual ports supplied yet for SMII, T3 or authenticated referee. Do not treat fixture candidate payments as proof.

Execution status: exact-head Rust/Agda/PG/ITIR tests not executed here (no compiler or live PG/ITIR/T3 access). GitHub source commits only, no CI, no schema applied, no effect invoked. No five-cycle or physical acceptance claimed.
