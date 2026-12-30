# OrcaSlicer 2.5.5 window-function inventory

Source: `OrcaSlicer v2.5.5` (`3c88cf761e`). State checked in the browser app of
`origin/coord/batch10c-1230`; no product code changes accompany this table.
S = one dialog/service or small widget; M = one panel or a coherent tool; L = a
new core slice or multi-surface workflow. `not in a browser` means the platform
has no equivalent (native window/menu/multi-window APIs), not an Ares gap.

## Main menu, top bar and file/start entry points

| Function | What it does | Source | State in Ares | Size | Missing core part |
|---|---|---|---|---|---|
| New Window | Opens another native window | MainFrame.cpp:3041 | not in a browser, because tabs already isolate projects | S | none |
| New Project | Clears the scene and starts a project | MainFrame.cpp:3046 | yes: `shell/FileMenu.tsx` `startNewProject` | S | none |
| Open Project | Opens a project file | MainFrame.cpp:3052-3056 | yes: `shell/FileMenu.tsx` | S | none |
| Recent files | Lists recent projects | MainFrame.cpp:3063 | yes: `shell/FileMenu.tsx` recent list | S | none |
| Save Project / Save As | Saves the current 3MF | MainFrame.cpp:3083-3097 | yes: `shell/FileMenu.tsx`, project download | M | none |
| Publish 3MF | Publishes a minimal shareable project | MainFrame.cpp:3107-3111 | in work: TODO 738 | L | PublishSettings/PresetBundle publish flow |
| Import model | Imports 3MF/STL/STEP/SVG/OBJ/AMF | MainFrame.cpp:3122-3128 | partly: 3MF/STL/STEP/SVG/OBJ/AMF accepted (modelFiles.ts); no DRC/OLTP model import UI | M | DRC/OLTP model readers |
| Import ZIP archive | Imports models from a ZIP | MainFrame.cpp:3132 | partly: `FileArchiveDialog.tsx` | S | archive model shaping |
| Import Configs | Loads preset/config files | MainFrame.cpp:3135 | yes: `FileMenu.tsx` preset input | M | none |
| Export all objects as one STL / STLs | Exports objects | MainFrame.cpp:3144-3147 | yes: `shell/FileMenu.tsx` | S | none |
| Export all objects as DRC / DRCs | Exports DRCs | MainFrame.cpp:3150-3153 | yes/partly: FileMenu items present; DRC writer is core | S | none |
| Export Generic 3MF | Exports a generic 3MF | MainFrame.cpp:3156 | yes: `FileMenu.tsx` | S | none |
| Export plate sliced file / all plates | Exports sliced 3MFs | MainFrame.cpp:3160-3164 | yes: `FileMenu.tsx` | S | none |
| Export G-code | Exports the current plate G-code | MainFrame.cpp:3168 | yes: `FileMenu.tsx` | S | none |
| Export toolpaths as OBJ | Exports viewer toolpaths | MainFrame.cpp:3172 | yes: `FileMenu.tsx:168-175` -> `state/toolpathExport.ts:22` | S | none |
| Export Preset Bundle | Exports all presets | MainFrame.cpp:3177 | in work: TODO 746 | M | preset bundle export |
| Sync Presets / Preset Bundle | Cloud/bundle dialogs | MainFrame.cpp:3180-3182 | no: disabled with reasons | L | cloud/bundle provider |
| Quit | Exits the app | MainFrame.cpp:3187-3190 | not in a browser, because closing the tab is the browser action | S | none |
| Top bar: Open/Add/Arrange/Orient/Slice/Print | Main workflow buttons and slice menu | MainFrame.cpp:2320-2490 | yes: `shell/TopBar.tsx`; Print/Send to printer partly (browser print/download only) | M | print-host upload for Send |
| Start options/window | CLI start tab/device/calibration pages | MainFrame.cpp:1615-1787 | partly: setup wizard/device pages (`devices/DevicesPage.tsx`); no calibration tab | L | calibration/device backend |
| Drag-and-drop files | Drops models/configs/projects | Plater.cpp drop handlers; `PlaterDropTarget` | yes: `shell/dropEntries.ts`, `shell/ProjectDropDialog.tsx` | S | none |
| Search/settings search | Finds a setting | MainFrame.cpp:2906-2915 | yes: `SettingsSearchDialog.tsx` | S | none |
| Keyboard Shortcuts dialog | Lists/edits bindings | MainFrame.cpp:2915 | yes: `shell/ShortcutsDialog.tsx` | M | none |
| Show Configuration Folder | Opens the config directory | MainFrame.cpp:2923 | not in a browser, because there is no local config directory | S | none |
| Network Test / 3D Scene Benchmark | Native diagnostics | MainFrame.cpp:2936-2942 | no: browser diagnostics are not ported | S | benchmark/network probe |
| Preferences | Opens preferences | MainFrame.cpp:3615 | yes: `shell/PreferencesDialog.tsx` (row coverage below) | M | none |
| Help/About/Version | Version and about dialogs | MainFrame.cpp:2950-3000 | yes: `shell/AboutDialog.tsx` | S | none |

