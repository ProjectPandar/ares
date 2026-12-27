# Out-of-Range Slice STL Export and Non-Printable Plate Reports

## Upstream Boundary

- `OrcaSlicer.cpp:2042-2045`: a non-BBL input with positive `--slice` resets `plate_to_slice` to 0 before the action loop; `:6443` restores the configured value inside the slice action, and `:7880` skips every plate whose 1-based index differs from `plate_to_slice`. A single geometry/plain-3MF input therefore slices nothing for `--slice 2`, while `--export-stl` still runs and the final `record_exit_reson` (`:8133`, `:535-586`) writes `result.json` with `plate_index: 2` and `error_string: "Success."` once the export has created the output directory.
- `OrcaSlicer.cpp:6928-6932`: after `print->apply`, `sliced_info.layer_height`, `wall_loops` and `sparse_infill_density` are copied from the print config before `print->validate` and `print->empty` (`:7047-7055`); the 206 `CLI_NO_SUITABLE_OBJECTS` exit therefore records the real config values instead of zero.
- `Model.cpp:480-486`: `--export-stl` routes `.step`/`.stp` to the unknown-format refusal (`CLI_DATA_FILE_ERROR`, exit 250) during model reading, before any slice action or plate selection is evaluated.

## Rust Destination

- `crates/ares-cli/src/dispatch.rs`: `ExportStl`/`ExportStls` actions reject unloadable inputs before the action loop; when a slice action ran before STL export and the output directory did not yet exist, the deferred success report is written after the export with the selected plate index and any slice outcome.
- `crates/ares-cli/src/direct_project.rs`: non-BBL selections beyond `cli_plate_count()` return an empty slice outcome (report-only), and `sliced_plate` config fields are populated before slicing so failures after apply keep the real values.
- `crates/ares-core/src/project/domain/plate_selection.rs` / `profiles/entry/cli_presets.rs`: expose the loaded plate count for that check.

## Included Behavior

- `--slice 2 --export-stl --outputdir out` for one STL, OBJ, AMF, DRC or plain 3MF matches Native exit 0, `result.json` with `plate_index: 2`, and exported STLs.
- `.step`/`.stp` with `--export-stl --slice 1`/`-1` in either order exits 250 with Native's unknown-format stderr.
- A plate whose only instance has `printable="0"` exits 206 with `result.json` carrying the configured `layer_height`, `wall_loops` and `sparse_infill_density`.

## Deferred Behavior

- Slice-0 multi-plate precheck failures keep their existing report path.
