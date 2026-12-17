# Plater slot replay and the CLI override reapply boundary

## Upstream behavior

`OrcaSlicer.cpp:6924-6926` reapplies `m_extra_config` after the plate config
inside the CLI main's plate loop (`new_print_config.apply(m_extra_config,
true)`). The GUI plater has no `m_extra_config`: its selected-preset palette is
the project configuration's `filament_colour`, `filament_multi_colour` and
`filament_colour_type` (`PresetBundle::project_config`,
`libslic3r/PresetBundle.cpp:125-131`), applied during composition before any
plater slot edit.

The web slot picker sends that palette as overrides with every slice and save
(`web/app/src/state/presetSlice.ts`, `web/app/src/state/saveProject.ts`). The
session keeps slot edits in its slot log (`FilamentSlotEdit`, `slot_changes`)
and replays them after the selection's overrides
(`project/domain/plater_edits.rs::replay_slot_options`,
`project_slice/state.rs::load_project_source`), so the edit is the last writer
for its slot.

## Ares boundary

`project_slice/state.rs::apply_plate` currently takes the request
`preparation: Option<(&Preparation, &ConfigOverrides)>` and calls
`Project::reapply_plate_cli_overrides` for every `Some` preparation. That
reapplies `overrides.raw_entries()` to `project_settings_raw` after the session
slot replay. On the plater profile-replay route (`GuiProfileSliceRequest` with
a `from_project` selection under `ProjectPresetPolicy::Always`) and on the
plain plater slice route (`slice_plater_plate`), the request overrides are the
pre-edit palette, so the reapply overwrites the replayed slot colours in the
G-code footer and in every later application stage. The CLI reapply is only
defined for the CLI main (`OrcaSlicer.cpp:6924-6926`); plater preparations are
not `m_extra_config`.

## Change

Carry an explicit CLI-vs-plater signal as a plain boolean field on the
preparation source and plate validation. Set it at the `apply_plate` callers:
the CLI profile, validated project, streaming, load-settings, option-STL,
plate-loop and STL-loop routes set it; the plain plater slice route clears it;
the profile-refresh branch follows the selection policy (`Always` is the
plater, `Cli` is the CLI); the explicit-selection branch follows
`full_fff_config` presence (`None` composes as the CLI); and
`prepare_profile_slice` already distinguishes the CLI by
`profile.full_fff_config.is_none()`. In `apply_plate`,
`reapply_plate_cli_overrides` runs only when that signal is set.

The slot replay and all other override applications keep their current order.
CLI gradient-curve slot preservation and the preset vector scalar export keep
their behavior.

## Verification

The existing plater profile-replay test (selected presets plus a gradient
recolour over the pre-edit palette) and a plain plater slice test
(`slice_plater_plate` with palette overrides plus a gradient recolour) both
assert that the replayed slot colours reach the G-code footer and the saved
project's `Metadata/project_settings.config`.