## Plate toolbar and plate buttons

| Function | What it does | Source | State in Ares | Size | Missing core part |
|---|---|---|---|---|---|
| Add/delete plate | Adds or removes a build plate | GLCanvas3D.cpp:7491-7664; PartPlate.cpp | yes: `PlaterToolbar.tsx`, `state/plates.ts` | M | none |
| Plate selection/rename | Selects, names and numbers plates | PartPlate.cpp; GLCanvas3D.cpp | yes: `PlateStrip.tsx`, `PlateNameDialog.tsx` | S | none |
| Slice plate / Slice all | Slices one or all plates | GLCanvas3D.cpp:7491-7664 | yes: `TopBar.tsx`, `state/slice` | M | none |
| Arrange / Arrange all | Auto-arranges objects | GLCanvas3D.cpp:7491-7664 | yes: `ArrangeMenu.tsx`, `state/arrange` | M | none |
| Orient / Lay on face | Auto-orients objects | GLCanvas3D.cpp:7491-7664 | yes: `PlaterToolbar.tsx`, `state/autoOrient` | M | none |
| Split to objects/parts | Splits a mesh | GLCanvas3D.cpp:7491-7664 | yes: `state/split.ts`, `SplitAction.tsx` | M | none |
| Cut | Interactive plane cut | GLGizmosManager.cpp:240-260; GLCanvas3D.cpp cut tool | in work: TODO 686 | L | cut tool/selection UI |
| Variable layer height | Per-layer height popup | GLCanvas3D.cpp:7491-7664 | partly: `LayerHeightPopup.tsx`, `PlaterToolbar.tsx` | M | per-layer editing polish |
| Measure/assembly view toolbar | Measure/assembly toolbar buttons | GLCanvas3D.cpp:7730-7778 | yes: `MeasureTool.tsx`, `AssemblyTool.tsx` | M | none |
| Simplify | Mesh simplification panel | GLCanvas3D.cpp:7491-7664 | yes: `SimplifyPanel.tsx`, `SimplifyNotices.tsx` | M | none |
| Brim ears | Brim ear placement tool | GLCanvas3D.cpp:7491-7664 | yes: `brimEars/BrimEarsPanel.tsx` | M | none |
| Print plate / Send | Sends to printer / prints | GLCanvas3D.cpp:7491-7664 | yes: `state/printHost.ts` Moonraker and Pandar hosts; browser print/download fallback | L | none |
| Plate context actions | Delete/clone/lock/arrange plate | PartPlate.cpp; GLCanvas3D.cpp | partly: plate menu/row actions; no full native plate context menu | M | plate menu actions |
| Canvas overlay/selection rectangle | Selection and transform handles | GLCanvas3D.cpp:10150-10165 | yes: viewport selection/transform code | M | none |

## Gizmos and their windows

