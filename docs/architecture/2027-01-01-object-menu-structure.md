# Object menus: original structure and Ares today (TODO 815)

Source: OrcaSlicer v2.5.5 (`3c88cf761`). This document is the ordering/structure table
before any code change. Pictures are the 2.5.5 window main level (submenus do not open under
Xvfb; their rows below come from the source) and Ares today, both at the same menu level.

| Native object menu | Native part menu | Native multi-selection | Native instance |
| --- | --- | --- | --- |
| ![native object](object-menu-structure/native-object-menu.png) | ![native part](object-menu-structure/native-part-menu.png) | ![native multi](object-menu-structure/native-multi-selection-menu.png) | ![native instance](object-menu-structure/native-instance-menu.png) |
| ![Ares object](object-menu-structure/ares-object-menu.png) | ![Ares part](object-menu-structure/ares-part-menu.png) | ![Ares multi](object-menu-structure/ares-multi-selection-menu.png) | ![Ares instance](object-menu-structure/ares-instance-menu.png) |

`ObjectMenu.tsx` is one flat list shared by object, part and multi selections; `RowMenu.tsx`
selects `InstanceMenu.tsx` for copy rows. The original builds separate `m_object_menu`
(`create_extra_object_menu`, `GUI_Factories.cpp:1761-1811`, plus `object_menu()` insertions
`:2140-2152`), `m_part_menu` (`create_bbl_part_menu`, `:1884-1910`, plus `part_menu()`
insertions `:2167-2174`), `multi_selection_menu()` (`:2206-2297`) and `m_instance_menu`
(`:2118-2124`, `append_menu_item_instance_to_object` `:983-1003`).

## Object menu (`m_object_menu`)

Rows in original order; submenu children are indented.

