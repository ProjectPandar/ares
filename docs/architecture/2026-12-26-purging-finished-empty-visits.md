# TODO 457 — Emit `; PURGING FINISHED` Before Empty Instance Visits (`GCode.cpp:7598-7602`)

## Upstream Boundary
- `OrcaSlicer/src/libslic3r/GCode.cpp:7598-7603` (`GCode::process_layer_single_object` / `process_layer`):
  ```cpp
  for (int print_wipe_extrusions = is_anything_overridden; print_wipe_extrusions >= 0; --print_wipe_extrusions) {
      if (is_anything_overridden && print_wipe_extrusions == 0)
          gcode += "; PURGING FINISHED\n";

      for (const InstanceVisit &visit : instance_visits) {
          ...
      }
  }
  ```
- When `is_anything_overridden` is true on the current layer, upstream emits `; PURGING FINISHED\n` at the start of the `print_wipe_extrusions == 0` (normal) pass unconditionally — even when `instance_visits` is empty for the current tool (e.g., a dedicated `wipe_tower_filament` tool that only visits the prime tower on that layer).

## Rust Destination Boundary
- `crates/ares-core/src/project_slice/gcode_emit/layers/drive.inc` (per-tool wiping/normal pass dispatch)
- `crates/ares-core/src/project_slice/gcode_emit/layers/tool_entry.rs` (remove the per-entry `purging_finished` flag)

## Included
- Emit `; PURGING FINISHED\n` at the start of the `tool_buckets::Pass::Normal` pass whenever `wiping.has_overrides()` is true, before iterating `tool_entries.visits`.
- Remove the `purging_finished` field and branch from `tool_entry::Input` and `tool_entry::emit`.

## Deferred
- None; layers without wiping overrides (`!wiping.has_overrides()`) remain byte-identical.