| Function | What it does | Source | State in Ares | Size | Missing core part |
|---|---|---|---|---|---|
| Move | Translate selection on axes | GLGizmosManager.cpp:243-260 | yes: `PlaterToolbar.tsx` Mode Move; viewport translation | M | none |
| Rotate | Rotate selection | GLGizmosManager.cpp:243-260 | yes: Mode Rotate | M | none |
| Scale | Scale selection | GLGizmosManager.cpp:243-260 | yes: Mode Scale | M | none |
| Lay on Face | Snap an object face to the bed | GLGizmosManager.cpp:243-260 | yes: Mode Lay on Face | M | none |
| Cut | Plane cut tool | GLGizmosManager.cpp:243-260 | in work: TODO 686 | L | cut face/selection core |
| Mesh Boolean | Union/difference/intersection of volumes | GLGizmosManager.cpp:248 | in work: TODO 734 | L | mesh boolean kernel/UI |
| Support Painting | Paint support enforcers/blockers | GLGizmosManager.cpp:243-260 | yes: `SupportPaintingPanel.tsx` | M | none |
| Seam painting | Paint seam positions | GLGizmosManager.cpp:243-260 | yes: `SeamPaintingPanel.tsx` | M | none |
| Paint-on fuzzy skin | Paint fuzzy skin areas | GLGizmosManager.cpp:243-260 | yes: `FuzzySkinPaintingPanel.tsx` | M | none |
| Color Painting | Paint per-triangle colors/materials | GLGizmosManager.cpp:243-260 | yes: `ColorPaintingPanel.tsx` | M | none |
| Texture displacement | Texture-driven displacement | GLGizmosManager.cpp:254 | no: toolbar entry is disabled | L | texture displacement core |
| Emboss | Text/SVG emboss | GLGizmosManager.cpp:255 | in work: TODO 728 | L | emboss job/font shaping |
| Measure | Measure distance/angle/thickness | GLGizmosManager.cpp:257 | partly: MeasureTool exists; assembly measurement window not full native surface | M | measurement polish |
| Assemble | Toolchanger/assembly placement | GLGizmosManager.cpp:243-260 | yes: `AssemblyTool.tsx` | M | none |
| Brim Ears | Place brim ears | GLGizmosManager.cpp:243-260 | yes: `brimEars/BrimEarsPanel.tsx` | M | none |

## Context menus (one row per source entry, source order)

`GUI_Factories.cpp` entries and the app component or `missing`; where the app
order differs it is called out in the last column. Source ranges:
`create_default_menu` :1708-1725, `create_extra_object_menu` :1761-1811,
`create_bbl_part_menu` :1884-1910, `create_plate_menu` :1974-2138,
`layer_menu` :2204-2210, `multi_selection_menu` :2212-2305,
`append_menu_items_instance_manipulation` :2310-2318.