| # | Label | Tooltip | Show condition | Enable condition | Source line | Ares component today | Missing in core |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | Invalidate cut info | — | selected object is cut | `can_invalidate_cut_info` | `GUI_Factories.cpp:1676-1702`, inserted at `:2143` | `ObjectMenu.tsx` button | exists (`invalidate_cut`) |
| 2 | Edit text | — | single text volume | text part | `:1583-1628`, inserted at `:2144` | missing from object menu (text window has its own edit path) | exists (text volume API) |
| 3 | Edit SVG | — | single SVG volume | SVG part | `:1630-1674`, inserted at `:2145` | missing from object menu | exists (SVG volume API) |
| 4 | Clone | — (Ctrl+K shortcut) | always | always | `:2391-2401`, called `:1764` | `ObjectMenu.tsx` Clone | exists (`cloneObjects`) |
| 5 | Instances ▸ | — | always | always | `:1766-1772` | missing as submenu; children are top-level/separate today | — |
| 5a | Add instance (+ key) | Add one more instance of the selected object | always | `can_increase_instances` | `:2322-2338` | `ObjectMenu.tsx` Add instance | exists (`increaseInstances`) |
| 5b | Remove instance (- key) | Remove one instance of the selected object | always | `can_decrease_instances` | `:2329-2331` | `ObjectMenu.tsx` Remove instance | exists (`decreaseInstances`) |
| 5c | Set number of instances… | Change the number of instances of the selected object | always | `can_increase_instances` | `:2332-2334` | `ObjectMenu.tsx` Set number of instances | exists (`setNumberOfCopies`) |
| 5d | Fill bed with instances… | Fill the remaining area of bed with instances of the selected object | always | `can_increase_instances` | `:2335-2337` | `ObjectMenuFillBed.tsx` (top level) | exists (`fillBedWithInstances`) |
| 5e | Set as An Individual Object / Set as Individual Objects | — | selected copies all belong to one object; all copies selected gives plural | `can_set_instance_to_object` | `:983-1003` | `InstanceMenu.tsx` via `RowMenu.tsx`; not in object menu | exists (`split_instances`) |
| — | separator | | | | `:1774` | missing/order differs | |
| 6 | Center | — | View3D and selection bbox centre differs from plate centre | same as show | `:2417-2434` | `ObjectMenu.tsx` Center | exists (`centerObject(s)`) |
| 7 | Drop | — | View3D and `selection.can_drop` | same as show | `:2494-2507` | `DropItem`/`ObjectMenuDrop.tsx` | exists (`drop`) |
| 8 | Transform ▸ | — | always | always | `:1367-1391`, called `:1781` | Mirror is top-level label; no Transform submenu; Convert units missing | — |
| 8a | Mirror: (label) | — | `show_mirror` | disabled | `:1371-1373` | `ObjectMenu.tsx` "Mirror:" label | — |
| 8b | Along X Axis / Along Y Axis / Along Z Axis | Mirror along the X/Y/Z axis | `show_mirror` | always | `:1374-1379` | `ObjectMenu.tsx` MIRROR items | exists (`mirrorInstance`) |
| 8c | Scale to build volume | Scale an object to fit the build volume | `is_scalable` | `can_scale_to_print_volume` | `:1382-1385`, `:1204-1210` | `ObjectMenu.tsx` Scale to build volume (top level) | exists (`scaleToFit`) |
| 8d | Convert from Inches / Restore to Inch / Convert from Meters / Restore to Meter | — | Transform submenu; each row only when its `can_append` allows | per-volume source flag | `GUI_Factories.cpp:1296-1348`, `:2140`, `:2168` | Transform submenu rows (`menuRows/align.ts`, `state/convertUnits.ts`); `PlaterSession::convert_units` scales mesh/offset and updates `source_in_*` | exists (`PlaterSession::convert_units`) |
| 9 | Align/Distribute ▸ | Align and distribute objects | `can_align(X_MIN)` | submenu children individually gated by `can_align`/`can_distribute` | `:2436-2493`, called `:1783` | `ObjectMenuAlignDistribute.tsx` (only when parts/multi objects; not object-level label) | exists (`align`/`distribute`, `alignParts`/`distributeParts`) |
| 9a | Distribute left-right (X), front-back (Y), top-bottom (Z) | — | submenu shown | `can_distribute` | `:2459-2463` | `ObjectMenuAlignDistribute.tsx` | exists |
| 9b | Align left/right/left-right center, front/back/front-back center, bottom/top/top-bottom center | — | submenu shown | `can_align` | `:2465-2478` | `ObjectMenuAlignDistribute.tsx` | exists |
| 10 | Modify ▸ | — | always | always | `:1393-1434`, called `:1784` | Split/Simplify/Smooth/Fix are top-level; no Modify submenu | — |
| 10a | Split: To Objects / To Parts | Split the selected object into multiple objects/parts | `splittable` | `can_split(true/false)` | `:1397-1406` | `ObjectMenuSplit.tsx` | exists (`splitToObjects`, `splitToParts`) |
| 10b | Mesh boolean | Mesh boolean operations including union and subtraction | `mesh_boolean` | `can_mesh_boolean` | `:1408-1416` | on W37 branch (TODO 734), not in this branch; added when branches meet, no placeholder | none (exists on W37) |
| 10c | Simplify Model | — | `is_mesh && !multi_selection` | `can_simplify` | `:1421-1423`, `:2403-2408` | `SimplifyMenuItem.tsx` | exists (`simplify`) |
| 10d | Subdivision mesh (Lost color) | — | `is_mesh && !multi_selection` | `can_smooth_mesh` | `:1424-1425`, `:2410-2415` | `SmoothMeshMenuItem.tsx` | exists (`smoothMesh`) |
| 10e | Fix Model | — | `is_mesh` | `can_fix_through_cgal` | `:1427-1431`, `:1066-1073` | `FixModelMenu.tsx` | exists (`fixModel`) |
| — | separator | | | | `:1786` | missing | |
| 11 | Delete (Backspace) | Delete the selected object | always | `can_delete` | `:598-609`, called `:1788` | `ObjectMenu.tsx` Delete | exists (`deleteObject`/`deleteInstance`) |
| — | separator | | | | `:1790` | missing | |
| 12 | Add Part ▸ / Add Negative Part ▸ / Add Modifier ▸ / Add Support Blocker ▸ / Add Support Enforcer ▸ / Add Precise Seam ▸ | — | object/instance selected (`is_instance_or_object_selected`) | same | `:790-824`, called `:1793` | `ObjectMenuVolumes.tsx` + `AddVolumeMenu.tsx`; separate submenus in S1 (not inline rows) | exists (`addPart`, `loadPartFile`, `addPrimitive`); Add Text/SVG open existing tools in S1 |
| 12a | Load… | — | submenu shown | — | `:611-617` | `AddVolumeMenu.tsx` Load… | exists (`loadPartFile`) |
| 12b | Cube, Cylinder, Sphere, Cone, Disc, Torus | — | submenu shown | always | `:620-638` | `AddVolumeMenu.tsx` shapes | exists (`addPart`); Torus may be missing shape? check core |
| 12c | Add Text / Add SVG | — | submenu shown | text/SVG gizmo | `:640-645`, `append_menu_item_add_text/svg` | missing in AddVolumeMenu | exists emboss/SVG volume API |
| 13 | Height Range Modifier | — | object/instance selected | same | `:826-831` | `ObjectMenuHeightRange.tsx` | exists (`layersEditing`) |
| 14 | Change Filament ▸ | Set Filament for selected items | `filaments_count > 1`, selected item compatible | always | `:2569-2655`, inserted `:2149` | separate submenu in S1 (not inline `FilamentAssignment` rows); `FilamentAssignment.tsx` currently inline | exists (`setFilament`) |
| 15 | Flush Options ▸ | — | object menu props position | `showsFlushOptions` | `:1211-1218`, inserted `:2150` | `ObjectFlushOptions.tsx` | exists (`showsFlushOptions`/flush API) |
| 16 | Printable (V) | — | object/instance selection | always (check state from instance) | `:1012-1039`, called `:1800` | `ObjectMenu.tsx` Printable | exists (`togglePrintable`/`setPrintable`) |
| 17 | Auto Drop | Automatically drops the selected object to the build plate. | object/instance selection | always (check state) | `:1041-1056`, called `:1801` | `ObjectMenu.tsx` Auto Drop | exists (`toggleAutoDrop`/`setAutoDrop`) |
| — | separator | | | | `:1803` | missing | |
| 18 | Edit Process Settings | Edit Process Settings | selection is object/instance/volume (single or multiple) | same | `:2509-2524`, called `:1804` | menu entry missing; the same settings-panel switch exists above the process settings (S1 adds the entry) | none needed (`ObjectList::switch_to_object_process`) |
| 19 | Copy Process Settings | Copy Process Settings | single full object/instance/volume-or-modifier | same | `:2526-2536` | `ObjectMenuProcessSettings.tsx` Copy | exists (`copyProcessSettings`) |
| 20 | Paste Process Settings | Paste Process Settings | `can_paste_settings_into_list` | clipboard kind matches | `:2538-2547` | `ObjectMenuProcessSettings.tsx` Paste | exists (`pasteProcessSettings`) |
| 21 | Edit in Parameter Table | Edit print parameters for a single object | single full object/instance/volume | same | `:2549-2567`, inserted `:2148` | `ObjectMenuParameterTable.tsx` | exists (`objectTable`) |
| — | separator | | | | `:1808` | missing | |
| 22 | More ▸ | — | always | always | `:1436-1456`, called `:1810` | `ObjectMenuMore.tsx` | — |
| — | Reload from disk | Reload the selected object from disk | `disk_op` | `can_reload_from_disk` | `:1117-1124` | documented difference: a browser cannot read the file path again, so there is no entry | — |
| 22b | Replace 3D file… | Replace the selected part with a new 3D file | single selection, not multi | `can_replace_with_stl` | `:1125-1190` | `ObjectMenuMore.tsx` Replace 3D file… | exists (`replace_volume_with_model`) |
| 22c | Replace all with 3D files… | Replace all selected parts with 3D files from folder | `disk_op` | `can_replace_all_with_stl` | `:1192-1203` | More row (`menuRows/more.ts`); the browser chooses several files and matches them by `source_file` leaf name; disabled for one selected volume or a cut object | exists (`replace3dFile` loop) |
| 22d | Export as one STL… / Export as one DRC… | — | `export_op` | single/multiple full instance/object | `:1075-1116` | `ObjectMenuStlExport.tsx` Export as one STL…; DRC export exists in W8 batch (ARD-0144), added when branches meet, no placeholder | STL exists; DRC on W8 |
| 22e | Export as STLs… / Export as DRCs… | — | `export_op && multi_selection` | multiple full instance/object | `:1088-1116` | `ObjectMenuStlExport.tsx` Export as STLs…; DRC export exists in W8 batch (ARD-0144), added when branches meet, no placeholder | STL exists; DRC on W8 |

