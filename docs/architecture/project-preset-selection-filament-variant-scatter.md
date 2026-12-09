# Complete the filament variant vector before Always scatter

## Upstream boundary

In OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`PresetBundle::load_config_file_config` extends a missing or short
`filament_extruder_variant` option in place to the filament count, filling
missing entries with `Direct Drive Standard` (`PresetBundle.cpp:6240–6249`).
Layout validation uses that vector (`:6250–6258`). The external multi-filament
branch then scatters values from the same config into per-slot presets
(`:6365–6388`), including the ordinary `set_at` path.

## Ares boundary

In `crates/ares-core/src/profiles/project_selection/external.rs`, make the
existing completion update the source that the scatter reads. Pad only once;
use the completed vector for both layout validation and per-slot values.
Preserve authored entries, the current self-index and range rules, and the
first-value fallback for other vector options. Keep the existing preset lookup
and reverse load order.

Do not change single-filament selection, positional CLI retained refresh,
or handling of malformed `different_settings_to_system` columns. In particular,
Native's use of the successfully parsed prefix of a malformed inner column
(`PresetBundle.cpp:5525–5531`) is deferred separately.

## Verification

Use the pinned Native preset-selection observer and the public Always
project-settings entry point. Compare complete selected and edited filament
configs and the complete second slot record to each engine's explicit-width
control, and check selected identity and slot 2's variant against Native.

- With two distinct saved names and only one authored High Flow entry, slot 2
  uses Standard. All other values in its preset and the selected preset stay
  unchanged compared to a project with explicit High Flow and Standard entries.
- With the same saved name and otherwise identical settings in both slots, the
  completed Standard entry makes the second preset distinct. The first slot
  selects the suffixed project-local High Flow preset, as with an explicit
  Standard second entry.
- An omitted vector is equivalent to explicit Standard entries, and a fully
  authored High Flow second entry remains High Flow.
