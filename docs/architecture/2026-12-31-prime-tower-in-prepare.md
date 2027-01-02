# Prime tower in Prepare (TODO 766) — behaviour table

Source: OrcaSlicer 2.5.5 `~/ares-coord/orca-source-255`.

| Behaviour | Source | Ares today |
|---|---|---|
| Show tower when enabled, with smooth timelapse / wrapping / multi-colour, not belt, by-object only with one instance, no tower without objects, depth 0 none | `GLCanvas3D.cpp:3636-3735` | `scene.wipeTower` is only read by `viewerProbe.ts`; Prepare draws nothing |
| Preview body before slicing: box/rib outline + brim slab | `3DScene.cpp:988-1053` | none |
| Real mesh after slicing | `3DScene.cpp:1055-1095` | none |
| Colours and transparency | `3DScene.cpp:838-880,1120 ff.` | none |
| Outside-bed highlight | `3DScene.cpp:1408-1440`, `GLCanvas3D.cpp:3789-3792` | notices only in `state/platesNotices.ts` |
| Selecting the tower, clearance while dragging, no context menu, move writes `wipe_tower_x/y` of that plate only | `Selection.cpp`, `GLCanvas3D.cpp:5077,5348,5550,5599,5788-5905` | none |
| Gizmo bar, arrow keys, Delete, Ctrl+A, object list when selected | source grep pending | none |

Open questions: native-window screenshots for rectangle/cone/rib before/after slice, selected, dragged are not captured yet; gizmo-bar/keyboard behaviour still to be extracted from source.

## Page part (section 0 pictures, 1 Jan)
Ares `web/app/src/viewport/primeTowers.ts` draws the Prepare tower preview: corner origin and rotation, one slab per filament (`depth / n`, alpha 0.66), brim extrusion 0.2 mm in the first filament colour, depth writes/back-face culling like the transparent pass; it follows `enable_prime_tower` and edited overrides.
Compared with the original window for `tower0.3mf` and `tower30.3mf` (top view): placement/rotation, slab order and brim match; at 30° both show the "Prime tower is partially outside the printable area, and it cannot be printed." message and a disabled Slice plate; the page draws slabs and brim as one mesh with material groups so each pixel blends once. Grid lines/transparency and exact pixels were not fully verified.

## The place of a tower nobody has dragged

`PartPlateList::set_default_wipe_tower_pos_for_plate` (`PartPlate.cpp:6372-6463`, 2.5.5), called in two forms:

| Caller | Source | Footprint used | Ares |
|---|---|---|---|
| New Project, a new plate | `reinit` `:6572`, `create_plate` `:6682` (`init_pos = true`) | two filaments on an empty plate | `with_new_project_tower`, `place_new_towers` (`plater/tower_places.rs`) |
| Every printer choice, also one with the same bed | `Plater.cpp:14576-14590` (`init_pos = false`) | the filaments the plate prints, two where it prints fewer | `reset_towers`, all plates, no undo step |
| Another plate size | `PartPlate.cpp:7144` | the same | the same |

A tower the user has dragged goes back to its default place with the printer choice, as in the original.

Measured in the window of 2.5.5 (one 10 mm cube, a second filament, a copy of the cube with filament 2, saved; files in
`tests/parity/prime-tower-start/`, test `plater_session/prime_tower_start.rs`):

| Case | Printer | `wipe_tower_x / wipe_tower_y` |
|---|---|---|
| New Project (`new-project.3mf`) and printer choice (`x1c.3mf`) | Bambu Lab X1 Carbon | 165 / 214.915 |
| Printer choice, same bed as before (`p1s.3mf`) | Bambu Lab P1S | 165 / 211.415 |
| Printer choice (`a1.3mf`) | Bambu Lab A1 | 18.4281 / 214.915 |
| Printer choice (`a2l.3mf`), its own start height (`N9`) | Bambu Lab A2L | 16.1427 / 160 |
| Printer choice, the box cut to both nozzles (`h2d.3mf`) | Bambu Lab H2D | 165 / 250 |
| Printer choice (`ender3.3mf`) | Creality Ender-3 | 18.1996 / 188.96 |
| Printer choice (`lh-stinger.3mf`; bed 18x38 to 218x238) | Creality LH Stinger | 165 / 213.335 |
| Printer choice, round bed (`q5.3mf`) | FLSun Q5 | 39.6614 / 39.6614 |

**One difference on purpose.** When the original starts with a remembered printer, it places the tower before the plate has a size: a project begun
that way saves -41.085 / -41.085 with one colour, and 18.4281 / 18.4281 with two, which the original then refuses ("Prime tower is too close to an
exclusion area, and collisions will be caused."). Ares starts like New Project.

**For the merge with the opened project's presets (TODO 754).** A project opened with its own presets can carry another `printer_settings_id` than
the file (`…(file.3mf)`). The first `apply_config_change` after opening is not a printer choice: a dragged tower of the file must keep its place.