## Part menu (`m_part_menu`)

| # | Label | Tooltip | Show condition | Enable condition | Source line | Ares component today | Missing in core |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | Center | — | View3D, selection not at plate centre | same | `:2417-2434`, called `:1888` | `ObjectMenu.tsx` Center | exists |
| 2 | Drop | — | View3D, `can_drop` | same | `:2494-2507`, called `:1889` | `DropItem` | exists |
| 3 | Transform ▸ | — | always | always | `:1367-1391`, called `:1891` | Mirror top-level; missing submenu/Convert units | — |
| 3a | Mirror: / Along X/Y/Z Axis | Mirror along X/Y/Z axis | `show_mirror=true` | always | `:1371-1379` | `ObjectMenu.tsx` Mirror items (whole object menu) | exists |
| 3b | Scale to build volume | Scale an object to fit the build volume | `is_scalable=true` | `can_scale_to_print_volume` | `:1382-1385` | `ObjectMenu.tsx` Scale to build volume | exists |
| 3c | Convert from Inches / Restore to Inch / Convert from Meters / Restore to Meter | — | part Transform submenu; per-volume source flag | per-volume source flag | `GUI_Factories.cpp:1296-1348`, `:2168` | part Transform submenu rows (Convert rows only until TODO 828 adds Mirror/Scale for parts) | exists (`PlaterSession::convert_units`) |
| 4 | Align/Distribute ▸ | Align and distribute objects | `can_align(X_MIN)` | children gated | `:2436-2493`, called `:1892` | `ObjectMenuAlignDistribute.tsx` parts mode | exists |
| 5 | Modify ▸ | — | always | always | `:1393-1434`, called `:1893` | Split/Simplify/Smooth/Fix top-level | — |
| 5a | Split: To Objects / To Parts | Split selected object into multiple objects/parts | `splittable=true` | `can_split` | `:1397-1406` | `ObjectMenuSplit.tsx` | exists |
| 5b | Simplify Model / Subdivision mesh (Lost color) | — | `is_mesh=true && !multi_selection` | `can_simplify` / `can_smooth_mesh` | `:1421-1425` | `SimplifyMenuItem.tsx` / `SmoothMeshMenuItem.tsx` | exists |
| 5c | Fix Model | — | `is_mesh=true` | `can_fix_through_cgal` | `:1427-1431` | `FixModelMenu.tsx` | exists |
| 6 | Edit text | — | text volume | text part | `:1583-1628`, called `:1894` | missing from part menu | exists |
| — | separator | | | | `:1897` | missing | |
| 7 | Delete (Backspace) | Delete the selected object | always | `can_delete` | `:598-609`, called `:1898` | `ObjectMenu.tsx` Delete | exists |
| — | separator | | | | `:1900` | missing | |
| 8 | Change Type ▸ | Change part type | always | per-type / last-solid guard | `:901-980`, called `:1901` | `ObjectMenuVolumes.tsx` Change Type | exists (`setPartType`) |
| 8a | Part / Negative Part / Modifier / Support Blocker / Support Enforcer / Precise Seam (check items) | — | submenu shown | last-solid/refusal rules | `:918-980` | `ObjectMenuVolumes.tsx` CHANGE_TYPES | exists |
| 9 | Change Filament ▸ | Set Filament for selected items | `filaments_count > 1`, compatible part | always | `:2569-2655`, inserted `:2172` | `FilamentAssignment.tsx` | exists |
| 10 | Precise Seam Type ▸ | Choose precise seam subtype | all selected volumes Precise Seam | always; six check items tick present subtypes | `:1458-1584`, inserted `:2173` | `ObjectMenuPreciseSeam.tsx` | exists (six `PartType` targets) |
| — | separator | | | | `:1904` | missing | |
| 11 | Edit Process Settings | Edit Process Settings | single object/instance/volume | same | `:2509-2524`, called `:1905` | menu entry missing; same settings-panel switch exists above the process settings (S1 adds it) | none needed |
| 12 | Copy Process Settings | Copy Process Settings | single full object/instance/volume/modifier | same | `:2526-2536` | `ObjectMenuProcessSettings.tsx` Copy | exists |
| 13 | Paste Process Settings | Paste Process Settings | `can_paste_settings_into_list` | clipboard kind matches | `:2538-2547` | `ObjectMenuProcessSettings.tsx` Paste | exists |
| 14 | Edit in Parameter Table | Edit print parameters for a single object | single full object/instance/volume | same | `:2549-2567`, inserted `:2171` | `ObjectMenuParameterTable.tsx` | exists |
| — | separator | | | | `:1908` | missing | |
| 15 | More ▸ | — | always | always | `:1436-1456`, called `:1909` | `ObjectMenuMore.tsx` | — |
| — | Reload from disk | Reload the selected object from disk | `disk_op=true` | `can_reload_from_disk` | `:1117-1124` | documented difference: a browser cannot read the file path again, so there is no entry | — |
| 15b | Replace 3D file… | Replace the selected part with a new 3D file | `!multi_selection` | `can_replace_with_stl` | `:1125-1190` | `ObjectMenuMore.tsx` | exists |
| 15c | Replace all with 3D files… | Replace all selected parts with 3D files from folder | `disk_op=true` | `can_replace_all_with_stl` | `:1192-1203` | More row (`menuRows/more.ts`); enabled for several parts, disabled for one part or a cut object; browser chooses several files and matches by `source_file` leaf name | exists (`replace3dFile` loop) |

