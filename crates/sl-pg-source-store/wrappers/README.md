# Native operational wrappers

Thin executable interfaces to `sensiblaw-pg-source-store`. Core operations, SQL, authority checks, persistence and reusable telemetry remain in `src/`. Cargo target names stay stable via explicit `[[example]]` paths. Genuine examples and independent acceptance comparators are not automatically wrappers. Move further operational entrypoints only after extracting reusable logic into its existing native owner and checking all callers; do not duplicate semantics here.
