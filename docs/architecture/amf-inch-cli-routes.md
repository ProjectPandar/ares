# AMF inch inputs across CLI routes

## Upstream boundary

- `OrcaSlicer.cpp:1740,1758-1768`: `is_bbl_3mf` is reset per input and set by
  `Model::read_from_file` for an AMF with `unit="inch"`; a BBL-family input
  sets `need_arrange=false` and keeps `plate_to_slice`.
- `OrcaSlicer.cpp:2042-2046`: after the input loop, a non-BBL input resets
  `plate_to_slice` to 0. A final AMF inch input keeps the selector, while a
  following ordinary input resets it but retains the config keys already seeded
  by the earlier BBL input (`OrcaSlicer.cpp:1894-1896,1994-1996`).
- `OrcaSlicer.cpp:4938-4959`: `--repetitions > 1` is rejected only when
  `plate_to_slice == 0` or the selected plate exceeds the plate count. With a
  BBL AMF and `--slice 1`, `duplicate_count` reaches the per-plate arrange.
- `OrcaSlicer.cpp:5325-5326,5677,8130`: `duplicate_count > 0` turns arranging on
  even when the BBL load skipped auto-arrange; `PartPlate::duplicate_all_instance`
  copies the selected plate's instances and the result reports `sliced_count`.
- `OrcaSlicer.cpp:7196-7205` / `CLI_GCODE_UNPRINTABLE_AREA`: when BBL inch
  loading skips auto-arrange, `--slice 0 --export-3mf` slices at the file's
  coordinates and reports the printable-area failure instead of arranging first.

## Rust destination

- `export_3mf/models.rs` keeps the AMF inch flag when building the sliced model,
  suppresses automatic arrangement for inch AMF unless `--arrange 1` or
  repetitions require it, admits repetitions before slicing with the BBL plate
  selection, and passes repetitions to the slicer context.
- `direct_stl.rs` / `direct_stl/arrange.rs` admit repetitions after loading the
  input, only for a single inch AMF with `--slice 1`, and choose the same
  arrangement mode (including the forced arrangement repetitions trigger).
- `project_slice/cli_stl.rs` passes a selected plate when the last input is an
  inch AMF and carries repeats into `ProjectInput::Model`.
  Fresh positional models have no archive plate scope, so the selected plate
  must not rematerialize or normalize their volume offsets before orientation;
  an inch AMF keeps its unpaged import scope and orientation recenters volumes
  around the origin as Native `orient(ModelObject*)` does (`Orient.cpp:625-636`).
  `profile_entry/load_helpers.rs` arranges a repeated plain model through the
  per-plate arranger without cloning: a fresh AMF plate carries no loaded
  instance records, so Native `duplicate_all_instance` adds no copies and the
  arranger places the single original object; the requested count is still
  recorded as `sliced_count`.
- `ProjectDocuments` records that an AMF inch input was seen. The settings
  composition and unsliced export paths seed the BBL collection defaults for
  that marker, while keeping the final input's BBL flag for process columns and
  prime-tower decisions; a later ordinary input therefore still leaves
  `upward_compatible_machine`, `print_compatible_printers`, and
  `different_settings_to_system` present.

## Included behavior

- `--slice 0 --export-3mf` with plain or zipped inch AMF returns the same
  printable-area failure as Native.
- `--repetitions 2 --slice 1` with inch AMF arranges two copies and reports
  `sliced_count: "2"`, matching Native with or without presets.
- `inch.amf` followed by a millimeter AMF keeps the seeded defaults in exported
  settings, 3MF metadata, and sliced G-code for export, slice, and arrange routes.

## Deferred behavior

- Repetition admission and duplication for saved BBL 3MF projects keep their
  existing path. Non-BBL fresh inputs continue to reject `--repetitions`.

- `--export-stl` / `--export-stls` of an inch AMF keep the object at the file's
  coordinates (no auto-arrange and no Z ground): the geometry loader carries
  `use_inches` into the mesh's BBL-family flag so the arranged export chooses
  `Placement::None` and preserves its raw pose, matching Native's
  `need_arrange=false` load. Normal AMF inputs retain their existing arrange
  path.