| Menu / entry | Source | App component or missing |
|---|---|---|
| Object: Clone | :1764 | `ObjectMenu.tsx` Clone |
| Object: Instances > Add instance / Remove instance / Set number of instances / Fill bed with instances | :2310-2318 | `ObjectMenu.tsx` entries + `ObjectMenuFillBed.tsx`; order differs: app has Clone/Delete before instance entries |
| Object: Instances > Set as An Individual Object | :983-1003 | missing |
| Object: Center / Drop | :1777-1779 | `ObjectMenu.tsx` Center, `ObjectMenuDrop.tsx` Drop |
| Object: Transform > Mirror X/Y/Z, Scale to build volume | :1367-1389 | `ObjectMenu.tsx` Mirror items and Scale to build volume; no Transform submenu label |
| Object: Align/Distribute | :1783 | `ObjectMenuAlignDistribute.tsx` |
| Object: Modify > Split To Objects/To Parts | :1399-1404 | `ObjectMenuSplit.tsx`; no Modify submenu label |
| Object: Modify > Mesh boolean | :1412 | missing (TODO 734) |
| Object: Modify > Simplify / Smooth mesh / Fix Model | :1423-1429 | `SimplifyMenuItem.tsx`, `FixModelMenu.tsx`; Smooth mesh missing |
| Object: Delete | :1788 | `ObjectMenu.tsx` Delete |
| Object: Add Part/Negative Part/Modifier/Support Blocker/Support Enforcer / Height Range Modifier | :790-831 | `AddVolumeMenu.tsx`, `ObjectMenuHeightRange.tsx` |
| Object: Set filament / Printable / Auto Drop | :1800-1801, dynamic `append_menu_item_change_filament` | `FilamentAssignment.tsx`, `ObjectMenu.tsx` Printable/Auto Drop |
| Object: Paste Process Settings / Edit in Parameter Table | :1804-1806 | `ObjectMenuParameterTable.tsx`; Paste Process Settings missing |
| Object: More > Reload from disk, Replace 3D file, Replace all with 3D files | :1117-1134,1436-1453 | missing |
| Object: More > Export as one STL / STLs / one DRC / DRCs | :1075-1115,1450-1451 | `ObjectMenuStlExport.tsx` STL entries; DRC entries missing |
| Part: Center / Drop / Transform Mirror+Scale / Align/Distribute | :1888-1892 | `ObjectMenu.tsx` volume path lacks Center/Drop/Transform/Align for volume targets: missing |
| Part: Modify Split / Simplify / Smooth mesh / Fix Model | :1893,1393-1430 | `ObjectMenuSplit.tsx`/`SimplifyMenuItem.tsx`/`FixModelMenu.tsx` only for some targets; volume branch lacks split/fix/smooth: missing |
| Part: Edit Text | :1894,1583-1623 | missing (TODO 728) |
| Part: Delete | :1898 | missing for volume targets |
| Part: Change Type (Part/Negative/Modifier/Support Blocker/Support Enforcer/Precise Seam + Precise Seam Type) | :1901,901-980 | `ObjectMenuVolumes.tsx` Change Type; Precise Seam Type submenu missing |
| Part: Paste Process Settings / More > Reload, Replace 3D, Replace all | :1905-1909,1436-1453 | missing |
| Instance: Add instance / Remove instance / Set number / Fill bed / Set as An Individual Object | :2310-2318,983-1003 | `ObjectMenu.tsx` first four; Set as An Individual Object missing; order differs: app has Clone/Delete first |
| Plate: Select All / Select All Plates | :1978-1993 | `PlateMenu.tsx` |
| Plate: Delete All | :1995-2004 | `PlateMenu.tsx` |
| Plate: Arrange | :2006-2017 | missing on base; TODO 779 branch adds `arrange(plate)` |
| Plate: Auto Rotate | :2019-2030 | `PlateMenu.tsx` |
| Plate: Order By Name/Filament/Height/Size + All Plates | :2032-2050 | `OrderByMenu.tsx` |
| Plate: Modify Fix All / Fix All Plates | :2050-2068 | `PlateMenu.tsx` |
| Plate: Edit Plate Name | :2349 | `PlateMenu.tsx` |
| Plate: Lock / Unlock | :2350 | missing on base; TODO 779 branch adds `lockPlate` |
| Plate: Delete Plate | :2351 | missing on base; TODO 779 branch adds `deletePlate` |
| Plate: Add Primitive / Add Handy models / Add Models | :2072-2085 | `AddPrimitiveMenu.tsx`, `AddModelsItem.tsx`; Add Handy models missing |
| Plate: Reload All / Replace all with 3D files | :2087-2105 | missing |
| Layer range: Add Settings | :2204-2210 | missing as layer context menu; `LayerRanges.tsx` edits existing ranges |
| Several objects: Assemble | :1352-1357,2238 | `ObjectMenu.tsx` Assemble |
| Several objects: Center / Drop / Transform Scale / Align/Distribute | :2240-2246 | `ObjectMenu.tsx` Center/Drop/Align; Transform Scale missing for multi |
| Several objects: Fix Model / Delete / Change Filament / Printable / Auto Drop | :2247-2257 | `ObjectMenu.tsx` Fix/Printable/Auto Drop; Delete/Change Filament missing for multi |
| Several objects: Paste Process Settings | :2259 | missing |
| Several objects: More Reload / Replace all / Export STL/DRC | :2262,1436-1453 | `ObjectMenuStlExport.tsx` STL; Reload/Replace/DRC missing |
| Volume multi: Center/Drop/Transform/Alignt/Distribute/Modify | :2266-2278 | `ObjectMenu.tsx` partial; Transform/Modify/Split missing |
| Volume multi: Delete / Change Filament / Change Type / Precise Seam Type / Auto Drop / Paste Process / More | :2280-2293 | `ObjectMenuVolumes.tsx` Change Type; rest missing |
| Empty bed: Add Primitive > Load/Cube/Cylinder/Sphere/Cone/Disc/Torus/Text/SVG | :611-640,1710-1713 | `AddPrimitiveMenu.tsx` primitives; Load/Text/SVG missing |
| Empty bed: Add Handy models | :714-720,1715 | missing |
| Empty bed: Add Models | :1717-1719 | `AddModelsItem.tsx`; order differs: app has Add Primitive, Add Models (no Add Handy between) |
| Empty bed: Show Labels | :1723-1725 | missing |

## Object list and object table

