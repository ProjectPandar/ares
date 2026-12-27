# Absent `filament_self_index` Default in Saved Project Settings

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/PrintConfig.cpp:6432-6444`: the registered defaults
  for `filament_extruder_variant` (`"Direct Drive Standard"`) and
  `filament_self_index` (`1`).
- `OrcaSlicer/src/libslic3r/PresetBundle.cpp:6232-6238`: when a config is
  loaded over the full defaults, a one-entry `filament_self_index` is
  regenerated to `1..=num_filaments` only when its stored size is below the
  filament count; an absent option that stays at the full-config default keeps
  the single default entry `1`.
- `OrcaSlicer/src/OrcaSlicer.cpp:4250-4259`: the CLI completes absent options
  from the full print config defaults before normalizing per-variant filament
  values, so a saved project without `filament_self_index` exports the default
  `["1"]`, while `filament_extruder_variant` follows its own default/layout.

## Rust Destination Boundary

- `crates/ares-core/src/project/raw_settings/filament_variants.rs`
  (`resize_loaded_self_index`): leave an absent `filament_self_index` absent
  during the `SelfIndexRule::PresetBundleLoad` pass, keeping the stored-short
  regeneration rule for present vectors only. The later full-config default
  completion emits `["1"]` when the key is still absent.
- `crates/ares-core/src/project/domain/profile_input/three_mf.rs` and
  `crates/ares-core/src/project/domain/preset_refresh.rs` keep using that
  normalization rule before typing/exporting the project config.

## Included and Deferred Behavior

- **Included**:
  - Saved 3MF projects missing `filament_self_index` and/or
    `filament_extruder_variant` (for example a multi-filament project with no
    stored variant index) export the same `filament_self_index` as Native.
- **Deferred**:
  - Stored non-empty short index vectors keep their existing regeneration
    behavior.
- **Compatibility Shells**:
  - None; the existing `PresetBundleLoad` rule distinguishes absent from
    short stored vectors.
