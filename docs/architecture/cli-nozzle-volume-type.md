# Native CLI nozzle volume types

The Orca-compatible project command accepts `--nozzle-volume-type` as a
comma-separated list in physical head order. The values use the names from
`PrintConfig.cpp:724–732`, such as `Standard,High Flow`.

## Source and destination

The source is OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).
`OrcaSlicer.cpp:1830–1837` reads the saved volume types. `3418–3431,3439–3442`
reads the command-line types when supplied and uses a per-head Standard vector
for an absent CLI option or an absent saved vector. `3865–3867` compares the
saved vector with the new one as one of the flush-matrix rebuild conditions.
`3965–3979,4007–4019` select the flush dataset by head and the effective type
and rebuild the matrix. The explicit vector also takes precedence over the
saved configuration at `4166–4168`.

`crates/ares-cli/src/args.rs` exposes the flag on the direct command and
`direct_project.rs` supplies it through `ConfigOverrides`. Reuse the typed
option decoder and the existing preparation context for the saved vector in
`crates/ares-core/src/options/flush_matrix/context.rs`. The comparison and
per-head dataset lookup stay in `flush_matrix.rs`. With no explicit flag, the
comparison uses the Standard vector and a triggered rebuild looks up the
saved types. With the flag, it compares the explicit vector and uses those
types for the rebuild and the effective project configuration. On a selected
plate in `Manual` mode with a nozzle rack, explicit fixed head types also feed
the volume assignments at `OrcaSlicer.cpp:6838–6867`. Apply those assignments
in `crates/ares-core/src/project/plate_config.rs` and preserve the per-filament
selection for heads with mixed inventory.

An explicit list shorter than the effective head count produces an input
error. The [short-vector decision](cli-nozzle-volume-short-vector.md) records
the source boundary. The switch from saved to explicit head volume is in scope
for this CLI preparation path. Live hardware and nozzle inventory management
are adjacent paths.

## Verification

Use a two-head 0.6 mm H2C with stock Standard and PLA Basic presets and two
synthetic cubes assigned to separate heads. The saved project uses Standard
and High Flow, an intentionally retained flush matrix, and direct tower
return. Compare the complete saved and explicit CLI outputs against Native
in both lanes. The run with matching explicit types retains its matrix. The
saved-project run with no flag rebuilds it. A deliberate change of the head
volume tests rebuild and dataset selection with an explicit flag. Exercise a
short list through Ares and assert an input error and absence of G-code.