| Function | What it does | Source | State in Ares | Size | Missing core part |
|---|---|---|---|---|---|
| Object list tree | Objects/parts/instances with visibility/settings | GUI_ObjectList.cpp | yes: `ObjectList.tsx` | M | none |
| Object table | Tabular object/part editing | GUI_ObjectTable.cpp | yes/partly: `shell/ObjectTableDialog.tsx`; columns differ from native table | M | column parity |
| Object list actions | Delete/clone/rename/settings/range actions | GUI_ObjectList.cpp | yes: `ObjectList.tsx`, `ObjectMenu.tsx` | M | none |
| Instance/repetition editing | Count, transforms, copy/paste | GUI_ObjectList.cpp; Plater.cpp | yes: `CopiesDialog.tsx`, `instanceEdits.ts` | M | none |
| Object visibility/lock/print flags | Per-object flags | GUI_ObjectList.cpp | yes: `ObjectList.tsx` | S | none |
| Object list color/filament tool | Assign filament/color to object | GUI_ObjectList.cpp | yes: `FilamentAssignment.tsx`, `FilamentCell.tsx` | S | none |

## Sidebar: printer, filament, process and boxes

| Function | What it does | Source | State in Ares | Size | Missing core part |
|---|---|---|---|---|---|
| Printer preset box | Select machine, add/edit/delete presets | Plater.cpp preset boxes | yes: `PrinterSection.tsx`, `PresetCombo.tsx` | M | none |
| Filament preset box | Select filament presets/slots | Plater.cpp | yes: `FilamentSection.tsx`, `FilamentMenu.tsx` | M | none |
| Process preset box | Select process and save/delete | Plater.cpp | yes: `ProcessSection.tsx`, `PresetCombo.tsx` | M | none |
| Printer settings dialog | Shared rules, pages, fields | Tab.cpp | yes: `SettingsDialog.tsx` (printer page rules included) | M | bed shape editor (TODO 720) |
| Filament settings dialog | Filament pages/rules | Tab.cpp; TabFilament | yes: `SettingsDialog.tsx` | M | none |
| Process settings dialog | Process pages/rules | Tab.cpp; TabPrint | yes: `ProcessSettings.tsx` | M | none |
| Preset Save As/Delete/Import names | Preset create/save/delete flows | Plater.cpp; PresetBundle.cpp | yes/partly: save/delete dialogs; compare/transfer partly | M | preset compare/transfer gaps |
| Unsaved preset changes | Transfer/discard/save prompt | Plater.cpp; `UnsavedChangesDialog` | partly: `UnsavedChangesDialog.tsx`; not every native branch | M | full transfer rules |
| Preset dependencies | Compatible printers/processes | PresetBundle.cpp | partly: dependency rows visible; editing limited | M | dependency editor actions |
| Plate filament map panel | Map/group filament assignment | Plater.cpp; FilamentGroup | yes: `FilamentMapPanel.tsx` | M | none |
| Colour picker | Pick filament/color | Plater.cpp | yes: `ColourPickerDialog.tsx` | S | none |
| Mixed filament dialog | Define mixed filament components | Plater.cpp; FilamentMixer | yes: `MixedFilamentDialog.tsx`, `MixedFilaments.tsx` | M | none |
| Flushing volumes | Per-slot flush volumes/colors | Plater.cpp; GCode/FlushVolumes | yes: `FlushingVolumesDialog.tsx` | M | none |
| Model/object info and notices | Object info, fix-model notices | Plater.cpp | yes: `ObjectInfoNotice.tsx`, `FixModelNotices.tsx` | S | none |
| Project drop/open dialog | Chooses how to open a project | Plater.cpp | yes: `ProjectDropDialog.tsx` | S | none |
| Step mesh dialog | STEP tessellation settings | Plater.cpp; STEP reader | yes: `StepMeshDialog.tsx` | S | none |
| Preferences rows | Every preference category | Preferences.cpp | partly: `PreferencesDialog.tsx`; see rows below | M | missing rows listed below |

## Preview and G-code viewer