## Multi-selection menu (`multi_selection_menu`, `GUI_Factories.cpp:2206-2297`)

Selection kinds: all rows are plate rows; several objects/instances; several parts (`multi_volume`).
Mixed undefined rows show no menu.

| Branch | Label | Tooltip | Show condition | Enable condition | Source line | Ares component today | Missing in core |
| --- | --- | --- | --- | --- | --- | --- | --- |
| plate rows | Replace all with 3D files… | Replace all selected parts with a new 3D file | all selected rows are plates | `can_replace_all_with_stl` | `:2226-2230` | plate menu row calls `replaceAll3dFiles` on the plate's parts, disabled without objects (TODO 839) | exists (`replace3dFile` loop) |
| objects | Assemble | Merge the selected objects into one object with multiple parts | `!multi_volume`, `can_merge_to_multipart_object` | same | `:2235-2238` | `ObjectMenu.tsx` Assemble | exists (`assembleSelection` / merge) |
| objects | separator | | | | `:2237` | missing | |
| objects | Center | — | View3D, not at centre | same | `:2240` | `ObjectMenu.tsx` Center | exists |
| objects | Drop | — | View3D, `can_drop` | same | `:2241` | `DropItem` | exists |
| objects | Transform ▸ | — | always | always; Convert units child | `:2243-2244` | Mirror not shown in multi; missing submenu/Convert units | — |
| objects | Align/Distribute ▸ | Align and distribute objects | `can_align(X_MIN)` | children gated | `:2245` | `ObjectMenuAlignDistribute.tsx` multi | exists |
| objects | Fix Model | — | always | `can_fix_through_cgal` | `:2248` | `FixModelMenu.tsx` | exists |
| objects | separator | | | | `:2250` | missing | |
| objects | Delete (Backspace) | Delete the selected object | always | `can_delete` | `:2251` | `ObjectMenu.tsx` Delete | exists |
| objects | separator | | | | `:2253` | missing | |
| objects | Change Filament ▸ | Set Filament for selected items | `filaments_count > 1` | compatible items | `:2254` | `FilamentAssignment.tsx` | exists |
| objects | Printable (V) | — | object/instance selection | check all printable | `:2255` | `ObjectMenu.tsx` Printable | exists |
| objects | Auto Drop | Automatically snaps the selected object to the build plate. | object/instance selection | check all auto drop | `:2256` | `ObjectMenu.tsx` Auto Drop | exists |
| objects | separator | | | | `:2258` | missing | |
| objects | Edit Process Settings / Copy Process Settings / Paste Process Settings | — | selection object/instance | copy single; paste clipboard kind | `:2259` | `ObjectMenuProcessSettings.tsx` Copy/Paste; Edit entry missing (S1 adds, no core needed) | copy/paste exists |
| objects | separator | | | | `:2261` | missing | |
| objects | More ▸ | — | always | Reload/Replace all/Export one or multi STL/DRC | `:2263` | `ObjectMenuMore.tsx`, `ObjectMenuStlExport.tsx` (missing Reload/Replace all/DRC) | STL exists; Reload/Replace-all/DRC missing |
| parts | Center | — | View3D, not at centre | same | `:2268` | `ObjectMenu.tsx` Center | exists |
| parts | Drop | — | View3D, `can_drop` | same | `:2269` | `DropItem` | exists |
| parts | Transform ▸ | — | always | always; Convert units child | `:2271-2272` | missing submenu/Convert units | — |
| parts | Align/Distribute ▸ | Align and distribute objects | `can_align(X_MIN)` | children gated | `:2273` | `ObjectMenuAlignDistribute.tsx` parts | exists |
| parts | Modify ▸ | — | always | Split/Mesh boolean/Fix Model | `:2274` | `ObjectMenuSplit.tsx`, `FixModelMenu.tsx`; Mesh boolean missing | mesh boolean missing |
| parts | separator | | | | `:2278` | missing | |
| parts | Delete (Backspace) | Delete the selected object | always | `can_delete` | `:2279` | `ObjectMenu.tsx` Delete | exists |
| parts | separator | | | | `:2281` | missing | |
| parts | Change Filament ▸ | Set Filament for selected items | `filaments_count > 1` | compatible parts | `:2282` | `FilamentAssignment.tsx` | exists |
| parts | Change Type ▸ | Change part type | always | per-type / last-solid guard | `:2282` | `ObjectMenuVolumes.tsx` Change Type | exists |
| parts | Precise Seam Type ▸ | Choose precise seam subtype | all selected parts Precise Seam | always; ticks present subtypes | `:2286` | `ObjectMenuPreciseSeam.tsx` | exists |
| parts | Auto Drop | Automatically snaps the selected object to the build plate. | volume selection | check all auto drop | `:2287` | `ObjectMenu.tsx` Auto Drop (multi) | exists |
| parts | separator | | | | `:2289` | missing | |
| parts | Edit Process Settings / Copy Process Settings / Paste Process Settings | — | volume selection | copy single; paste clipboard kind | `:2290` | `ObjectMenuProcessSettings.tsx` Copy/Paste; Edit entry missing (S1 adds, no core needed) | copy/paste exists |
| parts | separator | | | | `:2292` | missing | |
| parts | More ▸ | — | always | Reload/Replace all (no export) | `:2294` | `More` row: Replace all with 3D files… (enabled for several parts); Reload stays a browser difference | exists (`replace3dFile` loop) |

