# Bambu `BTT_TFT` Thumbnail Gating of `m_enable_exclude_object` and `m_label_objects_ids`

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/GCode.cpp:8240`: `GCode::apply_print_config()` initializes `m_enable_exclude_object = m_config.exclude_object`.
- `OrcaSlicer/src/libslic3r/GCode.cpp:4235-4268`: `GCode::_do_export()` checks `bool has_BTT_thumbnail = (thumbnails_value.find("BTT_TFT") != std::string::npos);` and wraps the entire header block — including both setting `m_enable_exclude_object = true` for `is_bbl_printers` (`:4251`) and populating `m_label_objects_ids` (`:4252-4258`) — inside `if (!has_BTT_thumbnail)`.
- `OrcaSlicer/src/libslic3r/GCode.cpp:3120,6518-6536,7480,7640-7646`:
  - When `has_BTT_thumbnail` is true on a Bambu Lab printer and `exclude_object == false`, `m_enable_exclude_object` stays `false`, so single-object prints emit no per-object `M624`/`M625` skip commands (`:7640`) and record `label_object_enabled = false` (`:3120`).
  - Because `m_label_objects_ids` stays empty whenever `has_BTT_thumbnail` is true, any Bambu print that still enters `_encode_label_ids_to_base64()` — either via `exclude_object == true` (`:7644`) or multi-object timelapse layer envelopes (`:6518-6533`, gated on `print.num_object_instances() > 1`) — throws `Slic3r::ExportError("Unknown label object id!")` (`exit 156`).

## Rust Destination Boundary

- `crates/ares-core/src/project_slice/gcode_emit/object/label_inventory.rs`: track whether `LabelInventory` was registered in the header (`registered: bool`), return `Result<Option<[u8; 12]>, LabelMaskError>` from `encode_one`, and propagate `LabelMaskError::UnknownObjectId` from `LayerLabels::append_start` when unregistered.
- `crates/ares-core/src/project_slice/gcode_emit/layers/schedule.rs`, `layers.rs`, `layers/drive.inc`, `object.rs`, `timelapse.rs`, `archive.rs`: gate Bambu Lab's automatic `enable_exclude_object`, `label_object_enabled`, and `LabelInventory` registration on `header::enabled(traversal)` (`!has_BTT_thumbnail`).

## Included vs Deferred Behavior

- **Included**:
  - Single-object Bambu Lab prints with `BTT_TFT` in `thumbnails` and `exclude_object = 0` omitting `M624`/`M625` object skip labels and setting `label_object_enabled = false`.
  - Bambu Lab prints with `BTT_TFT` in `thumbnails` failing with `exit 156` and `Unknown label object id!` when `exclude_object = 1` or when multi-object timelapse envelopes encode layer label masks with an unregistered inventory.
- **Deferred**:
  - Calibration-mode (`CalibMode != Calib_None`) label suppression, which is outside the non-calibration CLI slicing path.

## Temporary Compatibility Shell Replacement

Replaces the unconditional `is_bbl() || exclude_object` gates in `layers.rs`, `archive.rs`, and `object.rs` and the unconditionally registered `LabelInventory` in `layers/schedule.rs` with the upstream `header::enabled(traversal)` (`!has_BTT_thumbnail`) gate matching `GCode.cpp:4237-4268,8240`.