| Function | What it does | Source | State in Ares | Size | Missing core part |
|---|---|---|---|---|---|
| Preview page and slices | Renders toolpaths/colors/layers | GCodeViewer.cpp | yes: `preview/PreviewPage.tsx`, viewport toolpaths | L | none |
| Layer slider | Moves through layers/ranges | IMSlider.cpp | yes: `preview/LayerSlider.tsx` | M | none |
| Moves slider | Steps through moves | IMSlider.cpp | yes: `preview/MovesSlider.tsx` | M | none |
| View types/color legends | Feature/type/speed/height legends | GCodeViewer.cpp | yes/partly: `Legend*.tsx`, `viewTypes.ts`; some native view types missing | M | extra legend modes |
| G-code window | Shows lines around current move | GCodeViewer.cpp; GCodeWindow | yes: `preview/GCodeWindow.tsx` | S | none |
| Tool position/path view | Shows nozzle position/path | GCodeViewer.cpp | yes: `preview/ToolPosition.tsx` | S | none |
| Actual speed profile | Speed profile chart | GCodeViewer.cpp | yes: `preview/ActualSpeedProfile.tsx` | M | none |
| All-plates stats | Per-plate time/weight table | GCodeViewer.cpp; Plater stats | yes: `preview/AllPlatesStats.tsx` | S | none |
| Layer tick dialogs/menu | Add/edit layer ticks | GCodeViewer.cpp; LayerTick | yes: `preview/LayerTickDialogs.tsx`, `LayerTickMenu.tsx` | S | none |
| Preview notifications/errors | Slice notifications/overlays | NotificationManager.cpp | yes: `notifications/*`, `NotificationHost.tsx` | M | some native notifications |
| Section view / clipping | Clipping plane view | GCodeViewer.cpp; GLGizmo | in work: TODO 723 | M | section view UI |

## Notifications, dialogs, cloud, print host and devices

| Function | What it does | Source | State in Ares | Size | Missing core part |
|---|---|---|---|---|---|
| Notification center | Logs/clears slice/device notifications | NotificationManager.cpp | yes: `notifications/center.ts`, `NotificationHost.tsx` | M | native notification parity gaps |
| Slice warning/error notices | Shows validation/slice errors and links | NotificationManager.cpp; Plater.cpp | yes: `NoticeDialog.tsx`, `liveValidation.tsx`, `warningLinks.ts` | M | none |
| Dialogs for object/part messages | Confirms destructive/partial actions | *Dialog.cpp | yes: `NoticeDialog.tsx`, `PartMessageDialog.tsx`, `SplitMessageDialog.tsx` | S | none |
| Primitive/add-volume/clone/copies | Creates primitives/volumes/copies | Plater.cpp; `*Dialog.cpp` | yes: `AddPrimitiveMenu.tsx`, `AddVolumeMenu.tsx`, `CloneDialog.tsx`, `CopiesDialog.tsx` | M | none |
| Project unsaved changes | Save/Discard/Cancel before replacing | Plater.cpp | yes: `UnsavedChangesDialog.tsx` | S | full transfer rules |
| Print host/cloud dialogs | Send/upload/manage cloud | PrintHostDialogs.cpp; CloudMenu | partly: `PrintHostDialogs.tsx`, `CloudMenu.tsx`; browser cannot upload to Octoprint/Klipper hosts | L | print-host/network transport |
| Preferences dialog | Every row of Preferences.cpp | Preferences.cpp:1695-2150 | partly: `PreferencesDialog.tsx` General/Project/Developer rows; camera/mouse/3Dconnexion/preview/developer subrows incomplete | M | preference row parity |
| Device page / monitor | Printer status, file list, job control | Plater.cpp monitor page | partly: `devices/DevicesPage.tsx`; no live device monitor controls | L | device API/network |
| Calibration page/menu | Flow/pressure advance/temperature/retraction calibration | MainFrame.cpp:1647; calib_dlg.cpp:144-384; Plater.cpp:21280 | no: calibration menu absent | L | calibration jobs/dialog |
| Shortcuts dialog and registry | Lists and edits shortcuts | Shortcuts.cpp; KBShortcutsDialog.cpp | yes/partly: `ShortcutsDialog.tsx`, `implemented.ts`; gap list tracked in `web-shortcuts.md` | M | remaining shortcut actions |
| Publish dialog | Publishes a minimal 3MF | PublishSettingsDialog.cpp | in work: TODO 738 | L | publish settings core/UI |
| Preset create/export dialogs | Create printer/filament preset, export bundle | PresetBundle.cpp; Tab.cpp | yes/partly: `SaveProcessDialog.tsx`, `SaveFilamentDialog.tsx`, `SavePresetFields.tsx`; bundle export TODO 746 | M | bundle export/compare |
| Rename/colour/plate name dialogs | Small text/colour inputs | Plater.cpp | yes: `RenameDialog.tsx`, `ColourPickerDialog.tsx`, `PlateNameDialog.tsx` | S | none |