## Instance menu (`m_instance_menu`)

| # | Label | Tooltip | Show condition | Enable condition | Source line | Ares component today | Missing in core |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 1 | Set as An Individual Object / Set as Individual Objects | — | list right click on a copy row, or several copies of one object selected; plural when all copies are selected | `can_set_instance_to_object` (object exists and has more than one instance) | `GUI_Factories.cpp:983-1003`, `:2118-2124`; `GUI_ObjectList.cpp:1698-1760` | `RowMenu.tsx` -> `InstanceMenu.tsx` | exists (`can_set_instance_to_object`, `split_instances`) |

## S1 corrections and deferred rows

The S1 command pass restored the old component's `disabled`, `title`, `onClick`, shortcut
and colour swatch behaviour on the rows, fixed object commands to take the scene index, and
made every part command act on the selected part. The table above keeps the source order;
these notes record where the runtime menu differs from the table or the core lacks a part
command:

- **Rename (object, part)** — v2.5.5 defines `append_menu_item_rename` (`GUI_Factories.cpp:1058`)
  and calls it from `create_common_object_menu` (`:1730`), but `create_object_menu` is commented
  out at `:2109`, so the runtime object and part menus have no Rename. Ares keeps its pre-S1
  Rename row in both menus because touch devices have no F2 (existing `viewportObjectMenu`,
  `objectListDoubleClick` and `platerMenuCommandsSlice2` specs cover it); F2 stays too.
