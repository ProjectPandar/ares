# CLI `--assemble` keeps pre-assemble plate ownership and locks

## Upstream source boundary

OrcaSlicer v2.5.5 (`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`):

- `src/slic3r/GUI/PartPlate.cpp:8641-8794` (`PartPlateList::load_from_3mf_structure`):
  creates every saved plate with its own lock and settings, ignores the saved
  `<model_instance>` lists for membership, and ends in `reload_all_objects()`
  (`:7594-7648`) so each object instance is assigned geometrically before the
  CLI transforms run.
- `src/OrcaSlicer.cpp:4974-4999` (the `--assemble` transform): merges every
  input model object's volumes into one new `"Assembly"` object with one
  default instance, and replaces `m_models[0]`. It does **not** touch
  `partplate_list`: the plate count, plate metadata and lock flags survive,
  and the retained `obj_to_instance_set` pairs are still keyed by object and
  instance index. After the collapse only pair `(0, 0)` still names the model,
  so on whichever plate held the original first object's first instance, the
  assembly inherits that plate's ownership and lock; every other plate remains
  empty (its stale pairs no longer name a model instance).
- `src/slic3r/GUI/PartPlate.cpp:7721-7764` (`preprocess_arrange_polygon`):
  an instance whose plate is locked is put into the locked list and is never
  arranged. `:7929-7975` (`postprocess_bed_index_for_selected`) steps an
  arranged item's bed index past locked plates before choosing its bed.
- `src/slic3r/GUI/PartPlate.cpp:8478-8510`
  (`rebuild_plates_after_arrangement`): reloads geometric membership after
  arrangement, then deletes trailing empty/outside-only plates (even if such a
  trailing plate is locked), skips trailing locked plates that still have
  printable instances, and stops at the last non-empty unlocked plate. The
  first plate is never recycled by this loop.

Two observable consequences for a saved multi-plate project:

1. `validation/print-bed-two-plates.3mf` has its only object on plate 2; with
   plate 1 locked and empty,
   `--assemble --arrange 1 --export-3mf out/o.3mf` keeps plate 1 locked and
   empty, keeps plate 2 unlocked and holding the arranged assembly, and keeps
   both `plate_1` and `plate_2` in `filament_sequence.json` (the native lane
   already produces this for `--arrange 1 --export-3mf` without `--assemble`).
2. With plate 2 locked and plate 1 unlocked,
   `--assemble --arrange 1 --slice 0 --export-3mf out/o.3mf` retains the
   assembly on locked plate 2, so no selected/arrangeable object exists and
   the command finishes with the same `-50` / exit `206` refusal as the
   non-assembled `--arrange 1 --slice 0 --export-3mf` route.

## Cause in Ares

`project/domain/assembly/assemble.rs::assemble_loaded_archive` chooses
`owner_plate` from `import_scope` and defaults to plate 1 when no single-plate
selection exists. It then rebuilds the plate records with the new identity
only on that owner plate. For a saved project whose original first object lives
on a later plate, this moves the assembly to plate 1, discarding the
pre-assemble ownership retained by the upstream `partplate_list`:

- with plate 1 locked, the assembly becomes locked on plate 1 and the empty
  plate 2 is recycled, so `model_settings.config` and `filament_sequence.json`
  lose plate 2;
- with plate 2 locked, the assembly is falsely moved to unlocked plate 1, so
  `--arrange 1 --slice 0 --export-3mf` succeeds instead of issuing the native
  locked-plate refusal.

## Belt fixture consequences seen by the extended matrix

The extended matrix puts a locked plate on the belt fixture
`belt-brim-fallback/auto-brim-on-both-plates.3mf` and runs the same assemble
commands. With plate 2 locked the assembly stays on unlocked plate 1 and the
slice runs; the following two pre-existing assemble-route differences then
appear (also without any lock; with plate 1 locked and its assembly held on
that locked plate, both engines refuse the slice):

- `--assemble --arrange 1 --export-3mf` writes `flush_volumes_matrix` as the
  16-element typed default instead of the single zero rebuilt for the one
  filament. Native runs the `OrcaSlicer.cpp:3918-4080` flush rebuild when the
  saved project has no matrix; the assemble unsliced settings branch called
  `write_flush` directly and skipped `prepare_flush`.
- `--assemble --arrange 1 --slice 0 --export-3mf` slices the assembled cubes at
  a shifted position and with different layer count. `assemble_loaded_archive`
  changed each copied volume's `id` and `mesh_preparation.key` but left its
  stale `mesh_preparation.component`/`init_shift`; the later live-slice mesh
  materialization (`bbs_3mf.cpp:4939-5060`) reapplied that stale frame.
  `ProjectVolume::reset_live_mesh_preparation` already rebinds a volume to its
  materialized live frame for GUI assembly (`assemble-live-mesh-preparation`).

## Destination

- `crates/ares-core/src/project/domain/assembly/assemble.rs`: resolve the
  assembly's destination plate as the pre-assemble geometric holder of the
  original `(object 0, instance 0)` when the import scope is not a single
  selected plate. Keep the existing selected-plate behavior for
  `ImportScope::Plate(id)`, fall back to the pre-assemble runtime membership of
  `(0, 0)` when no geometric plate matches, then to plate 1. Keep the complete
  plate list and its saved records/locks, put the new `"Assembly"` identity
  only on that plate, and retain that plate's pre-assemble entries in
  `cli_assembled_plate_entries`. Reset each copied volume's live mesh
  preparation after assigning its new id.
- `crates/ares-core/src/project/domain/placement.rs`: share the instance
  convex-hull bounding box and geometric plate lookup with the saved-project
  membership code so this uses the same hull bounds and plate intersection
  rule as `PartPlateList::reload_all_objects`.
- `crates/ares-core/src/project/export/assemble/package.rs`: for saved
  unsliced assembly exports, capture a `PreparationContext` from the saved raw
  settings and run the normal `prepare_flush` path before normalizing the
  exported `project_settings.config`.

## Included and deferred

Included: saved multi-plate `--assemble` routes for unsliced/arranged exports,
sliced exports, `--export-settings`, repetitions, orientation, rotations, belt
and multi-head inputs, and all plate-lock placements (first, middle, trailing,
occupied, all locked). The locked-plate matrix extends beyond the original
two-project nine-command matrix to three-or-more-plate, occupied-locked,
middle-locked, all-locked and belt fixtures and to the assemble/arrange flag
combinations.

Deferred: the native `00000.log` diagnostic differences already tracked outside
this route (the CLI log file's platform/environment lines), and GUI/web
`--assemble` equivalents that do not load saved plate records through the CLI
transform loop.
