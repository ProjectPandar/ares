# Saved sliced single-plate selection with a shared-mesh empty split member

## Boundary

OrcaSlicer v2.5.0 slices a saved BBL 3MF by plate selection:
`OrcaSlicer.cpp:6442` ("slice 0 means all plates, i means plate i"),
and the per-plate loop at `OrcaSlicer.cpp:6525` skips every
non-selected plate. Nothing upstream ties sliceability to the whole
archive's object set. For a split (shared-mesh) model the writer
emits a per-object member `3D/Objects/<name>_<backup_id>.model`
(`bbs_3mf.cpp:7360-7363`); for the second of two objects sharing one
mesh that member is empty (no `<resources>` content) and is a normal
by-product of every Native resave of a shared-mesh project, whether
or not a plate is later selected.

Included route:

```text
--slice 1 --arrange 0 --export-3mf export.3mf saved.3mf
--slice 2 --arrange 0 --export-3mf export.3mf saved.3mf
```

on a two-plate saved project whose two objects (one per plate) share
one mesh file, as written by a Native unsliced resave. Ares at
`f8e992ae5e` slices `--slice 0` on this input (both plates
byte-equal to Native after banner normalization, both lanes) and
slices either plate on the gcode-only route, but refuses `--slice 1`
and `--slice 2` on the sliced route with exit 243,
`unsupported 3MF export: additional saved archive members`. One
cause, checked in order:

1. `crates/ares-core/src/project/export/sliced.rs:258-270`
   (`export_with_report`) routes `selection != 1 || plates > 1`
   (without `--min-save`) to `export_selection`; the CLI gate at
   `crates/ares-cli/src/export_3mf.rs:70-76` already admits these
   selections, so neither is the refusal.
2. `crates/ares-core/src/project/export/sliced/selection.rs:43-44`
   scopes the project to the selected plate
   (`copy_for_slice` + `prepare_import_scope(selected)`), and `:91`
   calls `geometry::from_saved_selection(archive, (full, &scoped),
   ...)`.
3. `crates/ares-core/src/project/export/saved.rs:103`
   (`from_saved_selection`) drops explained empty split members via
   `saved_assets::drop_explained_empty_splits(&mut archive, project,
   additional)` with `project` = the scoped project. The helper
   (`saved_assets/unsliced.rs:35-52`) drops a member only when
   `has_no_mesh` and `explains(project, name)` hold; `explains`
   (`unsliced.rs:70-96`) requires an object in the given project with
   volumes sharing the mesh with an earlier object of the same
   project. For `--slice 0` the scope is the full project and the
   second object's empty split is explained by the first; for a
   single-plate selection the scope holds one object, so the split
   member is unexplained either way (no sharing partner for plate 1,
   no earlier owner for plate 2).
4. The member then reaches `saved_assets::load`
   (`saved_assets.rs:83`; `unsupported()` at `:88`, returned at
   `:135`) unclassified and the export returns exit 243.

Everything downstream of step 3 already handles single-plate
selection (measured `--slice 0` equality and gcode-only `--slice 2`
equality above; print-object ID allocation in `selection.rs`
deliberately uses full-project counts).

## Measured witness (Native first, both lanes)

Tracked fixture `tests/parity/custom-gcode-overview/two-plates.3mf`
(2 plates, objects 2 and 3, both named `cube10.stl`, sharing one
mesh) resaved through Native unsliced (`--arrange 0 --export-3mf`;
11 members including the empty `3D/Objects/cube10.stl_3.model`),
then sliced with `--slice 0|1|2 --arrange 0 --export-3mf`, Native
first, Ares at `f8e992ae5e` second on identical bytes. Native:
`--slice 0` exit 0 (18 members, both plate G-codes), `--slice 1`
exit 0 (14 members, `plate_1.gcode`, objects [2]), `--slice 2`
exit 0 (14 members, `plate_2.gcode`, objects [2]); Native
`--slice 1` vs `--slice 2` G-code differs (plate discrimination is
real). Ares: `--slice 0` exit 0 with both plates stripped-equal to
Native; `--slice 1` and `--slice 2` exit 243 as above, no export.
The `--arrange 1` variants refuse identically (measured both lanes,
Native first).

## Change

Pass the full project to `drop_explained_empty_splits` in
`from_saved_selection` (one argument change at `saved.rs:103`); the
helper, its naming/backup-id/mesh-sharing checks, and every other
call site stay unchanged. No new parameters or wrappers. The writer
never re-emits unselected objects' members (measured Native
`--slice 1` export: 14 members, no empty split member), so dropping
the member against the full project matches upstream for every
selection.

The same route must also carry the loaded `Thumbnail_Middle` /
`Thumbnail_Small` model metadata into the written model
(`bbs_3mf.cpp:6337-6341` reads them from `model_info`, `:1969-1970`
emplaces them back, cover relationships only filling absent items
at `:5160-5166`): the selection route currently derives cover
targets from the archive's root relationships alone, so a resaved
input whose model metadata carries the thumbnails (and whose root
rels carry no cover entries) loses both lines at byte 910 of
`3dmodel.model` (Native 1567 B vs Ares 1426 B). Mirror the
single-plate route (`sliced.rs` cover targets from
`model.thumbnails`, which `cover_thumbnails` already merged
fill-absent) on the selection route.

The mesh member name and object/component UUIDs carry the object's
backup id (`Model.cpp:747-760`: `set_object_backup_id` raises
`next_object_backup_id`, `get_object_backup_id` lazily assigns
`next_object_backup_id++`; called from the writer at
`bbs_3mf.cpp:7354`): objects whose imported UUID is the
shared/split `-71cb` variant carry no restored backup id, so their
fallback ids must also be derived in full-project order, or
`--slice 2` renumbers plate 2's object to backup 1 (member
`cube10.stl_1.model`, UUID `00000001-…`) where Native keeps backup
2 (`cube10.stl_2.model`, `00000002-…`).

## Verification

Failing-first parity tests in
`export_3mf_sliced::selection`: the two-plates fixture is resaved
through Native unsliced first, then `--slice 1` / `--slice 2` run
through both binaries on identical bytes with whole-archive
comparison (member order and content), report equality, and
per-selection plate/G-code assertions, in both lanes
(`--no-fail-fast`). Controls: the existing fixture-direct selection
tests (`--slice 0|1|2`) and the `export_3mf_sliced` cohort in both
lanes, tip vs base, zero pass-to-fail. Deferred: `--min-save` /
`--load-settings` with selection (deliberate CLI gate at
`export_3mf.rs:75`), support-blocker parts on the selection route,
more than two plates.