- **Part menu Center and Transform** — the core has only object-level `center_object` and
  `mirror`/`scale_to_fit` commands, which would change the whole object. The part menu leaves
  out Center and Transform rather than run an object command; part Drop uses `drop_parts`,
  part Auto Drop uses `set_auto_drop` on the owning volume objects, part Delete uses
  `deleteSelection("list")`, and part Align/Distribute uses the parts-mode core operations.
  Multi-part selection leaves out Center and Transform for the same reason and keeps Fix
  Model (selected volumes) in Modify.
- **Multi-part Modify** — Split and Simplify apply to one target; multi-part Modify keeps Fix
  Model for the selected volumes.
- **Replace all with 3D files (S3)** — `moreRows` adds the row for object, part and multi-selection menus with `can_replace_all_with_stl`'s gate (not a cut object and not exactly one selected volume, counting the parts of every selected copy). The browser chooses several files instead of a folder and matches each by the `source_file` leaf name; `replaceAll3dFiles` calls the existing `replace3dFile` once per selected part, so each replacement has its own undo step, a broken file reports "failed to replace" (no undo step), a missing file reports "file does not exist" and the other parts still replace, and a file with several parts shows the existing "Unable to replace with more than one volume" box. `Replace 3D file...` is shown disabled on a single selection whose selected copies have more than one part (or a cut object).
- **Convert units (S2)** — the four source rows (`Convert from Inches`, `Restore to Inch`, `Convert from Meters`, `Restore to Meter`) sit directly in the Transform submenu after Scale (part/multi-part Transform shows the Convert rows; Mirror/Scale for parts wait for TODO 828). `availableConversions` mirrors `append_menu_items_convert_unit`'s per-volume source-flag gate. `PlaterSession::convert_units` follows `Plater::convert_unit`: it removes the converted objects and appends them at the end of the list in their original order, selects the converted objects/volumes, writes `source_object_id`/`source_volume_id` on every non-empty volume of each new object and clears the brim ears (and SLA points when present). Like `ModelObject::convert_units` (`Model.cpp:2013-2077`) every new volume is built with `add_volume(mesh)`: identity rotation/scale/mirror, mesh centered by `center_geometry_after_creation`, and only `set_offset(koef * old offset)` (or the old offset for parts not converted); text/SVG data (`emboss_shape`, `text_configuration`), cut connector information (`cut_connector`) and relief painting/settings are dropped (relief painting does not exist on this branch yet: at the merge); the precise seam type is preserved like `vol->set_type(volume->type())`; the page asks `convert_unit_questions` through the same `answerTooLarge` dialog as imported files (`Object too large`: No keeps the converted size, Yes scales the instance; ratio > 10000 scales the mesh) before applying the conversion in one undo step. `ConversionType` deserializes the four camelCase names the page sends; the two source getters were removed in favour of `converted_from()`.
- **Edit text, Edit SVG, Add Text, Add SVG** — wait for the 728 emboss merge: when 728 is
  merged, the object/part menus call the text/SVG edit window for a single text/SVG volume
  and the Add Part submenus call the text/SVG add tool.
