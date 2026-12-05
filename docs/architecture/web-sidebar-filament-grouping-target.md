# The sidebar's filament grouping targets the plate

The sidebar's grouping panel writes the project's `filament_map_mode` and `filament_map`. Upstream's
equivalent control writes the plate. This specifies that change of target.
`web-plate-filament-grouping.md` queued it when the plate's own dialog landed.

## Source boundary

OrcaSlicer 40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19. Paths are relative to `src/`.

- **The control that stands where the panel stands.** `FilamentGroupPopup` is the grouping control of the
  slice button. It is shown only by `tryPopup(plater, partplate, slice_all)`
  (`slic3r/GUI/FilamentGroupPopup.cpp:297-319`), which sets `m_sync_plate = true` unconditionally (`:303`)
  and records `slice_all`. The member defaults to false (`FilamentGroupPopup.hpp:67`).
- **Its read.** `GetFilamentMapMode` (`FilamentGroupPopup.cpp:321-328`) returns the plate's real mode under
  sync, the project's otherwise. `PartPlate::get_real_filament_map_mode` (`slic3r/GUI/PartPlate.cpp:409-420`)
  is the plate's own mode unless that is `fmmDefault`, in which case it is the project's.
- **Its write.** `SetFilamentMapMode` (`FilamentGroupPopup.cpp:330-345`) writes every plate when
  `m_slice_all` (`:333-338`), else the one plate (`:340`); the project is written only in the
  `m_sync_plate == false` branch (`:344`).
- **The plate's setter.** `PartPlate::set_filament_map_mode` (`PartPlate.cpp:5790-5803`) clears the plate's
  `filament_map` when the real mode changes, erases the plate's mode key for `fmmDefault`, and otherwise
  stores the mode.
- **Where a plate's map is written.** The pre-slice dialog has the same shape: `try_pop_up_before_slice`
  hard-codes `sync_plate = true` (`slic3r/GUI/FilamentMapDialog.cpp:142`) and on OK writes every plate under
  slice-all or the one plate (`:181-199`), with `fmmManual` also calling `set_filament_maps`
  (`PartPlate.cpp:5816-5820`). The dialog opened from the plate's icon writes the same keys
  (`Plater::open_filament_map_setting_dialog`, `slic3r/GUI/Plater.cpp:23269-23330`).
- **Who reads a plate's mode.** The slice and the preview: `slic3r/GUI/BackgroundSlicingProcess.cpp:264`,
  `:274`, `slic3r/GUI/3DScene.cpp:1669`, `PartPlate.cpp:3537`, `:3670`.
- **So every live writer of the mode writes a plate.** `Plater::set_global_filament_map_mode`
  (`Plater.cpp:22035`) has no reachable caller in this revision: its only two call sites are the
  `sync_plate == false` branches above, and neither entry point can reach them. The project's value survives
  as the fallback `get_real_filament_map_mode` consults.
- **The modes themselves do not change.** The labels and their descriptions are
  `FilamentGroupPopup.cpp:114-124`, listed for its buttons at `:141-143`. Convenience Mode stays unavailable
  without a synced machine (`:283`), and a click on it is refused (`:364`).
- **The stored preference.** `get_prefered_map_mode` (`FilamentGroupPopup.cpp:48-59`) seeds the control's
  displayed mode (`:231`). Its writer `set_prefered_map_mode` (`:61-71`) has no caller in this revision.

## Current Ares shell

