# ARD-0137: OrcaSlicer v2.5.5 command-line configuration and plate preparation

## Upstream boundary

All citations are OrcaSlicer v2.5.5 (`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`):

- `OrcaSlicer.cpp:486-514,1871-1888,3476-3498,4011-4033` (`2dff8748`,
  `f0d47f3f`): `nozzle_volume_type` and `extruder_type` are sized to one entry
  per nozzle, falling back to `default_nozzle_volume_type` or `Standard`, and
  `Direct Drive` when `extruder_type` is absent or short. The resolved volume
  types are written back to the project config and to the explicit command-line
  option.
- `OrcaSlicer.cpp:3975-4009` (`7dd4bbb9`): the flush rebuild grows
  `filament_diameter` and `filament_is_support` to the filament count; missing
  long-retraction values follow the first filament or their defaults.
- `OrcaSlicer.cpp:4011-4033` (`f0d47f3f`): an unmatched printer variant reads
  flush dataset column 0 instead of indexing before the vector.
- `OrcaSlicer.cpp:4304-4310`, `PrintConfig.cpp:11446-11460` (`e64d6e79`):
  `ensure_filament_variant_columns` gives every filament a variant column when
  `filament_self_index` is `1..N`, so later filaments do not resolve to
  filament 1's settings.
- `OrcaSlicer.cpp:3372-3396`, `Preset.cpp:1162-1182` (`eac1ffe2`): a printer
  loaded without an embedded project defaults `curr_bed_type` from that
  printer's `get_default_bed_type`, using the printer's own model id.
- `OrcaSlicer.cpp:4753-4777` (`862ded4b`): when a saved project's plates move to
  a new bed, membership is loaded and the wipe towers are measured under the
  saved bed shape before translation; the current bed shape and a second
  membership load follow it, so every object stays on its plate.
- `OrcaSlicer.cpp:6869-6964`, `PrintApply.cpp:1425-1445`,
  `GCode.cpp:3741-3746` (`7bedd6b4`, `8ad87f1b`, `22efbc52`): a
  `filament_map` value outside `1..=nozzle_count` is nozzle 1; a missing map
  entry is nozzle 1; maps longer than the filament list are truncated; the
  physical-extruder first-filament table is written only when its index is in
  range.
- `OrcaSlicer.cpp:1269-1350,1520-1527`, `utils.cpp:399-427` (`3de99348`):
  the no-display message names the Wayland socket. Ares has no graphical
  mode, so the command-line no-action path always prints this diagnostic.

## Ares destination boundary

- `crates/ares-core/src/options/nozzle_types.rs` owns per-nozzle volume type
  sizing and CLI/project normalization.
- `crates/ares-core/src/options/flush_matrix/{context,preparation,calculation}.rs`
  owns the saved/current comparison, the missing per-filament vector growth,
  and dataset lookup fallback.
- `crates/ares-core/src/project/domain/profile_input/{stl_settings,three_mf}.rs`
  and `project/raw_settings/filament_variants.rs` own merged-project variant
  columns, CLI volume type persistence, and the printer default bed type.
- `crates/ares-core/src/project/domain/profile_input/recenter/` owns the saved
  bed shape used by the pre-translation membership reload.
- `crates/ares-core/src/options/project_variants.rs`,
  `project_slice/state/manual_filament.rs` and
  `project_slice/gcode_emit/machine/first_filaments/remap.rs` own bounded map
  values and the manual-mode printability checks.
- `crates/ares-cli/src/args/support.rs` owns the no-display message.

## Decision

1. Per-nozzle volume and extruder types are materialized before the flush
   matrix and profiles use them; explicit CLI volume types retain the per-nozzle
   sizing rule. An unlisted printer variant reads dataset column 0, and a short
   saved type vector is padded to the nozzle count.
2. Standalone filament presets may omit diameter, support, and long-retraction
   fields; the matrix rebuild uses the first filament's values (or the option
   defaults) and never indexes past the vectors.
3. A project whose `filament_self_index` numbers one column per filament gets
   `filament_extruder_variant` columns sized to the filament count after legacy
   handling and before variant resolution.
4. `curr_bed_type` has three sources. On the native command line, a preset
   folder that cannot be loaded logs the warning and leaves the existing
   default; a loaded folder fills it only when no embedded project supplies
   one, looking up the printer by name in the data-folder bundle first and the
   loaded machine file second, with model ids from the bundle's vendors only.
   `ares slice`, the library and the browser have no data folder: they use the
   built-in catalog's model id for the loaded printer. The lookup never uses a
   previously selected preset.
5. Retargeting a saved project to a different bed reloads plate membership with
   the saved `printable_area` shape before moving instances and with the current
   shape after moving them, for one plate as for several. Only the objects of a
   plate move with it; an object outside every saved plate keeps its position.
   The wipe tower bounds that take part in the move are measured with the saved
   shape as well.
6. `filament_map` values outside the configured nozzle range become nozzle 1,
   maps longer than the filament list are truncated, and a filament omitted
   from the map is checked as nozzle 1. The manual-mode unprintable and
   `filament_printable` checks run before ordering at the same point as v2.5.5.
7. A command line without an action always prints `Neither DISPLAY nor a
   Wayland socket found, GUI mode not available.` and exits 1, regardless of
   `DISPLAY` or a Wayland socket.

## Relationship to earlier ARDs

- ARD-0129's short `nozzle_volume_type` and unmatched nozzle flush dataset
  decisions are superseded by this ARD: v2.5.5 defines both behaviors, so those
  branches no longer rely on v2.5.0's past-end/negative reads.
- ARD-0123 remains: a project with more loaded filament files than its embedded
  `filament_count` still makes v2.5.5 index `old_start_indice` past its end
  (observed with one embedded filament and two loaded files, producing a
  multi-thousand-entry `filament_self_index` vector). Ares keeps its typed
  refusal for that undefined input.