- **Mesh boolean** — waits for W37 (TODO 734); no placeholder row on this branch.
- **Export as one STL… / Export as STLs…** — live under More for single and multi-object
  selections; part More has Replace 3D file… only.
- **Fill bed with copies** — the old top-level row is kept under Instances beside Fill bed
  with instances…; both use the object's index and are disabled while busy or for a cut
  object.
- **Flush Options** — its submenu is built from the same `showsFlushOptions`, process value
  fallback and object-key write as before; disabled while slicing/busy or when the process
  disables the prime tower.
- **Change Filament** — submenu rows show the slot colour swatch and slot number and keep the
  `Filament N: name` accessible label.
- **Edit Process Settings** — toggles the same store state as the Process panel's Objects
  button; it no longer searches the document for the button.
- **Context menu viewport and disabled rows (TODO 839)** — `PopupMenu`/`MenuRows` clamp the
  root menu and every submenu to the window in a layout effect before paint (submenus open left
  of the row and shift up when needed; menus taller than the window scroll with
  `max-height: 100vh`). One `.context-menu button:disabled, .context-menu button[aria-disabled="true"]`
  rule dims labels, arrows and swatches and removes hover, replacing the File menu special rule.
  The plate menu adds `Reload All` (always grey, title `Reload all from disk`; browser difference)
  after `Add Models` and `Replace all with 3D files...` after another separator, disabled without
  objects and calling `replaceAll3dFiles` on the plate's parts.

## Slices

1. **S1 (now) — structure, order, separators and submenus with today's commands, plus entries needing no core.** Merge the common menu component; build all four menus in the original order with separators/submenus; add `Edit text`, `Edit SVG`, `Add Text`, `Add SVG` (open the existing text/SVG tools) and `Edit Process Settings` (same settings-panel switch above the process settings). Change Filament and the "Add … Part" entries are separate submenus, not inline rows. Mesh boolean (W37) and DRC export (W8) arrive when those branches meet; no placeholders. Reload from disk stays a documented browser difference (no entry). Replace all with 3D files is deferred to S3.
2. **S2 — Convert units.** Core command plus the `Transform` submenu entry (and its multi-selection form).
3. **S3 — Replace all with 3D files…** Core command plus the multi-selection/part entry; the original asks for a folder and matches by file name; in the browser several files are chosen.

