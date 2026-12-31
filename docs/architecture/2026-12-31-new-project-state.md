# What New Project keeps (TODO 787, slice 1)

Date: 2026-12-31. Table for review only; no implementation yet.

Original: `Plater::new_project` (`OrcaSlicer/src/slic3r/GUI/Plater.cpp:16112-16200`) calls
`Plater::priv::reset(transfer_preset_changes, reload_presets)` (`Plater.cpp:10858-10943`), then
clears the project state and records a `ProjectSeparator` snapshot.
Ares: `newProject` (`web/app/src/state/actions.ts:212-249`) calls `withoutProject`
(`web/app/src/state/presetPersistence.ts:109-116`), clears the file/scene/plater, and calls
`updateCompatible` (`web/app/src/state/presets.ts:106-179`).

## Real 2.5.5 window

The input project was `tests/parity/h2c-static-flush-mixed-slot/active-mixed.3mf`, copied to
`~/ares-evidence/coord/nvt-window/in/active-mixed-edited.3mf` with two physical filaments
(`#FF6020`, `#3060FE`), mixed slot 3 (`1,2`, `50/50`, `#87685A`), an edited matrix, multiplier
`[0.7, 1.3]`, vector `[111, 222, 333, 444, 555, 666]`, `filament_map` `[2, 1, 2]`, plate type
`Textured PEI Plate`, and (in the separate plate-name run) `plater_name` `CustomPlate`. It was
opened in the real 2.5.5 window (1200x800 Xvfb display), followed by File > New Project (Ctrl+N),
File > Open Project `tests/parity/cube10.stl`, and File > Save Project as. The saved
`Metadata/project_settings.config` and `Metadata/model_settings.config` were read directly.

Evidence:
- `~/ares-evidence/coord/nvt-window/w36-787-edited-after.3mf` and
  `~/ares-evidence/w36/todo668/w36-787-edited/screenshots/{before,after-new,after-cube,after-save}.png`
- `~/ares-evidence/w36/todo668/w36-787-newproject/screenshots/{after-undo,after-open}.png` (Ctrl+Z
  after New Project leaves the new project empty)
- `~/ares-evidence/coord/nvt-window/w36-787-named-after-save.3mf` and
  `~/ares-evidence/w36/todo668/w36-787-platename/` (custom plate name became `""`)

## Table

| Item | Real 2.5.5 after New Project (+ cube + save) | Ares `newProject` today | Ares evidence |
|---|---|---|---|
| Filament slots | Kept all 3: two physical PLA Basic slots and the mixed slot 3 (`filament_settings_id` still has 3 entries) | Physical preset slots kept; mixed slot dropped (`withoutProject` filters `filament_is_mixed` slots out of `filaments`) | `presetPersistence.ts:110-114` |
| Colours | Kept `filament_colour` `["#FF6020", "#3060FE", "#87685A"]`; `filament_multi_colour` same | Dropped: `filamentProject: undefined`; `updateCompatible` rebuilds `FilamentSlotState::default()` (`#F2754E` repeated) | `presetPersistence.ts:114`, `presets.ts:155-161`, `crates/ares-core/src/profiles/filament_slots.rs:42-54` |
| Colour types | Kept `["1", "1", "1"]` | Dropped with `filamentProject`; normalized default `"1"` repeated | same |
| Flush matrix | Kept the edited 18-entry matrix `[0,121,281,146,0,282,283,284,0,0,161,285,186,0,286,287,288,0]` | Dropped; default matrix is normalized from `[0]` and `[140,140]` to the new physical count (`[0,280,280,0]` per nozzle for two nozzles) | `presetPersistence.ts:114`, `presets.ts:155-161`, `filament_slots.rs:42-50,95-137` |
| Multiplier | Kept `[0.7, 1.3]` | Dropped; default `[0.3]` resized to the nozzle count | same |
| Vector | Kept `[111, 222, 333, 444, 555, 666]` | Dropped; default `[140,140]` extended in pairs | same |
| Mixed colours | Kept mixed slot colour `#87685A`, components `1,2`, ratios `0.5000,0.5000` | Dropped: the mixed slot is filtered and `filamentProject` (with all `filament_mixed_*` fields) is cleared | `presetPersistence.ts:110-114`, `filament_slots.rs:16-36` |
| Filament map | Kept `["2", "1", "2"]` | Dropped: `filamentProject.filament_map` cleared and defaulted to all `1` for the remaining physical slots | `presetPersistence.ts:114`, `filament_slots.rs:42-50` |
| Plate type | Kept `curr_bed_type: Textured PEI Plate` (bed texture visible after New Project) | Kept: `selection.bedType` survives the `withoutProject` spread in `newProject` | `presetPersistence.ts:111-115`, `actions.ts:216-217` |
| Nozzle count | Kept: Left and Right nozzles, both 0.6 `Standard` | Kept: `selection.printer` and `nozzleVolumeTypes` survive; `normalizeFilamentSlots` sizes flush data to the printer's nozzle count | `actions.ts:216-217`, `presets.ts:155-158` |
| Undo history | Cleared: Ctrl+Z after New Project stays on the empty project and does not restore the previous model | Cleared: `plater` becomes null, the undo store resets on the plater change (`snapshots = []`, `active = 0`, `savedIndex = 0`) | `actions.ts:221,247`, `web/app/src/state/undoRedo.ts:70-83` |
| Plate names | Cleared: `CustomPlate` becomes `plater_name ""` after New Project + cube + save | Dropped: the old `scene`/plater is cleared; the next loaded model brings its own plate names | `actions.ts:218-221` |

No code is changed in this slice.

## Slice 3, after TODO 754

A project that was opened and never got an own choice (`presetSelection` null, "from project" mode) goes through
`PresetBundle::reset_project_embedded_presets` (`OrcaSlicer/src/libslic3r/PresetBundle.cpp:1473-1535`,
`PresetCollection::reset_project_embedded_presets` in `Preset.cpp:2453-2484`). The embedded presets are erased from
the printer, filament and print collections; then:

- If the selected printer was project-embedded, it falls back to its `inherits` parent when that is non-empty,
  otherwise to the first visible printer; `update_compatible(PresetSelectCompatibleType::Never)` runs next.
- If only a filament or print was project-embedded, `update_compatible(PresetSelectCompatibleType::Never)` runs
  after the erasure.
- Each filament slot whose preset was project-embedded takes the current printer's
  `default_filament_profile[0]` when that preset exists and is visible, otherwise the first visible filament.

The real-window reference `~/ares-evidence/coord/nvt-window/w36-787-edited-after.3mf` (the edited project opened,
New Project, cube, saved) becomes the test of slice 3. No code is changed for it now; W1 is replacing this mode.