## File types, drag-and-drop and start/window options

| Function | What it does | Source | State in Ares | Size | Missing core part |
|---|---|---|---|---|---|
| Open 3MF projects | Loads BBL/other/plain 3MF | OrcaSlicer.cpp; Model.cpp | yes: `state/loadFiles.ts` + `project/load` | L | none |
| Open STL/OBJ/AMF | Imports mesh models | Model.cpp; Format/*.cpp | yes: `modelFiles.ts` | M | AMF/OBJ edge cases |
| Open STEP | Imports STEP with tessellation options | Format/STEP.cpp | yes: `StepMeshDialog.tsx`; STEP reader in WASM | L | none |
| Open SVG | Converts SVG to mesh | Format/SVG.cpp | yes/partly: model import path; no full SVG dialog | M | SVG shape parity |
| Open DRC/OLTP | CAD/production formats | Format/*.cpp | partly: DRC read/export in core; no OLTP UI | L | OLTP reader/UI |
| Open ZIP model archive | Extracts/imports models | Plater.cpp | yes: `FileArchiveDialog.tsx` | S | none |
| Drag-and-drop files | Drops models/configs/projects | Plater.cpp drop target | yes: `dropEntries.ts`, `ProjectDropDialog.tsx` | S | none |
| Window title/menu/sidebar layout | Native window chrome/layout | MainFrame.cpp; View menu | not in a browser, because browser tab chrome replaces it; layout panels are web-owned | S | none |
| Recent files storage | Persists recent project list | MainFrame.cpp:3063 | yes: app local persistence | S | none |
| Start wizard/first-run | Setup wizard, printer selection, first-run config | GUI_App.cpp; Plater.cpp | yes/partly: `prepare/PreparePage.tsx`, `wizard/*`, first-run config | M | device/cloud pages |

## Preferences rows (`Preferences.cpp:1695-2150`, one row per `create_item_*`)

| Row | Source | State |
|---|---|---|
| Language combobox | :1697 | missing |
| Units combobox | :1701 | present `PreferencesDialog.tsx` Units |
| Default page combobox | :1705 | missing |
| Enable dark Mode | :1709 | present |
| Allow only one instance | :1713 | not in a browser, because one tab is one instance |
| Show splash screen | :1717 | missing |
| Window buttons on left | :1721 | missing |
| Render on discrete GPU | :1725 | not in a browser, because the browser owns GPU selection |
| Downloads folder | :1730 | missing |
| Load behavior | :1737 | present |
| Auto backup | :1740 | missing |
| Maximum recent files | :1743 | missing |
| Add STL/STEP to recent files | :1747 | missing |
| Don't warn modified G-code | :1750 | missing |
| Show options when importing STEP file | :1753 | present |
| STEP linear deflection | :1757 | present |
| STEP angle deflection | :1760 | present |
| STEP Split into multiple objects | :1763 | present |
| Draco quality level | :1766 | missing |
| Store full source file paths | :1775 | missing |
| Remember printer configuration | :1784 | present |
| Group user filament presets | :1787 | present |
| Optimize filaments area height | :1790 | missing |
| Show shared profiles notification | :1794 | missing |
| Multi device management | :1800 | missing |
| Speed Dial from keyboard | :1803 | missing |
| Speed Dial recent count | :1806 | missing |
| CAD feature | :1815 | missing |
| Pop up filament grouping dialog | :1827 | missing |
| Plugin pages visible count | :1834 | missing |
| Auto flush after changing | :1859 | present |
| Auto arrange plate after cloning | :1862 | present |
| Show options when adding primitive | :1865 | missing |
| Auto reslice | :1870 | missing |
| Remove mixed temperature restriction | :1875 | present |
| Remember last print action | :1878 | missing |
| Camera style | :1885 | present |
| Zoom to mouse position | :1891 | present |
| Use free camera | :1894 | present |
| Reverse mouse zoom | :1897 | present |
| Draw mate connectors as a face | :1900 | missing |
| Auto-close sketch loops | :1909 | missing |
| Left/Middle/Right mouse drag | :1920-1924 | missing (camera navigation only) |
| Keyboard shortcuts button | :1930 | present (`ShortcutsDialog.tsx`) |
| Clear unsaved projects choice | :1937 | missing |
| Clear unsaved presets choice | :1942 | missing |
| Clear synchronizing printer preset choice | :1947 | missing |
| Smooth normals | :1966 | missing |
| Realistic view: Phong, preview, SSAO, shadows, gloss | :1977-2004 | missing |
| Anti-aliasing / FXAA | :2025-2038 | missing |
| FPS cap / scene cache / skip identical frames / FPS overlay / render timings | :2050-2080 | missing |
| 3D scene benchmark | :2088 | missing |
| G-code Preview: default view type, dim lower layers, brightness, translucent filaments, G-code window | :2100-2140 | present |

## Missing-function lists

### Ten most useful missing things (best first)

1. Calibration menu and dialog (flow, pressure advance, temperature/retraction) — `MainFrame.cpp:1647`, `calib_dlg.cpp:144-384`.
2. Publish 3MF workflow — in work: TODO 738 (`PublishSettingsDialog.cpp`).
3. Mesh Boolean — in work: TODO 734 (`GLGizmosManager.cpp:248`).
4. Emboss text/SVG — in work: TODO 728 (`GLGizmosManager.cpp:255`).
5. Device monitor and print-host Send — `Plater.cpp` monitor page; `PrintHostDialogs.cpp`.
6. Cut tool completion — in work: TODO 686 (`GLGizmosManager.cpp:243-260`).
7. Texture displacement gizmo — `GLGizmosManager.cpp:254`.
8. Full object/part context-menu actions (Reload/Replace, Set as An Individual Object, DRC export) — `GUI_Factories.cpp:983-1003,1117-1134,1436-1453`.
9. Full Preferences rows (language, 3Dconnexion, preview/network) — `Preferences.cpp:1695-2150`.
10. Preset bundle export — in work: TODO 746 (`MainFrame.cpp:3177`).

### Small missing items (S/M/L)

- S — Object menu `Instances > Set as An Individual Object` (`GUI_Factories.cpp:983-1003`): missing core/UI split-instance action.
- S — Object/Part `More > Reload from disk`, `Replace 3D file`, `Replace all with 3D files` (`:1117-1134`): missing file-replacement actions.
- S — Object/Part/Plate `More > Export as DRC/DRCs` (`:1096-1115`): missing DRC context export entries.
- S — Object/Part `Smooth mesh` (`:1425`): missing context entry.
- S — Part/Instance/Volume `Paste Process Settings`, `Delete` for volume targets (`:1804,1898,2280`): missing menu wiring.
- S — Plate `Arrange`, `Lock`, `Delete Plate` (`:2006-2017,2350-2351`): TODO 779 branch adds them; missing on base.
- S — Plate `Add Handy models`, `Reload All`, `Replace all with 3D files` (`:2072-2105`): missing.
- S — Empty bed `Show Labels` and `Add Handy models` (`:1715,1723`): missing.
- S — Preferences rows: Language, Default page, Show splash, Window buttons, Auto backup, recent-files rows, Draco, full source paths, Speed Dial, CAD feature, plugin pages, auto reslice, remember print action, 3D mouse, realistic view/anti-aliasing/FPS rows, clear-choice buttons (`Preferences.cpp:1697-2088`): missing; browser-owned rows are marked no-meaning in the table.
- M — Context `Modify > Mesh boolean` (`:1412`): TODO 734.
- M — Context `Edit Text` (`:1894,1583`): TODO 728.
- M — `Set as An Individual Object` needs core instance split; context `Paste Process Settings` needs process-clipboard wiring.
- L — Calibration, Publish, Device monitor/print-host transport, preset bundle export (see top-10 list).

### Entries that promise more than they do

- `Export Preset Bundle...`, `Sync Presets`, `Preset Bundle` appear disabled/promise cloud bundle work (`FileMenu.tsx:176-182`).
- `Texture displacement`, `Mesh Boolean`, `Emboss` appear in the gizmo bar but are disabled or partial until their TODOs land (`PlaterToolbar.tsx`).
- Measure/assembly and object context menus expose basic controls while native menus have more entries (`MeasureTool.tsx`, `ObjectMenu.tsx`).
- Preferences tabs show rows as controls while several 2.5.5 rows are still absent (`PreferencesDialog.tsx`; see per-row table).
