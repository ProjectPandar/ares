# Type1 wipe tower for resolved mixed filaments

This slice ports OrcaSlicer v2.5.0 at `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`. Source paths below are relative to `src/libslic3r`. The [mixed filament layer runtime](mixed-filament-layer-runtime.md) supplies the resolved physical schedule and sublayer geometry.

## Prime tower admission

In `DynamicPrintConfig::normalize_fdm_2`, `PrintConfig.cpp:10481–10504` disables a requested prime tower for a single used logical filament only when `filament_is_mixed` contains no true values. The exception uses the configured flag vector. The sequential multi-object disqualifier still applies, and smooth timelapse and wrapping retain their existing precedence. `PrintConfig.cpp:10507–10515` disables independent support layer heights when the tower remains enabled.

Port the predicate in `crates/ares-core/src/options/project_fdm_normalization/stage2.rs` using the applied mixed-filament metadata in `crates/ares-core/src/project/effective_config/phases.rs`. Supply that metadata to both usage-dependent normalization passes, which match `PrintApply.cpp:1620–1621,2208–2216`. Keep the logical used-filament count at this boundary. `Print::has_wipe_tower` in `Print.cpp:5189–5207` then consumes the normalized request through the existing `wipe_tower::requested` path.

## Type1 planning and emission

`Print::_make_wipe_tower` builds resolved tool ordering before planning (`Print.cpp:5241–5254`). For each admitted layer, `Print.cpp:5365–5431` plans a same-tool entry at nominal print Z and tower layer height, seeds nozzle occupancy with the physical startup filament, and walks each distinct physical tool transition. The planner uses incoming and previous physical IDs to index the configured flush matrix for the head, marks eligible wiping extrusions, subtracts grab purge, and supplies the incoming filament's prime volume. `GCode.cpp:7539` selects the physical tool for the tower event before mixed geometry prints at its sublayer Z (`GCode.cpp:7817–7847,8044–8053,8120–8129`).

The Rust destination is `crates/ares-core/src/project_slice/gcode_emit/wipe_tower/type1/planning.rs` and its consumption by the existing Type1 dispatch. The existing `Plan` and finalized `LayerTools` are the Rust counterparts of the upstream plan and layer schedule. A mixed slot contributes its resolved physical IDs through that schedule. The configured slot count still sets matrix stride. The tower plan uses nominal heights and the object's extrusion uses the resolved sublayer heights.

This slice covers the X1 Carbon AMS single-head Type1 path with a linear two-component gradient and stock purge and temperature settings. Type2, automatic multi-head and carousel assignment, direction-dependent flush and incoming temperature checks, and the remaining mixed geometry cases in the layer runtime specification are deferred.

## CLI verification

Use a synthetic X1 Carbon saved project with a single logical mixed slot on one cube. Request a Type1 tower with the linear gradient active. Assert that the normalized request is retained, that the G-code contains physical tool changes in tower blocks, and that the model still emits complementary sublayers outside those blocks. As a control, request a tower on a synthetic one-filament physical print and check that normalization disables it. Check both projects against the complete ordered stream from the official and seeded OrcaSlicer CLI. Keep the prior towerless gradient and fixed mix cases and the two-physical-filament Type1 case in the focused run.

Commit the specification before the CLI witnesses. Record the witness discrepancy before editing production code. On the final committed tree, record both Native comparisons, raw CLI equality across core counts, formatting, both all-targets Clippy configurations, and the WASM check.
