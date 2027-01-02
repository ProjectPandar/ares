# Plate icons in the 3D view (TODO 777)

Source boundary: `PartPlate::render_icons` (`PartPlate.cpp:2586-2755`), `calc_vertex_for_icons`
(`:1778-1800`), `calc_vertex_for_plate_name_edit_icon` (`:1746-1776`), `generate_icon_textures`
(`:6060-6280`), `register_raycasters_for_picking` (`:3020-3055`), and
`Plater::select_plate_by_hover_id` (`Plater.cpp:23414-23620`).

## Icon table

`f = icon_scale_factor()` = `min(bed_depth/200, bed_width*0.2/(16+2*3))` (`PartPlate.cpp:1701-1707`).
The right column starts at `(max x + 3f, max y - 3f)` and steps down by `16f + 5f` per slot
(`calc_vertex_for_icons`, slot index 0..6). The edit icon is `9f` square at
`(min x + name_width, max y + 1f)` (`calc_vertex_for_plate_name_edit_icon`); `name_width` is the
full plate-name quad width from `generate_plate_name_texture` (`:4336-4351`).

| Icon / action id | Visible when | Place, size | Normal / hover / dark files | Tooltip | Click action | Undo | Window picture |
|---|---|---|---|---|---|---|---|
| Plate surface (0) | every plate, Prepare and Preview | bed polygon | — | — | select plate (`selectPlate`) | none | `icons-default.png` |
| Delete (1) | every plate while chrome is drawn (Prepare; not Preview, not bottom) | slot 0, `16f` | `plate_close.svg` / `plate_close_hover.svg` / `_dark` | `Remove current plate (if not last one)` | `deletePlate(plate)` when more than one plate; a lone plate keeps its icon and is a no-op | `runPlaterEdit` snapshot | `icons-default.png` |
| Orient (2) | same as delete | slot 1, `16f` | `plate_orient.svg` / `_hover` / `_dark` | `Auto orient objects on current plate` | `selectPlate(plate)` then `autoOrient(true)` | `takeSnapshot("Orient")` | `icons-default.png` |
| Arrange (3) | same as delete | slot 2, `16f` | `plate_arrange.svg` / `_hover` / `_dark` | `Arrange objects on current plate` | `arrange(plate)` | `takeSnapshot()` in `arrange` | `icons-default.png` |
| Lock (4) | same as delete | slot 3, `16f` | unlocked `plate_unlocked.svg`; locked `plate_locked.svg`; `_hover`, `_dark` | `Lock current plate` / `Unlock current plate` | `lockPlate(plate, !locked)` | `runPlaterEdit` snapshot | `icons-locked.png` |
| Plate settings (5) | same as delete (`render_plate_settings` is true, `Tab.cpp:2848-2855`) | slot 4, `16f` | `plate_settings.svg`; changed `plate_settings_changed.svg` when the plate has `has_plate_settings` (`bed_type`, `print_sequence`, first/other-layers sequences or `spiral_mode`, `PartPlate.cpp:2734`), returned per plate in the scene/layout JSON; `_hover`, `_dark` | `Customize current plate` | `selectPlate` + `openPlateSequences` → `Plate Settings` dialog (`applyPlateSequences` snapshots) | dialog apply snapshot | `icons-default.png`, `icons-renamed.png` |
| Edit plate name (6) | every plate while chrome is drawn, beside the plate name | right of the name quad, `9f` square at `y = max y + 1f + 4.5f` | `plate_name_edit.svg` / `_hover` / `_dark` | `Edit current plate name` | `selectPlate` + `PlateNameDialog`; OK calls `renamePlate` | `takeSnapshot("Rename Plate")` | `icons-renamed.png` |
| Move plate to front (7) | every plate while chrome is drawn | slot 5 single nozzle, slot 6 dual BBL, `16f` | `plate_move_front.svg` / `_hover` / `_dark` | `Move plate to the front` | `movePlate(plate)`: `PartPlateList::move_plate_to_index(plate, 0)` (`PartPlate.cpp:7153-7216`) moves the plate, objects, name, lock, settings, custom G-codes, tower positions and slice snapshots; plate 1 is current (`Plater.cpp:23608-23620`) | `takeSnapshot("Move plate to front")`; undo restores the old order | `icons-moved-front.png` |
| Filament grouping (8) | dual-extruder BBL only (`is_bbl_vendor && get_printer_extruder_count()==2`) | slot 5 dual BBL, `16f` | `plate_set_filament_map.svg` / `_hover` / `_dark` | `Filament grouping` | `openPlateGroupingDialog(plate)` → `Filament grouping` dialog (OK snapshots) | dialog apply snapshot | `icons-h2d.png`, `icons-filament-map.png` |
| IDEX/IQEX mode (9) | only when the edited printer preset's `is_imex` boolean is true (`config.option<ConfigOptionBool>("is_imex")->value`; `PartPlate.cpp:2668-2671`) | slot 7 after filament/move front, `16f` | `plate_imex_<kind>_mode[. _hover][_dark].svg`, plus warning badge | `IDEX/IQEX mode: ...` | cycles the plate's mode; right click menu | open row (not drawn yet) | open row |

Hover swaps only the texture; there is no pressed texture. The dark theme selects the `_dark.svg`
files for every icon (`generate_icon_textures`, `:6060-6280`). Icons are flat quads at `z=-0.04`
with alpha blending; `render_icons` runs before the plate number (`render_only_numbers`).
Preview calls `_render_platelist(..., only_body=true)` (`GLCanvas3D.cpp:2927`), so
`render_icons(bottom, only_name=true)` draws the plate name (and the edit icon is not drawn),
while the plate number is still drawn; no icon column appears in Preview (`icons-preview.png`).

Picking uses the same raycaster distance order as the original: an object closer than an icon
wins the click; a closer icon runs its action; otherwise the bed surface selects the plate
(`GLCanvas3D.cpp:8156-8163`, `Plater.cpp:23414-23620`). Tooltips are shown over the canvas for the
hovered icon (`icons-hover.png`).

## States photographed

- `~/ares-evidence/w29/todo777/icons-default.png` — Prepare, two plates, light theme, icon column
  and edit icon beside each plate name.
- `icons-hover.png` — hovered delete icon with tooltip.
- `icons-dark.png` — dark theme with `_dark` icon files.
- `icons-locked.png` — locked plate shows `plate_locked.svg`.
- `icons-renamed.png` — renamed plate and edit icon following the wider name quad.
- `icons-h2d.png` — H2D dual BBL: seven slots including filament grouping.
- `icons-filament-map.png` — filament grouping dialog opened by the icon.
- `icons-preview.png` — Preview: plate name/number only, no icon column.

## Open rows

- IDEX/IQEX mode icon and warning badge need the IMEX state from the printer preset: the edited
  printer preset's `is_imex` boolean must be true (and the plate's `imex_mode`/conflict state).
- `movePlate` moves the JS `plateSlices`/`plateErrors` with their plate and selects plate 0;
  undo restores the scene order through the session snapshot.
