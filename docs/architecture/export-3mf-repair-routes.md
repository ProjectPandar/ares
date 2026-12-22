# Spec — `--repair` on every `--export-3mf` route

## Upstream transform position

OrcaSlicer runs CLI transforms before orientation, arrangement, and any
action (`OrcaSlicer.cpp:4909`). The `repair` transform visits every volume
and calls `volume->repair(true, &stats, &error)`
(`OrcaSlicer.cpp:5246-5259`); `ModelVolume::repair` replaces the mesh and
restores painting when repair modifies it (`Model.cpp:3029-3048`). Failures
log a warning and leave the original volume
(`OrcaSlicer.cpp:5253-5256`, `Model.cpp:3035-3036`). Orientation
(`OrcaSlicer.cpp:5271-5286`), arrangement (`OrcaSlicer.cpp:5619`), and the
`export_3mf` action (`OrcaSlicer.cpp:6297`, `:6423-6425`, `:8081-8087`,
`:8377-8405`) all see the repaired geometry. The export sub-routes
(unsliced or sliced, saved or plain 3MF, STL or multi-STL) are CLI packaging
choices, not different transform timing.

## Included behavior in Ares

Use the existing `Project::repair_volumes` / `ImportedStl::repair_volume`
transform (`crates/ares-core/src/project/domain/repair.rs`), which delegates
to the shared `exact_cleanup_indexed_sliced` path
(`crates/ares-core/src/project/export_stl.rs` and
`crates/ares-core/src/project/export_stl/repair.rs`) and the exact-planar
hole fill documented in `cli-repair-planar-hole-fill.md`. No new repair
algorithm or CGAL port is added.

Every admitted `--export-3mf` route applies repair before geometry-consuming
steps when `--repair` is true:

- Unsliced saved 3MF: `crates/ares-core/src/project/export/saved_presets.rs`
  (`CliUnsliced3mf::export_with_refresh_and_overrides`, saved branch) calls
  `project.repair_volumes()` before `orient::apply`. This route was already
  wired (`saved-3mf-export-repair.md`).
- Unsliced plain 3MF: the same plain branch passes
  `PlainLoadOptions.repair` into
  `crates/ares-core/src/project/export/geometry/load.rs::plain`, which calls
  `project.repair_volumes()` after `prepare_plain` and before orientation and
  arrangement.
- STL inputs (unsliced, sliced, and arranged multi-STL):
  `crates/ares-cli/src/export_3mf/stl.rs::export_stl` repairs every imported
  `ImportedStl` through `ImportedStl::repair_volume()` before selecting the
  export or slice branch, after `export_3mf/stl.rs::import_models` applies
  the ordered ground transforms and after the technology check, matching
  `crates/ares-cli/src/direct_stl.rs`.
- Sliced saved 3MF: `crates/ares-cli/src/export_3mf/saved.rs::export` calls
  `CliSavedSlicedProject::repair_volumes()`
  (`crates/ares-core/src/project/export/sliced.rs`) after
  `check_post_process` and before upward-source extraction, preset refresh,
  plate validation, and slicing.
- Sliced plain 3MF with explicit presets and `--outputdir`:
  `crates/ares-cli/src/export_3mf/plain.rs::export` calls
  `CliPresetProject::repair_volumes()` before
  `slice_plain_3mf_for_export`.

Absent or false `--repair` leaves each route unchanged.

## Deferred behavior

A repair class the shared exact-cleanup path does not port returns the
existing typed `SliceError::UnsupportedProjectFeature` reason (for example
the named refusals in `cli-repair-multi-shell.md` and
`cli-repair-planar-hole-fill.md`, and un-remappable facet paint where
conflicting duplicate paint blocks face-provenance remapping). Every
`--export-3mf` route propagates that error through the existing export
failure mapping; no output archive is published and repair is not
silently skipped. This is stricter than Native's default-log
warning-and-keep-original behavior on a failed repair
(`OrcaSlicer.cpp:5253-5256`) and matches the refusal contract used by the
slice and export-STL routes. Upstream CGAL repair classes, hole
triangulation beyond exact-planar loops, and silent fallback on repair
failure remain out of scope.

## Verification

Native-backed `cli_repair_sliced` parity cases compare the exported 3MF mesh
(ordered vertices and triangles) on the plain unsliced, saved sliced, STL,
and plain sliced routes with `--repair`; a deferred facet-paint refusal
case asserts a non-zero typed refusal and no published archive.
