# Filament refresh layout on the saved unsliced export route

## Boundary

Upstream, all inside the CLI compose over the loaded project config:

- Tag gate: `is_bbl_3mf` is set only by root-model metadata —
  `Application` starting `BambuStudio-`/`OrcaSlicer-`, or a parseable
  `OrcaSlicer` version tag (`bbs_3mf.cpp:4171-4186`). System names
  (`printer_settings_id`, `print_settings_id`, `filament_settings_id`,
  `inherits_group`, `different_settings_to_system`) are captured only under
  that flag (`OrcaSlicer.cpp:1824-1896`), so every retained-preset fill —
  machine/process included — is effectively tag-gated.
- Filament refresh insertion: under `is_bbl_3mf && new_printer_name.empty()`,
  each slot resolves its system filament preset
  (`OrcaSlicer.cpp:2793-2818`).
- Merge + layout (`:3510-3850`): self-index regeneration (`:3516-3548`),
  variant layout (`normalize_filament_values_to_variants`,
  `PrintConfig.cpp:11407-11435`), per-slot apply with dirty keys kept
  (`:3655-3811`), and the self-index rebuild from per-filament variant
  counts (`:3836-3847`). Absent override keys take the resolved filament
  preset's values (bundle defaults nil nullable overrides,
  `PresetBundle.cpp:508-518`); when no system filament defines a key, the
  full-default completion (`OrcaSlicer.cpp:4252-4259`) supplies the
  definition default and the layout guard decides its length.

Ares destination: the plain saved route's merge base already runs the
machine/process complement fill (previous slice). This slice drops the
`machine_process_only` restriction under the exact root-tag condition —
recorded on the documents at load (`root_bbl_family_3mf`, replacing the
root-or-model `bbl_family_3mf` approximation on this path) — so the full
retained refresh (`RefreshScope::Project`, whose filament section is
`profiles/project_refresh/filament.rs`) composes machine, process, and
filaments at the merge base. The post-load filament-catalog application is
removed; the merge-base refresh is its upstream-order replacement.
Untagged projects keep the pre-fill behaviour (registry defaults only).

## Included

- Full retained refresh (machine/process + filaments) under the exact
  root-tag gate; machine/process-only fill otherwise.
- Self-index regeneration/rebuild and variant layout from the refreshed
  filament presets; absent override keys from resolved presets (nil where
  the bundle default is nil).
- Removal of the post-load filament-catalog application on this route.

## Deferred

- The single-nozzle gate (stays until the flush recompute lands);
  `x2d-two-prisms` ramming/gcode formatting residuals;
  `pellet_flow_coefficient` beyond what the filament refresh materializes.

## Verification

Native-resaved corpus inputs, plain `--export-3mf` on both binaries, both
parity lanes, comparing the touched keys in
`Metadata/project_settings.config`:

- `tests/parity/bbl-layer-object-labels/one-object.3mf`:
  `filament_self_index` rebuilt to five entries,
  `filament_retract_length_nc` system-laid `['14','14','14','14']`,
  `hotend_cooling/heating_rate` and `retract_after_wipe` at variant length;
- single targeted in-test edit removing the `Application`/`OrcaSlicer`
  root metadata from the same fixture: no refresh — self-index stays
  `['1','2']`, absent retract length takes the singleton full default
  `['10']`, machine keys keep registry defaults;
- `tests/parity/belt-placement/ir3-v2-single-part-four-slots-slot1.3mf`:
  absent override keys take bundle nils per variant (`['nil']×4`) and the
  self-index rebuilds to one entry per slot;
- single targeted in-test edit dirty-listing `filament_retract_length_nc`
  for the first filament: Ares matches Native's kept project values;
- guards (zero pass→fail against the base): the `retained_filaments`
  cohort, the C10 `absent_filament_completion` cohort, and the
  `stl_orient` unsliced cohort.
