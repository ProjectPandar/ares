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
| Export toolpaths as OBJ | Exports viewer toolpaths | MainFrame.cpp:3172 | no: FileMenu entry has no action yet | M | toolpath OBJ writer |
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
| Print plate / Send | Sends to printer / prints | GLCanvas3D.cpp:7491-7664 | partly: browser print/download; no direct print-host upload | L | print host API |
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

## Context menus

| Function | What it does | Source | State in Ares | Size | Missing core part |
|---|---|---|---|---|---|
| Object context menu | Object actions (clone/delete/orient/settings) | GUI_Factories.cpp object menu | partly: `ObjectMenu.tsx`, `viewport` menu; no complete native set | M | missing menu commands |
| Part/volume context menu | Part add/delete/modify/settings | GUI_Factories.cpp part menu | partly: `ObjectMenuVolumes.tsx`, `AddVolumeMenu.tsx` | M | volume editing commands |
| Instance context menu | Instance count/transform actions | GUI_Factories.cpp instance menu | partly: `CopiesDialog.tsx`, instance edits | S | instance menu completeness |
| Plate context menu | Plate lock/arrange/delete | GUI_Factories.cpp plate menu | partly: `PlateMenu.tsx` | S | native menu alignment |
| Layer/height-range context menu | Layer range and height actions | GUI_Factories.cpp layer menu | yes/partly: `LayerRanges.tsx`, `ObjectLayersPanel.tsx` | M | native range operations |
| Several-objects context menu | Group transforms/arrange | GUI_Factories.cpp multi-object menu | partly: selection menu/arrange actions | M | multi-selection commands |
| Empty-bed context menu | Add model/plate actions | GUI_Factories.cpp background menu | partly: add menu/context menu | S | complete entries |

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