- **The panel writes the project.** `web/app/src/sidebar/FilamentMapPanel.tsx` reads `extruderState`
  (`web/app/src/state/extruders.ts:39-56`: the preset selection, then the project's edits, then the project)
  and writes with `setFilamentMapMode` (`:96-99`) and `moveFilament` (`:102-105`).
- **A plate-scoped path already exists**, from the plate's icon: `web/app/src/state/plateGrouping.ts` and
  `web/app/src/sidebar/PlateGroupingDialog.tsx` over
  `web/packages/ares-wasm-js/src/platerGrouping.ts` (`plateFilamentGrouping:23-29`,
  `setPlateFilamentGrouping:36-45`) and `crates/ares-core/src/plater/plate_grouping.rs`
  (`plate_filament_grouping:77`, `set_plate_filament_grouping:98-128`). A plate carries its grouping
  (`crates/ares-core/src/plater/plate_list.rs:59-60`, `plater/session.rs:48-49`), and the slice applies it
  over the plate's own metadata (`crates/ares-core/src/project/domain/plater_edits.rs:151-152`).
- The core and the wasm worker therefore need nothing new. This is a shell change.
- The current plate is `currentPlate` (`web/app/src/state/store.ts:109`). Slice all is
  `web/app/src/state/actions.ts:229`, offered by `web/app/src/shell/TopBar.tsx:205-206`.

## Included behaviour

1. **The read.** With a plater session the panel shows the current plate's own mode, and its maps as
   `plateFilamentGrouping` reports them, sized to the filaments and filled with the left nozzle, the way the
   plate's dialog opens (`Plater.cpp:23279-23283`). Without a session the panel reads what it reads today.
2. **The mode.** A mode picked in the panel writes the current plate through `setPlateFilamentGrouping`.
   Manual carries the panel's current assignment as its maps, because a Manual grouping needs them; any other
   mode clears that plate's maps, which is what the plate's setter does on a changed real mode.
3. **The map.** Moving a filament to the other nozzle writes the current plate's `filament_map` with the mode
   held at Manual. That is the effect the dialog's OK has (`FilamentMapDialog.cpp:186-196`), reached from this
   control instead.
4. **Invalidation.** A changed grouping drops that plate's slice and no other, exactly as the plate dialog's
   path does today; an unchanged pick drops nothing.
5. **Unchanged.** The three modes and their labels, Convenience Mode disabled without a synced machine, the
   nozzle lists and their chips, the panel's placement, and its dual-nozzle gate.
6. **The stored preference** keeps being written as it is today. Upstream's writer has no caller in this
   revision, so that behaviour is Ares-owned; it is left exactly as it stands rather than changed here.

## Deferred

- **Writing every plate under Slice all** (`FilamentGroupPopup.cpp:333-338`). Upstream's control is entered
  from the slice action and is told whether it is slicing all plates; the panel has no such context. Writing
  the current plate alone is the other half of the same branch, and the slice-all half waits for a specified
  rule for when the panel is in that context.
- **`fmmDefault` and "Same as Global": deliberately not ported.** A session plate always carries a concrete
  mode — `plate_grouping.rs` reads the constructor's `Auto For Flush` (`PartPlate.cpp:264`) for a plate whose
  file has no mode — so neither the Default state nor the project-value fallback of
  `get_real_filament_map_mode` can arise here. Porting them would add code no input can reach.
- **The preset slice keeps its project-level write.** With no plater session there is no plate to target, and
  this revision has no control that writes the project; `extruderOverrides`
  (`web/app/src/state/extruders.ts:108-115`) stays as it is.
- **Nozzle Manual and `filament_volume_map`** stay out of the panel, as they are today.

## The visible change on an existing project

A project whose project-level mode is Manual while its plates carry Auto For Flush now shows Auto For Flush in
the panel, and a mode picked there no longer moves the project's value. That is the state
`loaded-plate-filament-map-mode.md` described under "Web session effects", and it is the point of this change,
but it is a difference a user can see on a project saved before it.

## Verification

One desktop browser spec on a dual-nozzle project with two plates, in both reference lanes:

- Custom set in the panel groups the current plate's slice and leaves the other plate's slice as it was.
- Making the other plate current shows that plate's mode and its assignment, not the first plate's.
- The saved project carries `filament_map_mode` and `filament_map` in `Metadata/model_settings.config` for the
  edited plate only.
- A Native leg compares the sliced G-code of the panel-set plate with OrcaSlicer's, through the runner the
  plate dialog's spec already drives.
