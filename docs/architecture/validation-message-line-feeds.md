# Validation message line feeds

## Upstream behavior

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) returns different newline endings from the two pre-generation prime-tower validators:

- `src/libslic3r/Print.cpp:1352-1357`, `compacted_wipe_tower_clearance_error`, returns the "No sparse layers" message without a trailing line feed.
- `src/libslic3r/Print.cpp:1737` returns `Prime tower is partially outside the printable area, and it cannot be printed.\n` with one trailing line feed.

`src/OrcaSlicer.cpp:7009-7016` records `got error when validate: ` followed by `err.string` at error severity and writes `err.string` followed by `std::endl` to stderr. Every log record also gets its own line feed. Therefore:

- compacted tower refusal: stderr ends in one line feed, and the log validation record ends in one line feed;
- estimated tower refusal: stderr ends in two line feeds, and the log validation record ends in two line feeds.

The typed `SliceError::LayeredPrintCollision` message must carry the exact `Print.cpp` message bytes, including the trailing line feed for the estimated-tower message.

## Rust boundary

- `crates/ares-core/src/print/validate/estimated_tower.rs` stores the estimated message with its trailing line feed.
- `crates/ares-core/src/print/validate/compacted_tower.rs` keeps its message without a trailing line feed.
- `crates/ares-cli/src/failure/mapping.rs` renders stderr for `LayeredPrintCollision` as `format!("{message}\n")`, matching `std::cerr << err.string << std::endl`. It must not add a second line feed based on whether the message already ends in one.
- `crates/ares-cli/src/diagnostics.rs::project_slice_error` already sends the message verbatim to `DiagnosticLog::error`, which appends one line feed per record.

## Included and deferred

Included: the estimated-tower message trailing line feed; unconditional one-line-feed stderr framing for layered collision errors; exact stderr and log bytes for the saved-route compacted and estimated tower refusals; the structured error message bytes.

Deferred: wrapping wording at `Print.cpp:1620`; validator predicates and geometry; the separate TiQ2 `unsupported ExtruderType=21840` model-warning log line; `--no-check` report detail; the `-59` triangle-limit log; template and volume diagnostics.

## Verification

Compare Native and Ares on saved-route R1 compacted-tower and TiQ2 estimated-tower inputs with both plate selectors in the Official and Seeded modes: exit code, stdout, stderr bytes, log bytes, report JSON and working-directory inventory. The saved-route estimated comparison checks the validation log record while leaving the deferred model-warning line outside the claim. Update the structured API expectation for the estimated message to include the upstream trailing line feed. Keep the compacted message expectation unchanged.
