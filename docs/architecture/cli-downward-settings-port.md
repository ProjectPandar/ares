# CLI `--downward-settings` machine loader and plate bounds

Upstream authority: OrcaSlicer v2.5.0-beta `345efec64c7b95a05ce5cf96df0dde66a158835c`.

`OrcaSlicer.cpp:4723-4895` loads each `--downward-settings` file with the same
`load_config_file` / `resolve_preset` path as `--load-settings`
(`:2205-2275`, inheritance and untyped probing), rejects a resolved type other
than `machine` or a source other than `system` with the zero return code path
at `:4745-4750` (recording `CLI_CONFIG_FILE_ERROR` text in `result.json`), then
derives printable geometry from the resolved config:

- `printable_area` uses the bounding box of every point when it has at least
  four points; a shorter/empty vector leaves the struct start values.
- `bed_exclude_area` and `wrapping_exclude_area` use points 0 and 2 for their
  offset and extent.
- `extruder_printable_area` with a matching `extruder_printable_height` length
  intersects the per-extruder boxes with the printable box and takes the
  minimum nullable height (`:4772-4800`).

`crates/ares-core/src/downward.rs` owns this port plus the plate check. The CLI
only reads preset files/sources and passes `LoadSettingsFile`/`LoadedPresetSources`
to `ares_core::load_downward_machine`. Plate sizes come from the
`plate_obj_size_infos` bounding boxes after `check_plate_wipe_tower`
(`:4540-4600`): a printable prime tower is merged with its brim into the plate
box; every saved plate contributes, including an empty plate's zero box.
The wrapping test uses the project's `enable_wrapping_detection` value.
