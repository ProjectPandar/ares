# CLI repetitions export uses the arranged copy count

## Upstream Source Boundary
- `OrcaSlicer/src/OrcaSlicer.cpp:6100-6203`: when the requested repetition
  copies cannot fit on the selected plate, the CLI restores the original model
  and records the final arranged copy count instead of keeping every requested
  copy.
- `PartPlate.cpp:4785-4850`: `PartPlate::duplicate_all_instance` appends one
  copy per existing plate instance for each requested repetition (so several
  instances of one object yield several copies per repetition), then updates
  plate membership and identify ids.
- `OrcaSlicer.cpp:8130-8132`: the report's `sliced_count` follows the final
  arranged copy count.
- `bbs_3mf.cpp:7354-7460`: exported object resource names and build items use
  the final arranged model, not the CLI-supplied repetition number.

## Rust Destination Boundary
- `crates/ares-core/src/plater/arrange_job/cli.rs` records
  `cli_repetitions_arranged` / `cli_sliced_count` and clears restored backup
  identifiers when the arrangement falls back to the original model
  (`restore_without_fit`), so the writer allocates identifiers in write order.
- `crates/ares-core/src/project/domain/plater_edits.rs` provides
  `clear_object_backup_ids` and `retain_objects` for the arranged export model.
- `Project::cli_arrange_retry_ids` and `Project::cli_arranged_plate_reloads`
  record the copies and restored `partplate_list.load_from_3mf_structure()`
  calls after each failed arrange attempt (`OrcaSlicer.cpp:6100-6203`,
  `PartPlate.cpp:8537-8605,6577-6605`), and
  `sliced::object_ids::reloaded_plate_object_offset` charges the recreated
  plate and `Print` IDs to the exported print-object numbering.
- `project/domain/clone_object.rs::duplicate_plate_instance` keeps each source
  instance's `assemble` initialized frame on its copies (the Native
  `ModelObject::new_clone` copy preserves `m_assemble_initialized`), so the
  exported `assemble` block stays empty for originals without an assemble
  frame.
- `crates/ares-core/src/project/export/sliced/selection.rs::export_selection`
  maps arranged objects and copies back to their source saved object via
  `source_index_for_copy`, retains only the objects present in the sliced
  project, and clears restored backup state for copies created by an arranged
  repetition run so writer-order numbering matches Native.
- `crates/ares-core/src/project/export/sliced/repetitions.rs` clones the
  arranged copy set and appends copies without pre-assigned backup identifiers;
  `selection.rs` counts that first copy set on the geometry-reloaded selected
  plate (`PartPlate.cpp:8690`), matching the plate membership the arrange loop
  duplicates from.
- `crates/ares-core/src/project/export/geometry/many.rs` and
  `geometry/load/build.rs` keep saved spans ungrounded when trailing fresh
  inputs are merged, preserving arranged transform placement in mixed inputs.

## Included and Deferred Behavior
- **Included:** saved plates whose repetition copies exceed the plate capacity
  (`--repetitions 2`/`3` on `border-asis`, `border-mid2`, `two-asis`,
  `second-asis`), including a plate with several instances and a plate where
  only part of the requested copies fit; complete exported archives and
  `result.json` copy counts match Native.
- **Deferred:** no change to the GUI arrangement loop or to texture-paint
  loading.

## Verification
Parity tests run `--repetitions` with selected plates on the `backup-id-edges`
fixtures and compare complete archives with Native in both lanes; the wider
288-row matrix (`~/ares-evidence/coord/rel116/diag/ids2/cases.jsonl`) is
rechecked after the branch.
