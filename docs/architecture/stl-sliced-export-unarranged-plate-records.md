# Unarranged fresh-STL sliced 3MF export plate record validation

Status: upstream parity fix for `--arrange 0 --slice 1 --export-3mf` on a single STL.
Upstream truth: OrcaSlicer v2.5.0 (`src/OrcaSlicer.cpp`, `src/libslic3r/PrintApply.cpp`,
`src/slic3r/GUI/PartPlate.cpp`).

## Upstream Boundary

- For a fresh STL input with `--arrange 0`, `OrcaSlicer.cpp:4699` does not call
  `PartPlateList::load_from_3mf_structure` (there is no `plate_data_src`) and no
  arrangement step assigns instances to a `PartPlate`. The STL is sliced directly
  at its raw pose (`PrintApply.cpp:193-225`), and the exported `<plate>` record
  in `Metadata/model_settings.config` carries no `<model_instance>` entries.
- For saved 3MF inputs (`full_saved_cli_slice == true`) or arranged fresh inputs
  whose plate membership was populated, `PartPlate.cpp:7490-7544` assigns every
  geometrically intersecting instance to the plate while omitting instances
  completely outside every plate.

## Ares Destination

- `crates/ares-core/src/project/export/sliced/package.rs`: pass
  `full_saved_cli_slice` to `records::check_instances`.
- `crates/ares-core/src/project/export/sliced/records.rs`: when
  `!full_saved_cli_slice && archive.plate_instances.is_empty()` (fresh STL with
  arrange disabled, cleared in `profiles/entry/load_settings.rs`), validate that
  every model object has captured sliced copies (`!counts.contains(&0)`); keep
  the strict monotonic `(model_index, instance_index)` and `counts == expected`
  check whenever `full_saved_cli_slice` is true or `archive.plate_instances` is
  populated.

## Scope

- Included: single-STL sliced 3MF export with `--arrange 0`, while preserving
  saved-3MF off-plate instance omission (`docs/architecture/saved-sliced-export-outside-plate-instance.md`).
- Deferred: multi-STL sliced export (`project/export/arranged.rs`) already
  handles `!arranged` separately.
