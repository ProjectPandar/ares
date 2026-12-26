# Negative raw `extruder` selector: ignore and clamp at apply time, do not reject

Companion to [raw-extruder-above-filament-count.md](raw-extruder-above-filament-count.md).
When a BBS 3MF `Metadata/model_settings.config` (or height-range entry) carries a negative signed
`extruder` value such as `"-1"`, upstream OrcaSlicer does not reject the project. Instead,
`apply_to_print_region_config` ignores non-positive `base_extruder` values and
`clamp_feature_filament_to_valid` clamps any remaining non-positive feature filament IDs to `1`.

## Source boundary

OrcaSlicer v2.5.0 (`40ecc66f7`). Paths are relative to `src/libslic3r/`.

- `Format/bbs_3mf.cpp:2280, 5459, 5639`: deserializes object and volume `extruder` metadata via
  `set_deserialize` as a signed `ConfigOptionInt` without rejecting negative values.
- `Format/bbs_3mf.cpp:2376-2402`: post-load normalization rewrites `0` or `> max_filament_id`,
  leaving negative values intact on objects and multi-volume parts (while erasing a sole volume's
  `extruder` at `:2387-2389`).
- `PrintObject.cpp:4323-4397` (`apply_to_print_region_config`): only propagates `base_extruder` to
  the six feature filament IDs when `base_extruder > 0` (`:4377`), so a negative volume or layer
  range `extruder` inherits the parent's resolved feature filaments.
- `PrintObject.cpp:4281-4287, 4424-4430` (`clamp_feature_filament_to_valid` in
  `region_config_from_model_volume`): clamps any feature filament ID `<= 0` or `> num_extruders`
  to `1`.
- `Model.cpp:2690-2701, 2738-2740` (`ModelVolume::extruder_id` / `get_extruders`) and
  `Print.cpp:705-726` (`append_model_object_extruders`): only pushes positive (`> 0`) extruder IDs
  to the used-extruder list.

## Ares destination boundary

- `crates/ares-core/src/project/effective_config/selector_validation.rs`: remove the
  `validate_raw_extruder` rejection of `< 0` on objects, volumes, and layer config ranges. The
  downstream region merge (`options/region_options/merge.rs:237` checks `value.0 > 0`) and
  normalization (`options/region_options/normalization.rs:26` clamps `value.0 <= 0` to `1`) already
  match `PrintObject.cpp:4281-4430`.
- `crates/ares-core/src/project_slice/extruders.rs`: match `ModelVolume::extruder_id`
  (`Model.cpp:2696`) by only falling back from a volume's `extruder` to the object's `extruder` when
  the volume's `extruder` is absent or `0` (`value.0 != 0`), then recording only positive (`> 0`)
  selectors.

## Included and deferred behavior

- **Included**: Accepting negative `extruder` selectors on objects, single/multi-volume parts, and
  layer config ranges, with apply-time inheritance/clamping and positive-only used-extruder
  collection matching upstream.
- **Deferred**: `support_filament`, `support_interface_filament`, and `wipe_tower_filament`
  validation remains unchanged.

## Verification

- Dual-lane (`official` and `seeded`) CLI parity tests covering:
  - Single-volume object with `extruder="-1"` on both object and part (clamps to filament 1,
    exit `0`, byte-identical G-code and `result.json`).
  - Two-volume object with object `extruder="2"`, part 1 `extruder="-1"` (inherits object's
    filament 2), and part 2 `extruder="1"` (byte-identical G-code and `result.json`).
