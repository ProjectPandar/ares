# Saved 3MF CLI `--align-to-y-axis` Forwarding

## Upstream Source Boundary

- `OrcaSlicer/src/OrcaSlicer.cpp:1600-1603`: Records an explicit `--align-to-y-axis` CLI flag as `std::optional<bool> align_to_y_axis`.
- `OrcaSlicer/src/OrcaSlicer.cpp:5503-5507,5978-5982`: Applies the explicit `align_to_y_axis` override (otherwise defaulting to `printer_structure == PrinterStructure::psI3`) before `arrangement::update_selected_items_axis_align` on both selected-plate (`--slice K`) and all-plate (`--slice 0` / `--export-3mf`) CLI arrangement passes for saved 3MF projects.

## Rust Destination Boundary

- `crates/ares-cli/src/direct_project/context.rs`: Forward `args.arrange.align_to_y_axis` onto `SlicerContext` via `.with_cli_align_to_y_axis(...)` for direct saved-project `--slice` routes.
- `crates/ares-core/src/plater/arrange_job/cli.rs`: Accept `align_to_y_axis: Option<bool>` in `arrange_cli_saved_project` and pass it into `AssemblyArrangeOptions`.
- `crates/ares-core/src/project_slice/state/placement.rs` (and sibling `arrange_cli_saved_project` callers in `assemble.rs`, `inspect_project.rs`, `load_helpers.rs`, `export_stl/geometry/saved.rs`, `settings_export.rs`): Forward `align_to_y_axis` into `arrange_cli_saved_project` instead of dropping it to `None`.
- `crates/ares-cli/src/export_3mf.rs`, `crates/ares-core/src/project/export/saved_presets.rs`, and `crates/ares-core/src/project/export/saved_presets/orient.rs`: Include `align_to_y_axis: Option<bool>` in `ArrangeFlags` for unsliced saved-3MF `--export-3mf`.

## Included Behavior

- Saved 3MF with `printer_structure = "i3"` and `--arrange 1 --align-to-y-axis=0` disables Y-axis alignment on `--slice 0`, `--slice 1`, and unsliced `--export-3mf`.
- Saved 3MF with `printer_structure = "corexy"` and `--arrange 1 --align-to-y-axis=1` (or bare `--align-to-y-axis`) enables Y-axis alignment on `--slice 0`, `--slice 1`, and unsliced `--export-3mf`.

## Deferred Adjacent Behavior

- `--export-settings` saved-project arrange metadata (`settings_export.rs` passes `None` until `--align-to-y-axis` is threaded into `SettingsExportArrange`).
