# System-preset complement fill on the saved unsliced export route

## Boundary

Upstream: the CLI compose over the loaded project config
(`OrcaSlicer.cpp`, `m_print_config`):

- machine/process: `load_project_preset` (`:3167-3200`) builds each retained
  preset over its collection default preset via
  `Preset::load_external_config` (`Preset.cpp:1090-1116`), whose
  `update_non_diff_values_to_base_config` (`PrintConfig.cpp:12139…`) replaces
  every key the project does not list in `different_settings_to_system` with
  the resolved system preset's value; the CLI then copies back absent keys,
  and — when `refresh_unlisted` (`:2778`, `--uptodate` or any non-empty dirty
  column) — unlisted present keys too. System presets resolve through
  `PresetBundle::resolve_system_preset` (`PresetBundle.cpp:724…`).
- This fill is **not** gated on `is_bbl_3mf`: it runs whenever no replacement
  machine/process config was loaded (`:3197-3200`). The filament refresh
  insertion beside it (`:2793-2818`) is gated on
  `is_bbl_3mf && new_printer_name.empty()` and belongs to the next slice.

Ares destination: the retained-refresh machinery already ports this compose
(`profiles/project_refresh/preset.rs`, `RefreshScope::Project`), but the plain
saved route never invokes it for machine/process — it only fills absent keys
from registry defaults (`profiles/project_refresh/retained_defaults.rs`).
This slice wires a machine/process-only catalog refresh into the plain saved
route's merge base (`profiles/load_settings/project.rs` →
`project/domain/profile_input/three_mf.rs`), widening catalog availability to
every saved project with no replacement presets. Filament refresh keeps its
existing gated application until the next slice replaces the gate with the
exact upstream condition.

## Absent variant-key length (upstream decision lines)

Which length an absent per-variant key is written with is decided by
`normalize_filament_values_to_variants` (`PrintConfig.cpp:11407-11435`), not
by the variant list:

- absent keys are created as singletons — by the full-default completion
  (`OrcaSlicer.cpp:4252-4259`) or by the filament merge pre-layout
  (`:3631-3636`, `option(key, true)`per loaded filament);
- the normalize guard reads `filament_self_index`: absent/empty, or
  `max(self_index) >= len(self_index)`, or no positive id ⇒ **no layout**,
  the key keeps its stored length (singleton stays one entry, per-filament
  stays per-filament);
- only when the guard passes (`0 < max < len`) are size-1 and
  size-`filament_count` vectors laid out to `len(self_index)` by variant
  mapping (`map_variant_indices`, `PrintConfig.cpp:817-831`).

`extend_default_config_length` (`Preset.cpp:313-368`) is the preset-load
sizing for keys a preset config already carries (filament keys to the
`filament_extruder_variant` length); it never creates absent keys.
Ares's writer-time `absent_variant_completion` repeated the default to the
`filament_extruder_variant` length unconditionally, which writes two entries
where Native writes one whenever the variant list is longer than the
self-index layout. This slice aligns the completion with the guard above:
guard passes ⇒ repeat to `len(self_index)` (singleton broadcast, values
identical); otherwise singleton.

## Included

- Machine/process system fill (absent + unlisted-refresh) on the plain saved
  route for every saved family, dirty-listed values kept.
- The absent-variant length guard above at both project-settings writers.
- Catalog availability for the plain saved route whenever no replacement
  presets are loaded.

## Deferred

- Filament refresh layout, self-index rebuild, and the exact
  `is_bbl_3mf` tag gate (next slice); the single-nozzle gate (stays until
  the flush recompute lands); `pellet_flow_coefficient` materialization
  (rides the filament refresh, next slice).

## Verification

Native-resaved corpus inputs, plain `--export-3mf` on both binaries, both
parity lanes, comparing the touched keys in
`Metadata/project_settings.config`:

- `tests/parity/bbl-layer-object-labels/one-object.3mf`: absent
  `bottom/top_color_penetration_layers` (`3`/`5`),
  `extruder_clearance_dist_to_rod` (`33`), `fan_direction` (`left`),
  `farthest_point_timelapse` (`1`) take the system values;
- single targeted in-test edit setting `bottom_color_penetration_layers = 7`
  and listing it dirty: the project value survives (`7`) while unlisted
  absent keys still fill from system;
- single targeted in-test edit with `7` unlisted and another key dirty:
  the refresh overwrites it with the system value (`3`);
- guards (zero pass→fail against the base): the C10 cohort in
  `option_coverage/absent_filament_completion.rs` and the `stl_orient`
  unsliced cohort.
