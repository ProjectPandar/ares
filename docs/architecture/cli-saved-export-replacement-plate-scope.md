# Saved sliced export with loaded presets keeps all-plate scope

Reference: OrcaSlicer v2.5.0, `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.
Upstream paths below are relative to `src/` unless noted.

## Upstream boundary

- `OrcaSlicer.cpp:1640` chooses importer object membership from the CLI plate
  selection before placement. `--slice 0` selects all plates; `--slice 1`
  selects plate 1.
- `bbs_3mf.cpp:2202-2221` filters loaded objects by the selected plate's
  model-instance records only after the importer has allocated them.
- `OrcaSlicer.cpp:5067-5283` and `:6297-6441` then slice/export the selected
  plate; loading `--load-settings`/`--load-filaments` does not narrow an
  all-plates selection to plate 1.

## Ares boundary

- `crates/ares-core/src/project_slice/validated/replacement.rs`
  (`slice`: `LoadSettingsSliceRequest.plate`)
- `crates/ares-core/src/project_slice/validated.rs`
  (`slice_loaded_project_plate_with_archive` forwarding the request plate)
- `crates/ares-core/src/project/export/sliced.rs`
  (`export_inner`: `DirectProjectSliceRequest.plate`)

## Included behaviour

- The replacement branch of a saved sliced export forwards the actual
  requested plate (`None` for `--slice 0` / all plates, `Some(1)` for
  `--slice 1`) instead of hard-coding plate 1.
- With `--slice 0 --export-3mf` and loaded presets, an object that is not
  listed in the plate's saved model-instance records remains in the loaded
  project and reaches slicing, just as on the no-preset route and in the
  original.
- `--slice 1` keeps its existing single-plate filtering.

## Deferred

- No change to the importer's object/plate mapping rules themselves.

## Failure modes

- Hard-coding plate 1 in the replacement profile request applies the
  single-plate membership filter even to `--slice 0`. A project whose saved
  plate metadata does not list an object (for example a missing object-id
  record) loses that object and reports exit 206 "nothing to slice" instead
  of the original's slicing result.