Entries deferred by source conditions (for example `Edit text`/`Edit SVG` only on text/SVG parts, `Fill bed with instances` only from the object menu's Instances submenu) remain source-gated when implemented.

## TODO 828 selection table (before code)

| Command | Selection kind | Original source | What the original changes | Existing Ares core |
| --- | --- | --- | --- | --- |
| Center | one part | `Plater.cpp:10965-10968` → `Selection.cpp:543-555`; `move_to_center` `:1250-1281` Volume branch | volume offset (volume transform translation) by `plate_center - selection bbox center`; instance untouched | none for parts (`center_object` / `center_objects` only shift instances) |
| Center | several parts of one object | `Selection.cpp:543-555`, `:1250-1281` Volume branch over the selected volumes | each selected volume offset by the shared displacement of the union bbox | none for parts |
| Center | several objects or copies | `Plater.cpp:10965-10968` → `Selection.cpp:543-555` Instance branch; `move_to_center` `:1250-1281` | instance offset for each fully selected instance (all instances of selected objects); volume offset only for partial-instance selection | `center_objects` (and `center_object` for one object) |
| Mirror X/Y/Z | one part | `Plater.cpp:10975-10978` → `GLCanvas3D::mirror_selection` `:3216-3226` → `Selection.cpp:1716-1720` → `scale_and_translate` `:1635-1714` single-volume/modifier branch | volume matrix (mirror sign in volume scale and its translation), then `do_mirror` `GLCanvas3D.cpp:6142-6190` writes the volume transformation | none for parts (`mirror(object, instance, axis)` only mirrors the instance) |
| Mirror X/Y/Z | several parts of one object | same path, `scale_and_translate` `:1635-1714` non-single-volume branch (`transform_volume_relative`, world) | each selected volume matrix scaled around the dragging center (world relative) | none for parts |
| Mirror X/Y/Z | several objects or copies | `scale_and_translate` `:1635-1714` Instance branch; `do_mirror` `GLCanvas3D.cpp:6142-6190` | instance matrix (scale sign, offset) and assemble transform; all selected instances | `mirror` for one instance; multi-object loop absent |
| Scale to build volume | one part / several parts | `Plater.cpp:11133-11153`; `can_scale_to_print_volume` `:14936-14945`; `Selection.cpp:1489-1588` | does nothing for Volume mode (`get_mode() != Volume` in the predicate) | none needed for parts |
| Scale to build volume | several objects or copies | `Plater.cpp:11133-11153`; `Selection.cpp:1489-1588` `fit_rectangle` `:1511-1532`, `fit_circle` `:1534-1569` | one joint scale and translation on every selected instance (rectangle: largest `min(sx,sy,sz)`; circle: enclosing circle of the selection hull), then ground z | `scale_to_fit(object, instance)` only fits one full instance; no multi-object selection form |

## Lost-row audit (batch 10d merge, 0.1.124 vs tip)

Checked every label of the original object, part, plate, free-area and multi-selection menus against the page on tip 0c86d93248:

| Row | 0.1.124 | Your menus | Original GUI_Factories.cpp | Kept / moved / removed on purpose |
| --- | --- | --- | --- | --- |
| Edit text / Edit SVG | present | present (object + part) | `:1125-1190` batch row; object menu | kept |
| Add Text / Add SVG | in Add Part submenu | present in Add Part, Add Primitive (SVG) and free-area Text | `:610-638`, `:1708-1727` | kept, Text also on free area |
| Export as one DRC… / Export as DRCs… | present in More | present in More beside STL rows | `:1096-1116`, `:1450-1451` | kept |
| Reload All (plate) | absent | present, always disabled | `:2080-2090` | kept, browser cannot read files again |
| Replace all with 3D files… (plate) | absent | present, disabled without objects | `:2092-2103` | kept |
| Reload from disk (object/part More) | absent | absent | `:1117-1124` | removed on purpose: browser difference, no entry |
| Mesh boolean | absent | absent | `:1400-1435` | missing because W37 (TODO 734); no placeholder |
| Part/several-part Center and Transform | absent | absent | `:2417-2434`, `:1888` | missing because TODO 828 (part commands) |
| Center/Transform on one part | object-level only | object-level only | `:1888` | same, part rows wait for TODO 828 |
| Everything else in the tables above | present | present | as listed per row | kept |

No row is lost without a reason after adding the Add Part Text/SVG rows (8d3a5b52d1) and the DRC rows (139e859779).
