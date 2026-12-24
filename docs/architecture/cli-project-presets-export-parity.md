# CLI project presets, tool-change retraction, and exported resolution parity

Upstream boundary: OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

## Tool-change writer snapshot (C1)

In `src/libslic3r/GCode.cpp:11348`, `set_extruder` prepends
`this->retract(false, false, LiftType::SpiralLift, true)` to
`change_filament_gcode` before calling `placeholder_parser_process` at
`:11355`. `placeholder_parser_process` calls
`ppi.update_from_gcodewriter(m_writer)` at `:5387`, then renders the template,
then restores any `e_retracted`/`e_restart_extra` changes from the parser
output at `:5402-5411`. The retraction therefore runs before the writer
snapshot, and the restored retracted state is the post-retraction state.
Ares `crates/ares-core/src/project_slice/gcode_emit/tool_transition/change.rs`
currently takes `refresh_writer_state` at line 57, then runs
`retract_for_custom_toolchange` at line 61; `apply_writer_state` at line 84
restores the pre-retraction state and clears the retracted flag. Move the
writer refresh after the injected retraction and before rendering/write-back,
matching the upstream order.

## Unmarked project explicit `--export-settings` (C2)

`CLI::run` parses `--load-settings` and `--load-filaments` for every 3MF at
`src/OrcaSlicer.cpp:2279-2470`; non-BBL `filament_count` starts at zero and
takes `load_filament_count` at `:2528-2529`; compatibility for all four
machine/process combinations runs at `:2922-3004` and rejects incompatible
combinations with `-17` (`CLI_PROCESS_NOT_COMPATIBLE`); preset application
uses `update_full_config` at `:3213-3446` and the filament loop at
`:3509-3839`; `--export-settings` writes `m_print_config` at `:6326-6335`.
Ares `crates/ares-cli/src/settings_export.rs:253-292` routes
`explicit && is_bbl_family_3mf()` to `export_explicit`, but any unmarked
project goes to the catalog branch, ignoring the explicit files and skipping
compatibility admission. `crates/ares-core/src/profiles/entry/cli_presets/export.rs:66-70`
also rejects unmarked projects in `export_settings_with_load_settings`.
Route explicit presets through the same composition for both families,
remove the unmarked guard, and keep catalog export only when no explicit
file is supplied. `foreign mach set` and `foreign proc set` must return
Native's `-17`/exit `239` with no settings file and matching result.json.

## Unmarked `--uptodate` print-compatible list (C4)

`src/OrcaSlicer.cpp:1895` captures `current_print_compatible_printers` only
for BBL-marked archives. With `up_config_to_date` true and no loaded process,
`:3213,3344-3381` assigns `print_compatible_printers` from that empty list.
Ares unmarked saved loading only resizes the preset groups
(`crates/ares-core/src/project_slice/state.rs:123-128`,
`crates/ares-core/src/project/domain/profile_input.rs:116-121`) and keeps the
embedded list. Clear `print_compatible_printers` to an empty list for an
unmarked saved project under `--uptodate` when no process preset is loaded,
for slice, saved sliced export, and `--export-settings`.

## Exported resolution normalization (C10)

`DynamicPrintConfig::normalize_fdm` clamps `resolution` to at least `0.001`
(`src/libslic3r/PrintConfig.cpp:10393-10395,10471-10473`);
`CLI::run` calls it once on `m_print_config` at `src/OrcaSlicer.cpp:4226`
after presets and overrides, before validation and all actions (slicing,
3MF export, settings export). Ares calls `normalize_fdm` in separate export
routes (`project/export/project_settings.rs:199`,
`project/settings_export.rs:166`, validation copy) while sliced archive
serialization writes the raw saved config (`project_slice/gcode_emit/archive.rs:124-172`),
so a loaded process with `resolution=0` remains `"0"` in exported project
settings for plain 3MF, STL-backed 3MF, and sliced 3MF archives. Put the
normalize step in one shared exported-settings serialization path used by
all 3MF settings writers and the standalone export-settings writer, covering
saved, plain 3MF, and STL inputs with a resolution-0 process preset.

## Verification

Public Native-backed tests in both lanes compare complete output (exit,
stdout/stderr, G-code without the generator banner, exported settings JSON,
and every archive member with only timestamps/generated-by normalized):
- C1: two-object/two-extruder project with CORE One machine/process and
  `retract_length_toolchange=0`; compare slice output and also retraction
  neighbours (retraction length/toolchange, single-extruder multi-material,
  prime tower, two-nozzle printer).
- C2/C4: unmarked project from the fixture (generator tags removed) with
  all/filament/machine/process preset subsets and `--uptodate` + filament.
- C10: plain 3MF and STL `--export-3mf`, plus saved sliced archive, with
  process `resolution=0`.

Deferred: unported options, C7/C8 machine-switch embedded preset and
`(auto)` scalar naming (W12 TODO 308), C9/C3/C12 placement/arrangement
follow-ups, and C11 uninitialized wipe-tower plate JSON fields (ARD).

## Retained filament variant layout and sliced placement (C6, C9)

`OrcaSlicer.cpp:3512-3561` walks `filament_self_index` into per-slot variant
ranges and keeps variant columns past that index untouched; the final index
rewrite at `:3836-3845` sizes `filament_self_index` to
`filament_extruder_variant` with trailing entries defaulting to 1. Ares
`overlay/variant.rs` now carries the unindexed trailing range through
`values()` and emits trailing `1` in `self_index()`, so loaded slots replace
only their own ranges while BBL's third `Direct Drive High Flow` column
survives (`bbl all set/exp3/sl3`).

`OrcaSlicer.cpp:4414-4443,4602-4700,8081-8086`: a bed translation or
recenter moves plate/model instances and the exported archive carries the
translated transform. Ares `recenter.rs` now marks
`CliPlatePlacement::Translated` in `translate_plate` and
`translate_saved_plates`, so `project_slice/gcode_emit/archive.rs:188-191`
and the sliced archive writer serialize the moved transforms.

## Correction to variant index and normalization placement

`filament_self_index` has one entry per variant, not per filament: the slot
table is built by walking it with `filament_count` slots, regenerating
`1..=filament_count` when absent/out of range, and the final list is sized to
`filament_extruder_variant` with trailing entries set to 1
(`OrcaSlicer.cpp:3512-3561,3836-3845`). `overlay/variant.rs` follows that
rule directly without cutting by filament count. `normalize_export_settings`
is called once at each export producer (3MF project-settings raw, STL
unsliced settings, sliced archive facts, standalone `--export-settings`);
`write_raw` is a plain serializer. Unmarked `--uptodate` compatibility
clearing goes through `CliPresetProject::apply_uptodate_compatible_printers`
and the same check in `CliUnsliced3mf`/`CliSavedSlicedProject` paths.
