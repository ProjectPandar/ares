# CLI mixed gradient curve slot preservation

A CLI override for `filament_mixed_gradient_curve` is a coStrings list whose
semicolon-delimited slots must survive loaded-config mixed-metadata
normalization in the applied plate configuration and emitted config footer.

## Upstream behavior

- `Config.cpp:173-242` `unescape_strings_cstyle` splits an unquoted value on
  `;`, skips spaces and tabs around each slot, and emits one additional empty
  slot after a trailing `;`.
- `Config.cpp:1873-1894` reads vector CLI options by clearing the default value
  when the key is absent and calling `deserialize(vector_value, true)`. A
  coStrings token `0,0;1,1` therefore produces two slots, `0,0; 1,1` produces
  the two normalized slots `["0,0", "1,1"]`, and a single token `1` produces
  one slot.
- `OrcaSlicer.cpp:4168` applies `m_extra_config` to `m_print_config`.
  `OrcaSlicer.cpp:4243-4244` then calls
  `resize_mixed_filament_metadata(m_print_config, filament_count, filament_count)`.
  `PrintConfig.cpp:11446-11459` truncates each of the seven mixed metadata
  vectors to `min(old_slot_count, size)` and resizes it to `new_slot_count`, so
  a loaded project with one filament shortens the CLI curve slots carried by
  `m_print_config`.
- Inside the plate loop, `OrcaSlicer.cpp:6924-6926` copies `m_print_config`
  into `new_print_config`, applies `*part_plate->config()`, and applies
  `m_extra_config` again. `OrcaSlicer.cpp:6986` passes `new_print_config` to
  `print->apply(model, ...)`. This second override application restores the
  explicit CLI coStrings slots after the mixed-metadata resize for the applied
  plate configuration, while loaded-config validation remains on the resized
  configuration.
- `GCode.cpp:8272` `append_full_config` serializes
  `print.full_print_config()`, so the config footer keeps the CLI curve slots
  (`0,0;1,1`, `0,0;1,1;2,2`, or the normalized `0,0;1,1`) even when the
  loaded project holds one filament.

## Ares boundary

- `crates/ares-core/src/options/overrides.rs` parses and validates CLI
  overrides into `ConfigOverrides`; `raw_entries()` yields the per-element
  tokens in the document's vector shape.
- `crates/ares-core/src/project/domain/preset_refresh.rs:34-42` applies the
  project configuration with CLI overrides, then calls
  `initialize_cli_loaded_project_config`.
  `crates/ares-core/src/project/domain/profile_input.rs:85-94` invokes
  `resize_mixed_filament_metadata` (`profile_input.rs:26-68`), which truncates
  the raw mixed coStrings vectors to the loaded filament count. This mirrors
  the loaded synchronization at `OrcaSlicer.cpp:4243-4244`.
- `crates/ares-core/src/project/domain/plate_selection.rs:67-97`
  `apply_assembly_plate_settings` reapplies raw CLI override entries for
  `OrcaSlicer.cpp:6924-6926` only when the first plate carries non-empty
  `assembly_settings`; otherwise it returns `false` without touching the raw
  settings.
- `crates/ares-core/src/project_slice/state.rs:267-271` calls
  `apply_assembly_plate_settings` and `apply_cli_filament_maps`, then resolves
  and validates the effective configuration. Neither call restores raw CLI
  vector slots when assembly plate settings are absent, so an ordinary
  single-filament saved project keeps the truncated curve vector (`0,0`).
- `crates/ares-core/src/options/config_export/full_config.rs:129-220` emits
  registry-only raw coStrings entries from `project_settings_raw` without
  reducing them to the typed filament count. The config block written in
  `project_slice/state.rs:333-346` and the saved-archive project settings in
  `project_slice/gcode_emit/orchestration/export_config.rs:31-48` therefore
  inherit the truncated raw vector and emit `; filament_mixed_gradient_curve =
  0,0` instead of Native's slot list.

## Change

Add `Project::reapply_plate_cli_overrides` in
`project/domain/plate_selection.rs` to extend
`documents.project_settings_raw` with `overrides.raw_entries()` without
recording `different_settings_to_system` edits. This mirrors
`new_print_config.apply(m_extra_config, true)` at
`OrcaSlicer.cpp:6924-6926`. Call it in `project_slice/state.rs::apply_plate`
for every CLI preparation after `apply_assembly_plate_settings` and alongside
`apply_cli_filament_maps`, before effective configuration resolution,
validation, and config-block construction.

The applied plate raw then carries the explicit CLI coStrings slots and all
other CLI override entries after the mixed-metadata resize, matching
`OrcaSlicer.cpp:6924-6926,6986` and the footer source at `GCode.cpp:8272`.
Loaded-config validation still sees the resized mixed metadata from
`OrcaSlicer.cpp:4243-4244`. `resize_mixed_filament_metadata` itself is
unchanged, so single-filament loaded state remains synchronized; only the
plate-applied configuration regains explicit CLI slots.

## Included and deferred behavior

Included: reapplying CLI override raw entries during plate apply for the
saved-project CLI slice route, restoring the CLI-supplied
`filament_mixed_gradient_curve` coStrings slot count and normalized token to
the applied configuration, config footer, and saved-archive project settings.
Multi-slot values (`0,0;1,1`, `0,0;1,1;2,2`), inter-slot whitespace
(`0,0; 1,1` normalized to `0,0;1,1`), and a single-slot control (`1`) follow
the upstream behavior.

Deferred: changing the loaded-config mixed-metadata resize or its validation
stage; CLI argument parsing beyond the existing `read_cli` token
normalization; validation rules for mixed components, ratios, ranges, or
gradient curves; and non-CLI plate edits.

## Verification

Failing-first CLI slice tests in
`crates/ares-cli/tests/orca_parity/cli_slice_plates` compare Native and Ares
outputs for tracked stock X1C and MK4 projects with
`--filament-mixed-gradient-curve` overrides: X1C `0,0;1,1`, MK4 `0,0;1,1`,
X1C `0,0;1,1;2,2`, X1C whitespace `0,0; 1,1` expecting normalized
`0,0;1,1`, and X1C single-slot `1` as a passing control. Each case compares
exit status, stdout, stderr, output inventory, generator-normalized
`plate_1.gcode` bytes, normalized `result.json`, and the exact
`; filament_mixed_gradient_curve = ...` footer line in both official and
seeded lanes. Existing mixed gradient validation tests remain unchanged.
