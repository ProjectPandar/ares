# Unsliced project-settings vector lengths

OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) completes
per-variant preset vectors when a preset resolves inheritance, and resizes the
flush multiplier when it rebuilds the flush table. Ares leaves resolved process
vectors at one entry and drops the resized flush multiplier from direct STL
exports.

## Native behavior

- `src/OrcaSlicer.cpp:2118-2123` returns immediately when a loaded preset has no
  `inherits` value; otherwise `:2156-2157` resolves it through
  `PresetBundle::resolve_preset_config`.
- Vendor preset loading applies includes and the entry config, then calls
  `extend_default_config_length(out.config, true, *default_config)`
  (`src/libslic3r/PresetBundle.cpp:7828-7848`) and `Preset::normalize`
  (`:7865`) for every instantiated preset kind, including process presets.
- `extend_default_config_length` (`src/libslic3r/Preset.cpp:313-370`) derives
  the process variant count from `print_extruder_variant` (`:329-330`), the
  filament count from `filament_extruder_variant` (`:327-328`), and the machine
  count from `nozzle_diameter` or `printer_extruder_variant` (`:322-332`).
  Print variant options resize to the process count (`:364`), filament variant
  options to the filament count (`:365`), and printer variant options to the
  machine count or its doubled variant count (`:366-367`). The Snapmaker U1
  stock process declares eight `print_extruder_variant` entries, so its 38
  print variant options expand from one entry to eight.
- Direct CLI resolution feeds that completed process config into
  `update_full_config` (`src/OrcaSlicer.cpp:3392-3409`), and saved-project
  re-export overlays the same resolved keys onto the embedded config.
- When the flush volume table is computed, `src/OrcaSlicer.cpp:3944-3949`
  resizes `flush_volumes_matrix` to
  `filament_count * filament_count * extruder_count` and resizes
  `flush_multiplier` to `extruder_count`, filling new entries with `1.0`.
  The final FullPrintConfig application (`:4253-4256`) preserves those vectors
  in the exported project settings.

## Rust destination

- `crates/ares-core/src/profiles/catalog/source_records.rs::populate` builds
  the resolved fields for vendor source records. It runs
  `extend_default_config_length` and machine normalization only for machine
  records (`:329-333`), so a resolved process record keeps one-entry print
  variant vectors while its `print_extruder_variant` has eight entries. Run
  `extend_default_config_length` for resolved process records at the same point
  where upstream extends every instantiated preset. Leave the early return for
  flattened direct files without `inherits` unchanged.
- `crates/ares-core/src/project/export/project_settings.rs::unsliced_stl_settings`
  (`:91-129`) calls `prepare_palette` and `flush_matrix::rebuild_matrix`.
  `rebuild_matrix` already resizes the typed `flush_multiplier` to the nozzle
  count (`crates/ares-core/src/options/flush_matrix/preparation.rs:146-151`),
  but the writeback inserts only `flush_volumes_matrix` (`:119-127`).
  Persist `flush_multiplier` from the typed settings in the same block with the
  same numeric formatting. The settings-export and saved-project flush paths
  already write it (`preparation.rs::prepare_stl_settings_export` and
  `project/settings_export.rs::prepare_flush`).
- Saved 3MF exports receive the completed process vectors through the existing
  selected-profile raw overlay (`project/domain/profile_input/overlay.rs`);
  no separate overlay rule is added.

## Included behaviour

- Direct unsliced STL export with machine, process and filament resolves the
  U1 process preset and writes all 38 print variant vectors with eight entries,
  and writes `flush_multiplier` with four entries (`0.3`, `1`, `1`, `1`).
- Direct unsliced STL export with machine and filament but no process keeps the
  one-entry process vectors and writes the four-entry `flush_multiplier`.
- Direct unsliced STL export with process and filament but no machine expands
  the 38 print variant vectors to eight entries and keeps the single-entry
  `flush_multiplier`.
- Direct unsliced STL export with machine and process but no filament expands
  the 38 print variant vectors to eight entries and keeps the single-entry
  `flush_multiplier`.
- Filament-only direct STL export keeps its single-entry vectors unchanged.
- Saved 3MF re-export with machine, process and filament overlays eight-entry
  process vectors; saved re-export without a process keeps its existing
  vectors.

## Deferred behaviour

- Flush volume calculation, saved-project matrix refresh, sliced exports,
  filament vector sizing, and machine normalization are unchanged.
- Direct flattened preset files without an `inherits` value keep bypassing
  preset resolution; only resolved vendor source records gain process
  completion.

## Failure modes

- Omitting process records from source-record extension leaves the print
  variant keys at one entry in both direct STL and saved 3MF overlays.
- Resizing flush values without writing the typed multiplier back leaves
  serialization to fall back to the one-entry default.
- Extending flattened direct files or resizing the multiplier outside the
  selected-palette path changes the filament-only and no-filament controls.

## Verification

Compare live Native and Ares `Metadata/project_settings.config` bytes in both
reference lanes using the stock Snapmaker U1 source presets:
- direct STL with machine, process and filament;
- direct STL with machine and filament, without process;
- direct STL with process and filament, without machine;
- direct STL with machine and process, without filament;
- direct STL with filament only;
- saved 3MF re-export with machine, process and filament;
- saved 3MF re-export with machine and filament, without process.

Existing plain-project settings and saved flush controls remain equal.
