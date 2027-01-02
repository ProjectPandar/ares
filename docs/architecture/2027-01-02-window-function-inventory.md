# OrcaSlicer 2.5.5 window-function inventory (second edition)

Supersedes the first inventory (`2026-12-31-window-function-inventory.md`, TODO 773). Source: upstream OrcaSlicer v2.5.5 (`3c88cf761ea11187b6b7fb48b2e0dd85ddf8a49a`). Rows cover functions a user can reach in the 2.5.5 GUI; menus and submenus come from `MainFrame.cpp`, context menus from `GUI_Factories.cpp`, tools from `GLCanvas3D.cpp` and `Gizmos/`, and every dialog file under `src/slic3r/GUI/*Dialog*`; preferences rows, notification types (including BBL/Orca variants) and all `Shortcuts.cpp` registry rows are included. No product code changes accompany this table.

State is verified in code, not in earlier documents: `live 0.1.124` = present in `origin/coord/release-0.1.124`; `in 0.1.125` = present in `origin/coord/release-0.1.125`; `in 10f` = present in `origin/w8/batch10f-assemble-0101`; `in 10e` = present in `origin/w36/batch10e-assemble-0101`. A state lists every checked tree that contains the function. `on branch X` means absent from all four trees and present in the current remote branch named; `missing` means no evidence found in the four trees or active branches; `not reachable in 2.5.5` means the upstream type or option exists only as an unused enumerator/template or an obsolete key with no call site that can show it. Evidence is a page/probe file relative to `web/app/src/` unless prefixed `branch:` or `crates/`; for a missing row a page path names the page where the original row is absent or disabled, and `—` means no page/spec exists. Branch heads were read on 2027-01-02; some branches carry earlier work of another TODO in the same tree (for example publish UI on `w41/todo812-gradient-swatches-0101b`, dependencies on `w41/todo816-dependencies-0101`).

## Missing at the top, in order of normal-user need

At most 40 rows; trivial rows are grouped. Each line gives size (S/M/L) and the active branches whose trees currently modify the same files (or the nearest matching files).

1. **Object/Part/Plate context: Reload from disk, Reload All, Replace all with 3D files** — size **S**; branches: `w24/todo815-menu-structure-0101` (FileMenu, EditMenu, ObjectMenu*, PlateMenu, DefaultMenu; disabled rows); `w37/todo823-coloured-import-0101` (state/loadFiles.ts); `w41/todo812-gradient-swatches-0101b` (FileMenu, exports, modelImport).
2. **View: Use Perspective View / Use Orthogonal View / Auto Perspective (and canvas menu Perspective)** — size **M**; branches: `w41/todo830-realistic-s1-0101` (viewport, CanvasToolbar, viewMenuState); `w29/todo793-plate-modes-1231` (MainMenu, Viewport); `w40/todo686-cut-view-0101` (Viewport); `w39/todo755-assembly-view-1230` (Viewport, CanvasToolbar).
3. **Settings: Search in preset (per-preset filter)** — size **M**; branches: `w35/todo798-preset-diff-windows-1231` (ProcessSettings, SettingsPages); `w24/todo815-menu-structure-0101` (ProcessSection, ProcessSettings); `w31/todo658-slice6-input-shaping-0102` (SettingsDialog, SettingsPages); `w41/todo816-dependencies-0101` (SettingsDialog, SettingsPages).
4. **Plate settings: per-plate Bed type and per-plate Print sequence** — size **S**; branches: `w29/todo793-plate-modes-1231` (plates, SettingsPages); `w39/todo755-assembly-view-1230` (state/plates); `w38/todo848-plate-states-page-0102` (plateSliceState, TopBar); `w24/todo815-menu-structure-0101` (PlateMenu).
5. **Filament list: Decompose Color / ColorDecomposeDialog** — size **M**; branches: `w37/todo823-coloured-import-0101` (core filament_mixer/decompose.rs, TextureImport*); `w41/todo812-gradient-swatches-0101b` (MixedFilamentDialog, MixedFilaments, filamentColours).
6. **FilamentPickerDialog (Bambu official colour library)** — size **M**; branches: `w41/todo812-gradient-swatches-0101b` (MixedFilamentDialog, filamentColours); `w29/todo793-plate-modes-1231` (ImexFilamentPicker); `w37/todo823-coloured-import-0101` (TextureImport).
7. **Preferences small rows: Language; Default page; Show splash screen; Store full source file paths; Optimize filaments area height; Pop up filament grouping dialog; Draw mate connectors as face; Auto-close sketch loops; CAD feature** — size **S**; branches: `w41/todo830-realistic-s1-0101` (PreferencesDialog, preferences); `w42/todo782-auto-backup-1231` (PreferencesDialog, preferences); `w41/todo818-speed-dial-code-0101` (persistence, settings catalog).
8. **3D scene benchmark + graphics preference rows: MSAA Multiplier, FPS cap, Reuse 3D scene while idle, Skip unchanged frames, Show FPS overlay, Show render timings, 3D scene benchmark button** — size **M**; branches: `w41/todo830-realistic-s1-0101` (PreferencesDialog, viewport sharedGl/postProcess/Viewport); `w42/todo782-auto-backup-1231` (PreferencesDialog, Shell); `w24/todo815-menu-structure-0101` (menus).
9. **Help: Troubleshoot Center (TroubleshootDialog and SendSystemInfoDialog)** — size **M**; branches: `w29/todo793-plate-modes-1231` (TopBar, MainMenu, Shell); `w42/todo782-auto-backup-1231` (TopBar, Shell); `w41/todo812-gradient-swatches-0101b` (Shell, StatusBar).
10. **Help: Migrate Filament Presets** — size **S**; branches: `w41/todo816-dependencies-0101` (filamentPresetActions); `w35/todo798-preset-diff-windows-1231` (presets, presetSwitch); `w41/todo812-gradient-swatches-0101b` (presetCatalog, presetPersistence).
11. **WipeTowerDialog: Ramming / Wiping parameters dialog** — size **M**; branches: `w35/todo798-preset-diff-windows-1231` (FilamentSection, FilamentDialog); `w41/todo812-gradient-swatches-0101b` (PurgeModeButton, MixedFilamentDialog, filamentColours); `w29/todo793-plate-modes-1231` (SettingsDialog, SettingsPages).
12. **Object Transform: Convert from/to Inches / Meters** — size **S**; branches: `w24/todo815-menu-structure-0101` (ObjectMenu*, manipulation rows); `w39/todo755-assembly-view-1230` (GroupManipulation, ManipulationFields, ObjectManipulation).
13. **Empty bed context: Show Labels** — size **S**; branches: `w24/todo815-menu-structure-0101` (DefaultMenu, Add*Menu); `w41/todo830-realistic-s1-0101` (viewport labels, ViewportView, viewMenuState); `w29/todo793-plate-modes-1231` (MainMenu, Viewport).
14. **Layer range context: Add Settings** — size **S**; branches: none active (sidebar/LayerRanges.tsx and ObjectLayersPanel.tsx were last touched by merged height-range work; no current branch modifies them).
15. **Assemble view context: Hide / Show** — size **S**; branches: `w39/todo755-assembly-view-1230` (Assembly control/PlaterToolbar/Viewport, ObjectList).
16. **Notifications not emitted: EmptyColorChangeCode, MmSegmentationExceededExtrudersLimit, ExportOngoing, ArrangeOngoing, BBLPreviewOnlyMode, BBLUserPresetExceedLimit, BBLSliceLimitError** — size **S/M**; branches: `w41/todo812-gradient-swatches-0101b` (notifications/liveValidation); `w42/todo782-auto-backup-1231` (notifications/*); `w29/todo793-plate-modes-1231` (state/imexWarnings); `w38/todo848-plate-states-page-0102` (state/sliceCheck, sliceRules).
17. **Missing keyboard shortcuts: New Project; Reload from disk; Painting Height Range; Show all collision volumes; Show raw G-code; Collapse/Expand sidebar; Go to Home/Design/Prepare/Preview/Project/Calibration tabs; Switch next/previous tab** — size **S**; branches: `w39/todo755-assembly-view-1230` (shortcuts filamentDigits/shortcutActions/implemented); `w41/todo818-speed-dial-code-0101` (shortcuts/*, TopBar); `w33/todo776-page-0101` (shortcuts/*, PlaterToolbar); `w41/todo812-gradient-swatches-0101b` (shortcuts/*).
18. **View: Show all collision volumes (and its shortcut)** — size **S**; branches: `w41/todo830-realistic-s1-0101` (viewport/CanvasToolbar/viewMenuState); `w29/todo793-plate-modes-1231` (MainMenu, Viewport); `w39/todo755-assembly-view-1230` (Viewport, CanvasToolbar).
19. **View: Reset Window Layout** — size **S**; branches: `w24/todo815-menu-structure-0101` (FileMenu, Shell, MenuRows); `w29/todo793-plate-modes-1231` (MainMenu, Shell); `w41/todo812-gradient-swatches-0101b` (Shell, StatusBar).
20. **Canvas view menu: Show raw G-code (belt only)** — size **S**; branches: `w29/todo793-plate-modes-1231` (MainMenu, TopBar, viewport); `w40/todo686-cut-view-0101` (Viewport, cut state); `w45/todo799-legend-state-1231` (PreviewPage).
21. **Canvas interaction: 1-16 number keys change object color** — size **S**; branches: `w39/todo755-assembly-view-1230` (shortcuts/filamentDigits, shortcutActions); `w41/todo818-speed-dial-code-0101` (shortcutActions); `w33/todo776-page-0101` (shortcutActions).
22. **Preferences: Open the Speed Dial from the keyboard; Speed Dial recent actions** — size **S**; branches: `w41/todo818-speed-dial-code-0101` (speedDial/config.ts, speedDial/SpeedDial.tsx; config exists, Preferences rows absent); `w41/todo830-realistic-s1-0101` (PreferencesDialog); `w42/todo782-auto-backup-1231` (PreferencesDialog).

## Exclusions (listed once, with reason)

- **Printer connection and live device pages:** `BonjourDialog`, `CrealityDiscoveryDialog`, `DeviceErrorDialog`, `PhysicalPrinterDialog`, `RecenterDialog`, `SafetyOptionsDialog`, `ThermalPreconditioningDialog`, `PartSkipDialog`, `CaliHistoryDialog`, `NetworkTestDialog`, the Device route/device monitor, and the legacy print-host upload queue (shortcut and `PrintHostUpload` notification). These require a live printer/host connection; the browser has no native device transport. `PrintHostDialogs` itself is kept in the table because Ares implements the browser Send dialog and print options.
- **AMS device pages:** `SyncAmsInfoDialog`, AMS mapping/slot management popups, and AMS device controls; live AMS transport is a printer-connection feature and is not ported.
- **Cloud login and cloud profile sync:** `OAuthDialog`, `PrinterCloudAuthDialog`, `WebUserLoginDialog`, `WebViewDialog`, `BindDialog` (ping-code account bind), File/Top menu `Sync Presets`, `PresetBundleDialog` / File `Preset Bundle`, the Online preferences tab (Login region, Stealth mode, Hide login side panel, Network test, Enable Bambu Cloud, Check for stable updates, Auto sync user presets, Filament sync mode, Update built-in presets, encrypted token storage), cloud notification types (`OrcaSharedProfilesAvailable`, `OrcaCloudAPIError`, `OrcaSyncConflict`), and the shared-profiles notification preference. These need an Orca/Bambu cloud account.
- **Model mall:** `Upload Models` and `Download Models` publish-menu entries, mall web links, and `DownloadProgressDialog` (plugin/network/model downloads). Model-mall pages are a hosted service rather than a local window function.
- **Plugins:** `Plugins` menu, `NetworkPluginDialog`, `PluginPickerDialog`, `PluginProgressDialog`, `PluginsConfigDialog`, `PluginsDialog`, `WebDialog` (plugin web host), `TerminalDialog` (plugin terminal), plugin notification types (`BBLPluginInstallHint`, `BBLPluginUpdateAvailable`, `OrcaLocalPluginMissingError`, `OrcaCloudPluginMissingError`, `OrcaPluginInactiveError`, `OrcaPluginCapabilityUnavailableError`), Preferences `Visible plugin pages`, and plugin configuration sections inside settings pages. Plugin hosting is an explicit exclusion.
- **Update check:** Help `Check for Updates`, `UpdateDialogs`, `PrivacyUpdateDialog`, update notifications (`NewAppAvailable`, `NewAlphaAvailable`, `NewBetaAvailable`, `PresetUpdateAvailable`, `PresetUpdateFinished`, `BBLPrinterConfigUpdateAvailable`), and Online update preferences. Native self-update does not apply to the browser app.
- **Things that make no sense in a browser / native-only:** File `Quit` and Application shortcut `Quit` (tab close), `Show Configuration Folder` (no local config directory), Preference `Allow only one instance`, `Render on the discrete GPU`, `Use window buttons on left`, `Downloads folder`, `DesktopIntegrationDialog` and its four notifications (desktop file integration), 3Dconnexion preferences/shortcut and `Mouse3dDisconnected`, `AuxiliaryDialog` (no call site in 2.5.5), and SLA-only pages/dialogs (`QuitSLAManualMode`; the browser catalogue has no SLA printer profile).

## Inventory table

| Function | Upstream file:line | State | Evidence |
|---|---|---|---|
| Main menu: File > New Window (opens a new browser tab) | MainFrame.cpp:3041 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/FileMenu.tsx |
| Main menu: File > New Project | MainFrame.cpp:3046 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/FileMenu.tsx |
| Main menu: File > Open Project… | MainFrame.cpp:3052-3056 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/FileMenu.tsx |
| Main menu: File > Recent files | MainFrame.cpp:3063 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/FileMenu.tsx |
| Main menu: File > Save Project | MainFrame.cpp:3083-3087 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/FileMenu.tsx |
| Main menu: File > Save Project as… | MainFrame.cpp:3093-3097 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/FileMenu.tsx |
| Main menu: File > Publish 3MF (TODO 738) | MainFrame.cpp:3107-3111 | on branch w41/todo812-gradient-swatches-0101b | branch: web/app/src/shell/FileMenu.tsx; web/app/src/shell/PublishDialog.tsx |
| Main menu: File > Import > Import 3MF/STL/STEP/SVG/OBJ/AMF | MainFrame.cpp:3122-3128 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/FileMenu.tsx; web/app/src/state/modelFiles.ts |
| Main menu: File > Import > Import ZIP Archive… | MainFrame.cpp:3132 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/FileArchiveDialog.tsx |
| Main menu: File > Import > Import Configs… | MainFrame.cpp:3135 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/FileMenu.tsx |
| Main menu: File > Export > Export all objects as one STL… | MainFrame.cpp:3144 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/FileMenu.tsx |
| Main menu: File > Export > Export all objects as STLs… | MainFrame.cpp:3147 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/FileMenu.tsx |
| Main menu: File > Export > Export all objects as one DRC… | MainFrame.cpp:3150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/FileMenu.tsx |
| Main menu: File > Export > Export all objects as DRCs… | MainFrame.cpp:3153 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/FileMenu.tsx |
| Main menu: File > Export > Export Generic 3MF… | MainFrame.cpp:3156 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/FileMenu.tsx |
| Main menu: File > Export > Export plate sliced file… | MainFrame.cpp:3160 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/FileMenu.tsx |
| Main menu: File > Export > Export all plate sliced file… | MainFrame.cpp:3164 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/FileMenu.tsx |
| Main menu: File > Export > Export G-code… | MainFrame.cpp:3168 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/FileMenu.tsx |
| Main menu: File > Export > Export toolpaths as OBJ… | MainFrame.cpp:3172 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/FileMenu.tsx |
| Main menu: File > Export > Export Preset Bundle… | MainFrame.cpp:3176-3182 | in 0.1.125, in 10f, in 10e | web/app/src/shell/ExportPresetBundleDialog.tsx (0.1.124: disabled entry only) |
| Main menu: File > Open Speed Dial / Help > Open Speed Dial | MainFrame.cpp:3644,3751 | on branch w41/todo818-speed-dial-code-0101 | branch: web/app/src/shell/TopBar.tsx (Help entry) |
| Main menu: Edit > Undo | MainFrame.cpp:3213 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/EditMenu.tsx |
| Main menu: Edit > Redo | MainFrame.cpp:3225 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/EditMenu.tsx |
| Main menu: Edit > Cut | MainFrame.cpp:3238 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/EditMenu.tsx |
| Main menu: Edit > Copy | MainFrame.cpp:3242 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/EditMenu.tsx |
| Main menu: Edit > Paste | MainFrame.cpp:3246 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/EditMenu.tsx |
| Main menu: Edit > Delete Selected | MainFrame.cpp:3250 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/EditMenu.tsx |
| Main menu: Edit > Delete All | MainFrame.cpp:3254 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/EditMenu.tsx |
| Main menu: Edit > Clone Selected | MainFrame.cpp:3259 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/EditMenu.tsx |
| Main menu: Edit > Duplicate Current Plate | MainFrame.cpp:3265 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/EditMenu.tsx |
| Main menu: Edit > Select All | MainFrame.cpp:3392 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/EditMenu.tsx |
| Main menu: Edit > Deselect All | MainFrame.cpp:3404 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/EditMenu.tsx |
| Main menu: View > Default View | MainFrame.cpp:3008 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/viewport/camera.ts; web/app/src/shortcuts/shortcutActions.ts |
| Main menu: View > Top | MainFrame.cpp:3015 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/viewport/camera.ts; web/app/src/shortcuts/shortcutActions.ts |
| Main menu: View > Bottom | MainFrame.cpp:3018 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/viewport/camera.ts; web/app/src/shortcuts/shortcutActions.ts |
| Main menu: View > Front | MainFrame.cpp:3020 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/viewport/camera.ts; web/app/src/shortcuts/shortcutActions.ts |
| Main menu: View > Rear | MainFrame.cpp:3022 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/viewport/camera.ts; web/app/src/shortcuts/shortcutActions.ts |
| Main menu: View > Left | MainFrame.cpp:3024 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/viewport/camera.ts; web/app/src/shortcuts/shortcutActions.ts |
| Main menu: View > Right | MainFrame.cpp:3026 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/viewport/camera.ts; web/app/src/shortcuts/shortcutActions.ts |
| Main menu: View > Use Perspective View | MainFrame.cpp:3449 | missing | — (camera is always perspective) |
| Main menu: View > Use Orthogonal View | MainFrame.cpp:3455 | missing | — (camera is always perspective) |
| Main menu: View > Auto Perspective | MainFrame.cpp:3466 | missing | — |
| Main menu: View > Show G-code Window | MainFrame.cpp:3475 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/preview/GCodeWindow.tsx; web/app/src/shell/PreferencesDialog.tsx |
| Main menu: View > Show 3D Navigator | MainFrame.cpp:3484 | in 0.1.125, in 10f, in 10e | web/app/src/viewport/CanvasToolbar.tsx |
| Main menu: View > Show Gridlines | MainFrame.cpp:3493 | in 0.1.125, in 10f, in 10e | web/app/src/viewport/CanvasToolbar.tsx |
| Main menu: View > Show IDEX/IQEX Toolhead | MainFrame.cpp:3506 | on branch w29/todo793-plate-modes-1231 | branch: web/app/src/shell/MainMenu.tsx; web/app/src/viewport/imexMarkers.ts |
| Main menu: View > Reset Window Layout | MainFrame.cpp:3525 | missing | — |
| Main menu: View > Show Labels | MainFrame.cpp:3550 | in 10e | web/app/src/viewport/CanvasToolbar.tsx |
| Main menu: View > Show all collision volumes | MainFrame.cpp:3555 | missing | — (shortcut table entry only) |
| Main menu: View > Show Overhang | MainFrame.cpp:3563 | in 10e | web/app/src/viewport/CanvasToolbar.tsx |
| Main menu: View > Show Selected Outline (beta) | MainFrame.cpp:3570 | in 10e | web/app/src/viewport/CanvasToolbar.tsx |
| Main menu: View > Show Wireframe | MainFrame.cpp:3580 | in 10e | web/app/src/viewport/CanvasToolbar.tsx |
| Main menu: Canvas view menu > 3D Navigator | GLCanvas3D.cpp:11323 | in 0.1.125, in 10f, in 10e | web/app/src/viewport/CanvasToolbar.tsx |
| Main menu: Canvas view menu > Zoom button | GLCanvas3D.cpp:11331 | in 0.1.125, in 10f, in 10e | web/app/src/viewport/CanvasToolbar.tsx |
| Main menu: Canvas view menu > Overhangs | GLCanvas3D.cpp:11343 | in 10e | web/app/src/viewport/CanvasToolbar.tsx |
| Main menu: Canvas view menu > Outline | GLCanvas3D.cpp:11349 | in 10e | web/app/src/viewport/CanvasToolbar.tsx |
| Main menu: Canvas view menu > Wireframe | GLCanvas3D.cpp:11355 | in 10e | web/app/src/viewport/CanvasToolbar.tsx |
| Main menu: Canvas view menu > X-Ray | GLCanvas3D.cpp:11361 | in 10e | web/app/src/viewport/CanvasToolbar.tsx |
| Main menu: Canvas view menu > Axes | GLCanvas3D.cpp:11392 | in 0.1.125, in 10f, in 10e | web/app/src/viewport/CanvasToolbar.tsx |
| Main menu: Canvas view menu > Gridlines | GLCanvas3D.cpp:11398 | in 0.1.125, in 10f, in 10e | web/app/src/viewport/CanvasToolbar.tsx |
| Main menu: Canvas view menu > Focus mode | GLCanvas3D.cpp:11404 | in 0.1.125, in 10f, in 10e | web/app/src/viewport/CanvasToolbar.tsx |
| Main menu: Canvas view menu > Labels | GLCanvas3D.cpp:11417 | in 10e | web/app/src/viewport/CanvasToolbar.tsx |
| Main menu: Canvas view menu > Center of mass | GLCanvas3D.cpp:11423 | in 0.1.125, in 10f, in 10e | web/app/src/viewport/CanvasToolbar.tsx |
| Main menu: Canvas view menu > Realistic View | GLCanvas3D.cpp:11373 | on branch w41/todo830-realistic-s1-0101 | branch: web/app/src/viewport/CanvasToolbar.tsx; web/app/src/viewport/viewMenuState.ts |
| Main menu: Canvas view menu > Perspective | GLCanvas3D.cpp:11379 | missing | web/app/src/viewport/CanvasToolbar.tsx |
| Main menu: Canvas view menu > Show raw G-code (belt only) | GLCanvas3D.cpp:11430 | missing | web/app/src/viewport/CanvasToolbar.tsx |
| Main menu: Calibration > Temperature | MainFrame.cpp:3695 | in 0.1.125, in 10f, in 10e | web/app/src/shell/CalibrationMenu.tsx; web/app/src/shell/TemperatureCalibrationDialog.tsx |
| Main menu: Calibration > Max flowrate | MainFrame.cpp:3700 | on branch w31/todo658-slice6-input-shaping-0102 | branch: web/app/src/shell/CalibrationMenu.tsx; shell/MaxFlowCalibrationDialog.tsx |
| Main menu: Calibration > Pressure advance | MainFrame.cpp:3705 | in 0.1.125, in 10f, in 10e | web/app/src/shell/CalibrationMenu.tsx; web/app/src/shell/PressureAdvanceCalibrationDialog.tsx |
| Main menu: Calibration > Flow ratio | MainFrame.cpp:3710 | in 10e | web/app/src/shell/CalibrationMenu.tsx; web/app/src/shell/FlowRateCalibrationDialog.tsx |
| Main menu: Calibration > Retraction | MainFrame.cpp:3715 | on branch w31/todo658-slice6-input-shaping-0102 | branch: web/app/src/shell/CalibrationMenu.tsx; shell/RetractionCalibrationDialog.tsx |
| Main menu: Calibration > Cornering | MainFrame.cpp:3720 | on branch w31/todo658-slice6-input-shaping-0102 | branch: web/app/src/shell/CalibrationMenu.tsx; shell/CorneringCalibrationDialog.tsx |
| Main menu: Calibration > Input Shaping > Input Shaping Frequency | MainFrame.cpp:3726 | on branch w31/todo658-slice6-input-shaping-0102 | branch: web/app/src/shell/CalibrationMenu.tsx; shell/InputShapingCalibrationDialog.tsx |
| Main menu: Calibration > Input Shaping > Input Shaping Damping/zeta | MainFrame.cpp:3731 | on branch w31/todo658-slice6-input-shaping-0102 | branch: web/app/src/shell/CalibrationMenu.tsx; shell/InputShapingCalibrationDialog.tsx |
| Main menu: Calibration > VFA | MainFrame.cpp:3739 | on branch w31/todo658-slice6-input-shaping-0102 | branch: web/app/src/shell/CalibrationMenu.tsx; shell/VfaCalibrationDialog.tsx |
| Main menu: Calibration > Calibration Guide | MainFrame.cpp:3744 | in 0.1.125, in 10f, in 10e | web/app/src/shell/CalibrationMenu.tsx |
| Main menu: Help > Keyboard Shortcuts | MainFrame.cpp:2915 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/ShortcutsDialog.tsx |
| Main menu: Help > Setup Wizard | MainFrame.cpp:2918 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/wizard/SetupWizard.tsx |
| Main menu: Help > Migrate Filament Presets | MainFrame.cpp:2926 | missing | — |
| Main menu: Help > Troubleshoot Center | MainFrame.cpp:2933 | missing | — |
| Main menu: Help > Benchmark 3D Scene | MainFrame.cpp:2942 | missing | — |
| Main menu: Help > Show Tip of the Day | MainFrame.cpp:2947 | in 10f | web/app/src/shell/DailyTipsWindow.tsx (10f branch of work) |
| Main menu: Help > About | MainFrame.cpp:2968 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/AboutDialog.tsx |
| Main menu: Top menu > Preferences | MainFrame.cpp:3614-3633 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/PreferencesDialog.tsx |
| Main menu: Top bar > Prepare / Preview tabs | MainFrame.cpp:2400-2500 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/TopBar.tsx; web/app/src/router.tsx |
| Main menu: Top bar > Slice plate / Slice all | MainFrame.cpp:2327,2467-2484 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/TopBar.tsx |
| Main menu: Top bar > Print plate / Send to printer / output action menu | MainFrame.cpp:2329,2516 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/TopBar.tsx; web/app/src/shell/SplitAction.tsx; web/app/src/shell/PrintHostDialogs.tsx |
| Main menu: Top bar > Export plate sliced / Export all / Export G-code output actions | MainFrame.cpp:2400-2500 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/TopBar.tsx |
| Toolbar & gizmos: Main toolbar > Add (open model file) | GLCanvas3D.cpp:7670-7675 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/viewport/PlaterToolbar.tsx |
| Toolbar & gizmos: Main toolbar > Add plate | GLCanvas3D.cpp:7677-7683 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/viewport/PlaterToolbar.tsx |
| Toolbar & gizmos: Main toolbar > Auto orient | GLCanvas3D.cpp:7684-7696 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/viewport/PlaterToolbar.tsx |
| Toolbar & gizmos: Main toolbar > Arrange | GLCanvas3D.cpp:7697-7712 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/viewport/ArrangeMenu.tsx |
| Toolbar & gizmos: Arrange popup > Spacing | GLCanvas3D.cpp:6816-6851 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/viewport/ArrangeMenu.tsx |
| Toolbar & gizmos: Arrange popup > Auto rotate for arrangement | GLCanvas3D.cpp:6854 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/viewport/ArrangeMenu.tsx |
| Toolbar & gizmos: Arrange popup > Allow multiple materials on same plate | GLCanvas3D.cpp:6857 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/viewport/ArrangeMenu.tsx |
| Toolbar & gizmos: Arrange popup > Avoid extrusion calibration region | GLCanvas3D.cpp:6865 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/viewport/ArrangeMenu.tsx |
| Toolbar & gizmos: Arrange popup > Align to Y axis | GLCanvas3D.cpp:6878 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/viewport/ArrangeMenu.tsx |
| Toolbar & gizmos: Arrange popup > Arrange / Reset | GLCanvas3D.cpp:6885-6892 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/viewport/ArrangeMenu.tsx |
| Toolbar & gizmos: Main toolbar > Add instance (More) | GLCanvas3D.cpp:7730-7740 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/viewport/PlaterToolbar.tsx |
| Toolbar & gizmos: Main toolbar > Remove instance (Fewer) | GLCanvas3D.cpp:7741-7750 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/viewport/PlaterToolbar.tsx |
| Toolbar & gizmos: Main toolbar > Split to objects | GLCanvas3D.cpp:7752-7759 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/viewport/PlaterToolbar.tsx |
| Toolbar & gizmos: Main toolbar > Split to parts | GLCanvas3D.cpp:7760-7766 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/viewport/PlaterToolbar.tsx |
| Toolbar & gizmos: Main toolbar > Variable layer height popup | GLCanvas3D.cpp:391-484,7768-7779 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/viewport/LayerHeightPopup.tsx |
| Toolbar & gizmos: Variable layer height > Adaptive | GLCanvas3D.cpp:395 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/viewport/LayerHeightPopup.tsx |
| Toolbar & gizmos: Variable layer height > Quality / Speed | GLCanvas3D.cpp:402-405 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/viewport/LayerHeightPopup.tsx |
| Toolbar & gizmos: Variable layer height > Radius | GLCanvas3D.cpp:428 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/viewport/LayerHeightPopup.tsx |
| Toolbar & gizmos: Variable layer height > Keep min | GLCanvas3D.cpp:459 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/viewport/LayerHeightPopup.tsx |
| Toolbar & gizmos: Variable layer height > Reset | GLCanvas3D.cpp:477 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/viewport/LayerHeightPopup.tsx |
| Toolbar & gizmos: Variable layer height > Done | GLCanvas3D.cpp:483-484 | in 10e | web/app/src/viewport/LayerHeightPopup.tsx |
| Toolbar & gizmos: Gizmo > Move | GLGizmosManager.cpp:242 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/viewport/PlaterToolbar.tsx; web/app/src/viewport/moveGizmo.ts |
| Toolbar & gizmos: Gizmo > Rotate | GLGizmosManager.cpp:243 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/viewport/PlaterToolbar.tsx |
| Toolbar & gizmos: Gizmo > Scale | GLGizmosManager.cpp:244 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/viewport/PlaterToolbar.tsx |
| Toolbar & gizmos: Gizmo > Lay on Face (Flatten) | GLGizmosManager.cpp:245 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/viewport/PlaterToolbar.tsx; web/app/src/viewport/flattenPlanes.ts |
| Toolbar & gizmos: Gizmo > Cut (basic plane cut) | GLGizmosManager.cpp:246 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/viewport/CutPanel.tsx |
| Toolbar & gizmos: Gizmo > Cut > Dovetail | Gizmos/GLGizmoCut.cpp:248 | in 0.1.125, in 10f, in 10e | web/app/src/viewport/CutPanel.tsx; web/app/src/viewport/CutPanelBody.tsx |
| Toolbar & gizmos: Gizmo > Cut > Connectors (Plug / Snap / Dowel) | Gizmos/GLGizmoCut.cpp:243-245,3991 | in 0.1.125, in 10f, in 10e | web/app/src/viewport/ConnectorPanel.tsx |
| Toolbar & gizmos: Gizmo > Cut > Groove / contour cut | Gizmos/GLGizmoCut.cpp:248,280,838 | in 0.1.125, in 10f, in 10e | web/app/src/viewport/CutPanel.tsx |
| Toolbar & gizmos: Gizmo > Cut > Cut to parts / Keep / Place on cut / Flip / Reset | Gizmos/GLGizmoCut.cpp:2970-3049,3581 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/viewport/CutPanel.tsx; web/app/src/viewport/AfterCutRows.tsx |
| Toolbar & gizmos: Gizmo > Mesh Boolean | GLGizmosManager.cpp:247 | in 10e | web/app/src/viewport/MeshBooleanPanel.tsx |
| Toolbar & gizmos: Gizmo > Support Painting | GLGizmosManager.cpp:248 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/viewport/SupportPaintingPanel.tsx |
| Toolbar & gizmos: Gizmo > Seam Painting | GLGizmosManager.cpp:249 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/viewport/SeamPaintingPanel.tsx |
| Toolbar & gizmos: Gizmo > Paint-on Fuzzy Skin | GLGizmosManager.cpp:250 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/viewport/FuzzySkinPaintingPanel.tsx |
| Toolbar & gizmos: Gizmo > Color Painting (MmSegmentation) | GLGizmosManager.cpp:251 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/viewport/ColorPaintingPanel.tsx |
| Toolbar & gizmos: Gizmo > Texture Displacement | GLGizmosManager.cpp:253 | on branch w33/todo776-page-0101 | branch: web/app/src/viewport/TextureDisplacementPanel.tsx |
| Toolbar & gizmos: Gizmo > Emboss (text) | GLGizmosManager.cpp:254 | in 0.1.125, in 10f, in 10e | web/app/src/viewport/EmbossPanel.tsx |
| Toolbar & gizmos: Gizmo > SVG (Edit SVG) | GLGizmosManager.cpp:255 | in 0.1.125, in 10f, in 10e | web/app/src/viewport/SvgPanel.tsx |
| Toolbar & gizmos: Gizmo > Measure | GLGizmosManager.cpp:256 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/viewport/measure/MeasureTool.tsx |
| Toolbar & gizmos: Gizmo > Assemble | GLGizmosManager.cpp:257 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/viewport/measure/AssemblyTool.tsx |
| Toolbar & gizmos: Gizmo > Simplify | GLGizmosManager.cpp:258 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/viewport/SimplifyPanel.tsx |
| Toolbar & gizmos: Gizmo > Brim Ears | GLGizmosManager.cpp:259 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/viewport/brimEars/BrimEarsPanel.tsx |
| Toolbar & gizmos: Assembly View toolbar button (Upstream Assembly View toolbar) | GLCanvas3D.cpp:7898-7913; AssemblyView | on branch w39/todo755-assembly-view-1230 | branch: web/app/src/viewport/PlaterToolbar.tsx |
| Toolbar & gizmos: Canvas toolbar > Section view button and panel | GLCanvas3D.cpp:11210-11480 | in 0.1.125, in 10f, in 10e | web/app/src/viewport/CanvasToolbar.tsx; web/app/src/viewport/sectionViewState.ts |
| Toolbar & gizmos: Section view > slider / ratio field / Set viewing angle / Reset | GLCanvas3D.cpp:11445-11500 | in 0.1.125, in 10f, in 10e | web/app/src/viewport/CanvasToolbar.tsx |
| Toolbar & gizmos: Section view > tips | GLCanvas3D.cpp:11437-11444 | in 0.1.125, in 10f, in 10e | web/app/src/viewport/CanvasToolbar.tsx |
| Toolbar & gizmos: Canvas interaction > Object selection | GLCanvas3D.cpp:1690-1695,3976-3987 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/viewport/Viewport.ts |
| Toolbar & gizmos: Canvas interaction > Part selection (Alt+click) | GLCanvas3D.cpp:1693,3976-3987 | in 10e | web/app/src/state/canvasClick.ts; web/app/src/viewport/picking.ts |
| Toolbar & gizmos: Canvas interaction > Selection rectangle / box select | GLCanvas3D.cpp:3976-3987; mouse handlers | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/viewport/selectionRectangle.ts |
| Toolbar & gizmos: Canvas interaction > Camera pan / rotate / zoom | GLCanvas3D.cpp:4565-4650; mouse handlers | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/viewport/cameraNavigation.ts |
| Toolbar & gizmos: Canvas interaction > ViewCube | GLCanvas3D.cpp:3976-3987 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/viewport/ViewCube.tsx |
| Toolbar & gizmos: Canvas interaction > 1-16 number keys change object color | GLCanvas3D.cpp:1694 | missing | — |
| Context menu: Object > Clone | GUI_Factories.cpp:1764; 2391-2393 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/ObjectMenu.tsx |
| Context menu: Object > Instances > Add instance / Remove instance | GUI_Factories.cpp:2322-2330 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/ObjectMenu.tsx |
| Context menu: Object > Instances > Set number of instances… | GUI_Factories.cpp:2332 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/ObjectMenu.tsx; web/app/src/sidebar/CopiesDialog.tsx |
| Context menu: Object > Instances > Fill bed with instances… | GUI_Factories.cpp:2335 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/ObjectMenuFillBed.tsx |
| Context menu: Object > Instances > Set as An Individual Object | GUI_Factories.cpp:983-985,1771 | in 10e | web/app/src/sidebar/ObjectMenuSeparateInstances.tsx |
| Context menu: Object > Center | GUI_Factories.cpp:2417-2419 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/ObjectMenu.tsx |
| Context menu: Object > Drop | GUI_Factories.cpp:2494-2496 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/ObjectMenuDrop.tsx |
| Context menu: Object > Transform > Mirror X/Y/Z | GUI_Factories.cpp:1373-1378 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/ObjectMenu.tsx |
| Context menu: Object > Transform > Scale to build volume | GUI_Factories.cpp:1204-1206 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/ObjectMenu.tsx |
| Context menu: Object > Transform > Convert from/to Inches/Meters | GUI_Factories.cpp:1296-1335,2140 | missing | — |
| Context menu: Object > Align/Distribute | GUI_Factories.cpp:2450-2490 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/ObjectMenuAlignDistribute.tsx |
| Context menu: Object > Modify > Split To Objects / To Parts | GUI_Factories.cpp:1399-1404 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/ObjectMenuSplit.tsx |
| Context menu: Object > Modify > Mesh boolean | GUI_Factories.cpp:1412 | in 10e | web/app/src/viewport/MeshBooleanPanel.tsx |
| Context menu: Object > Modify > Simplify Model | GUI_Factories.cpp:1423; 2403-2405 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/SimplifyMenuItem.tsx |
| Context menu: Object > Modify > Smooth mesh (Subdivision mesh) | GUI_Factories.cpp:1425; 2410-2412 | in 10e | web/app/src/sidebar/SmoothMeshMenuItem.tsx |
| Context menu: Object > Modify > Fix Model | GUI_Factories.cpp:1066-1068,1429 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/FixModelMenu.tsx |
| Context menu: Object > Delete | GUI_Factories.cpp:598-605,1788 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/ObjectMenu.tsx |
| Context menu: Object > Add Part / Negative Part / Modifier / Support Blocker / Support Enforcer | GUI_Factories.cpp:790-831 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/ObjectMenuVolumes.tsx |
| Context menu: Object > Height Range Modifier | GUI_Factories.cpp:823-828 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/ObjectMenuHeightRange.tsx |
| Context menu: Object > Add Text | GUI_Factories.cpp:782-783 | in 0.1.125, in 10f, in 10e | web/app/src/sidebar/AddVolumeMenu.tsx; web/app/src/viewport/EmbossPanel.tsx |
| Context menu: Object > Add SVG | GUI_Factories.cpp:786-787 | in 0.1.125, in 10f, in 10e | web/app/src/sidebar/AddVolumeMenu.tsx; web/app/src/viewport/SvgPanel.tsx |
| Context menu: Object > Change Filament / Set filament | GUI_Factories.cpp:1139,2569 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/FilamentAssignment.tsx |
| Context menu: Object > Printable | GUI_Factories.cpp:1012-1015 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/ObjectMenu.tsx |
| Context menu: Object > Auto Drop | GUI_Factories.cpp:1041-1043 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/ObjectMenu.tsx |
| Context menu: Object > Edit Process Settings | GUI_Factories.cpp:2509-2522 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/ProcessSection.tsx (Objects toggle) |
| Context menu: Object > Copy Process Settings / Paste Process Settings | GUI_Factories.cpp:2524-2544 | in 10e | web/app/src/sidebar/ObjectMenuProcessSettings.tsx |
| Context menu: Object > Edit in Parameter Table | GUI_Factories.cpp:2549 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/ObjectMenuParameterTable.tsx |
| Context menu: Object > Flush Options (infill / this object / support) | GUI_Factories.cpp:1211-1276 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/ObjectFlushOptions.tsx |
| Context menu: Object > More > Reload from disk | GUI_Factories.cpp:1117-1119 | missing | — (shortcut table entry only) |
| Context menu: Object > More > Replace 3D file… | GUI_Factories.cpp:1125-1127 | in 10e | web/app/src/sidebar/ObjectMenuMore.tsx |
| Context menu: Object > More > Replace all with 3D files… | GUI_Factories.cpp:1132-1134 | missing | — |
| Context menu: Object > More > Export as one STL / STLs | GUI_Factories.cpp:1075-1088,1450 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/ObjectMenuStlExport.tsx |
| Context menu: Object > More > Export as one DRC / DRCs | GUI_Factories.cpp:1096-1109,1451 | in 0.1.125, in 10f, in 10e | web/app/src/sidebar/ObjectMenuStlExport.tsx |
| Context menu: Object > Assemble (multi-object) | GUI_Factories.cpp:1352-1357 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/ObjectMenu.tsx; web/app/src/state/assemble.ts |
| Context menu: Object > Invalidate cut info | GUI_Factories.cpp:1676 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/ObjectMenu.tsx |
| Context menu: Part/Text > Edit text | GUI_Factories.cpp:1583 | in 0.1.125, in 10f, in 10e | web/app/src/sidebar/ObjectMenu.tsx |
| Context menu: Part/SVG > Edit SVG | GUI_Factories.cpp:1630 | in 0.1.125, in 10f, in 10e | web/app/src/sidebar/ObjectMenu.tsx |
| Context menu: Part > Change Type | GUI_Factories.cpp:901-980 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/ObjectMenuVolumes.tsx |
| Context menu: Part > Precise Seam Type submenu | GUI_Factories.cpp:1458-1574 | in 10e | web/app/src/sidebar/ObjectMenuPreciseSeam.tsx |
| Context menu: Part > Center / Drop / Transform / Align/Distribute | GUI_Factories.cpp:1888-1892 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/ObjectMenu.tsx (volume targets reuse object actions; no volume-specific transform) |
| Context menu: Part > Delete | GUI_Factories.cpp:1898 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/ObjectMenu.tsx |
| Context menu: Part > Paste Process Settings | GUI_Factories.cpp:1905 | in 10e | web/app/src/sidebar/ObjectMenuProcessSettings.tsx |
| Context menu: Part > More > Replace 3D file… | GUI_Factories.cpp:1909,1436-1453 | in 10e | web/app/src/sidebar/ObjectMenuMore.tsx |
| Context menu: Part > More > Reload from disk / Replace all with 3D files | GUI_Factories.cpp:1909,1436-1453 | missing | — |
| Context menu: Multi-object > Assemble | GUI_Factories.cpp:2238 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/ObjectMenu.tsx |
| Context menu: Multi-object > Center / Drop / Transform / Align/Distribute | GUI_Factories.cpp:2240-2246 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/ObjectMenu.tsx |
| Context menu: Multi-object > Fix Model / Printable / Auto Drop | GUI_Factories.cpp:2247-2257 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/ObjectMenu.tsx; web/app/src/sidebar/FixModelMenu.tsx |
| Context menu: Multi-object > Delete / Change Filament | GUI_Factories.cpp:2249-2253 | in 10e | web/app/src/sidebar/ObjectMenu.tsx |
| Context menu: Multi-object > Paste Process Settings | GUI_Factories.cpp:2259 | in 10e | web/app/src/sidebar/ObjectMenuProcessSettings.tsx |
| Context menu: Multi-object > More > Export STL / DRC | GUI_Factories.cpp:2262,1450-1451 | in 0.1.125, in 10f, in 10e | web/app/src/sidebar/ObjectMenuStlExport.tsx |
| Context menu: Multi-object > More > Reload / Replace all with 3D files | GUI_Factories.cpp:2262,1436-1453 | missing | — |
| Context menu: Volume multi > Center / Drop / Auto Drop | GUI_Factories.cpp:2266-2289 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/ObjectMenu.tsx; web/app/src/sidebar/ObjectMenuDrop.tsx |
| Context menu: Volume multi > Transform / Align/Distribute / Modify | GUI_Factories.cpp:2270-2278 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/ObjectMenuAlignDistribute.tsx |
| Context menu: Volume multi > Change Filament / Change Type / Auto Drop | GUI_Factories.cpp:2280-2289 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/ObjectMenuVolumes.tsx |
| Context menu: Volume multi > Precise Seam Type | GUI_Factories.cpp:2286 | in 10e | web/app/src/sidebar/ObjectMenuPreciseSeam.tsx |
| Context menu: Volume multi > Delete / Paste Process Settings | GUI_Factories.cpp:2280,2290 | in 10e | web/app/src/sidebar/ObjectMenuProcessSettings.tsx |
| Context menu: Volume multi > More > Replace 3D file / Export | GUI_Factories.cpp:2291-2293 | in 10e | web/app/src/sidebar/ObjectMenuMore.tsx; web/app/src/sidebar/ObjectMenuStlExport.tsx |
| Context menu: Volume multi > More > Reload from disk / Replace all with 3D files | GUI_Factories.cpp:2291-2293 | missing | — |
| Context menu: Plate > Select All / Select All Plates | GUI_Factories.cpp:1978-1993 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/PlateMenu.tsx |
| Context menu: Plate > Delete All | GUI_Factories.cpp:1995-2004 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/PlateMenu.tsx |
| Context menu: Plate > Arrange | GUI_Factories.cpp:2006-2017 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/PlateMenu.tsx (menu in 10e); web/app/src/sidebar/ObjectList.tsx button |
| Context menu: Plate > Auto Rotate | GUI_Factories.cpp:2019-2030 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/PlateMenu.tsx |
| Context menu: Plate > Order By Name/Filament/Height/Size (+ All Plates) | GUI_Factories.cpp:2032-2050 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/OrderByMenu.tsx |
| Context menu: Plate > Modify > Fix All / Fix All Plates | GUI_Factories.cpp:2050-2068 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/PlateMenu.tsx |
| Context menu: Plate > Edit Plate Name | GUI_Factories.cpp:2738 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/PlateNameDialog.tsx |
| Context menu: Plate > Lock / Unlock | GUI_Factories.cpp:2709 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/PlateMenu.tsx (menu in 10e); web/app/src/sidebar/ObjectList.tsx button |
| Context menu: Plate > Delete Plate | GUI_Factories.cpp:2774 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/PlateMenu.tsx (menu in 10e); web/app/src/sidebar/ObjectList.tsx button |
| Context menu: Plate > Add Primitive | GUI_Factories.cpp:2072-2078 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/AddPrimitiveMenu.tsx |
| Context menu: Plate > Add Handy models | GUI_Factories.cpp:2080 | in 10e | web/app/src/sidebar/AddHandyModelsMenu.tsx |
| Context menu: Plate > Add Models | GUI_Factories.cpp:2082 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/AddModelsItem.tsx |
| Context menu: Plate > Reload All | GUI_Factories.cpp:2088 | missing | — |
| Context menu: Plate > Replace all with 3D files… | GUI_Factories.cpp:2104 | missing | — |
| Context menu: Empty bed > Add Primitive (Load/Cube/Cylinder/Sphere/Cone/Disc/Torus) | GUI_Factories.cpp:611-640,1710-1713 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/AddPrimitiveMenu.tsx; web/app/src/state/primitiveSize.ts |
| Context menu: Empty bed > Add Handy models | GUI_Factories.cpp:1711-1715 | in 10e | web/app/src/sidebar/AddHandyModelsMenu.tsx |
| Context menu: Empty bed > Add Models | GUI_Factories.cpp:1717-1719 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/AddModelsItem.tsx |
| Context menu: Empty bed > Show Labels | GUI_Factories.cpp:1723-1725 | missing | — (view menu Labels is separate) |
| Context menu: Filament list > Edit | GUI_Factories.cpp:1931 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/FilamentSlotMenu.tsx |
| Context menu: Filament list > Merge with | GUI_Factories.cpp:1947-1951 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/FilamentSlotMenu.tsx |
| Context menu: Filament list > Decompose Color | GUI_Factories.cpp:1955 | missing | — |
| Context menu: Filament list > Delete | GUI_Factories.cpp:1963 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/FilamentSlotMenu.tsx |
| Context menu: Layer range > Add Settings | GUI_Factories.cpp:2204-2210 | missing | — (LayerRanges edits existing ranges) |
| Context menu: Assemble view context: Hide/Show | GUI_Factories.cpp:593 | missing | — |
| Context menu: Assemble object/part context: Delete / Change Filament / Simplify / Smooth mesh | GUI_Factories.cpp:1873-1881,1908-1916,2360-2390 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/ObjectMenu.tsx |
| Object list & table: Object list tree (Objects / Parts / Instances / Volumes / Layer ranges) | GUI_ObjectList.cpp:199-220,4161-4480 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/ObjectList.tsx; web/app/src/sidebar/ObjectNode.tsx |
| Object list & table: Object list row actions: visibility / printable / lock / settings / color | GUI_ObjectList.cpp:715-761,5068-5542 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/ObjectList.tsx; web/app/src/sidebar/ObjectNode.tsx |
| Object list & table: Object list filament cell (assign filament / color) | GUI_ObjectList.cpp:1083-1182 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/FilamentCell.tsx; web/app/src/sidebar/FilamentAssignment.tsx |
| Object list & table: Object list instances / copies / repetition | GUI_ObjectList.cpp:4507-4542; Plater.cpp | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/CopiesDialog.tsx; web/app/src/sidebar/instanceEdits.ts |
| Object list & table: Object list height ranges node and layer panel | GUI_ObjectList.cpp:4945-4971; Tab.cpp:4134 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/ObjectLayersPanel.tsx; web/app/src/sidebar/LayerRanges.tsx |
| Object list & table: Object list copy/paste/delete selected parts and volumes | GUI_ObjectList.cpp:1792-1838,4483-4542 | in 10e | web/app/src/state/clipboard.ts; web/app/src/sidebar/ObjectNode.tsx |
| Object list & table: Object list double-click frames the object | GUI_ObjectList.cpp:1874-1897,5068 | in 10e | web/app/src/sidebar/ObjectNode.tsx |
| Object list & table: Object list range/conflict selection | GUI_ObjectList.cpp:5068-5100 | in 10e | web/app/src/state/listSelection.ts; web/app/src/sidebar/ObjectList.tsx |
| Object list & table: Object/Part Settings table dialog | GUI_ObjectTable.cpp:3358-3390 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/ObjectTableDialog.tsx; web/app/src/shell/objectTable/constants.ts |
| Object list & table: Object table columns: Printable, Plate, Name, Filament, Layer height, Wall loops, Infill density, Support, Brim, Outer wall speed | GUI_ObjectTable.cpp:2939-2956 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/objectTable/constants.ts; web/app/src/shell/objectTable/TableGrid.tsx |
| Object list & table: Object table sorting by column | GUI_ObjectTable.cpp:2433-2550 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/objectTable/TableGrid.tsx |
| Object list & table: Object table cell edit / checkbox / combo / number | GUI_ObjectTable.cpp:1581-1764,2675 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/objectTable/TableGrid.tsx |
| Object list & table: Object table copy/paste cells, same-column rule | GUI_ObjectTable.cpp:1116-1151 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/ObjectTableDialog.tsx; web/app/src/shell/objectTable/constants.ts |
| Object list & table: Object table reset cell / Reset All | GUI_ObjectTable.cpp:2735-2749,2824-2825,3344 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/objectTable/TableGrid.tsx; web/app/src/shell/ObjectTableDialog.tsx |
| Object list & table: Object table side panel categories (All/Quality/Strength/Support/Speed) and field list | GUI_ObjectTable.cpp:2126-2225, ext::SidePanel | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/objectTable/SidePanel.tsx |
| Object list & table: Object table selection sync with object list/canvas | GUI_ObjectTable.cpp:2104-2126 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/state/objectTable.ts; web/app/src/shell/ObjectTableDialog.tsx |
| Plates: Add plate | GLCanvas3D.cpp:7677-7683; PartPlate.cpp | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/viewport/PlaterToolbar.tsx; web/app/src/sidebar/ObjectList.tsx |
| Plates: Delete plate | GUI_Factories.cpp:2774-2792; PartPlate.cpp | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/PlateMenu.tsx; web/app/src/sidebar/ObjectList.tsx |
| Plates: Select plate on bed / plate strip | GLCanvas3D.cpp:10894,11082 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/preview/PlateStrip.tsx; web/app/src/viewport/platePick.ts |
| Plates: Rename plate | GUI_Factories.cpp:2738-2762; PartPlate.cpp | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/PlateNameDialog.tsx |
| Plates: Lock / unlock plate | GUI_Factories.cpp:2709-2729 | in 10e | web/app/src/sidebar/PlateMenu.tsx; web/app/src/sidebar/ObjectList.tsx |
| Plates: Duplicate / clone plate | PartPlate.cpp:6708; Plater.cpp:23698 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/EditMenu.tsx; web/app/src/state/plates.ts |
| Plates: Reorder plates (move left/right/front) | PartPlate.cpp:7153 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/PlateMenu.tsx; web/app/src/state/plates.ts |
| Plates: Plate settings: per-plate bed type | PlateSettingsDialog.cpp:416-438 | missing | — (no per-plate bed type in PlateSettingsDialog) |
| Plates: Plate settings: per-plate print sequence | PlateSettingsDialog.cpp:445-449 | missing | — (no per-plate print sequence in PlateSettingsDialog) |
| Plates: Plate settings: first/other layer filament custom sequence | PlateSettingsDialog.cpp:467-515 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/PlateSettingsDialog.tsx |
| Plates: Plate print sequence (By layer / By object) | Tab.cpp:4134-4200; PartPlate.cpp | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/processLayout.ts (print_sequence field) |
| Plates: Plate context menu (see context rows) + plate toolbar icons | PartPlate.cpp; GUI_Factories.cpp:1974-2105 | in 0.1.125, in 10f, in 10e | web/app/src/sidebar/PlateMenu.tsx; web/app/src/sidebar/ObjectList.tsx; web/app/src/viewport/plateIcons.ts |
| Plates: Plate slice states on plate pictures / icons | GLCanvas3D.cpp:10604; PartPlate.cpp:2567 | on branch w38/todo848-plate-states-page-0102 | branch: web/app/src/viewport/plateIcons.ts |
| Settings pages: Process settings tab and pages (Quality, Strength, Speed, Support, Multimaterial, Others) | Tab.cpp:3036-3558; Tab.hpp:577-600 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/processLayout.ts; web/app/src/sidebar/ProcessSettings.tsx |
| Settings pages: Filament settings tab and pages (Filament, Cooling, Setting Overrides, Advanced, Multimaterial, Dependencies, Notes) | Tab.cpp:4783-5146 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/presetLayout.ts; web/app/src/sidebar/SettingsDialog.tsx |
| Settings pages: Printer settings tab and pages (Basic information, Machine G-code, Notes, Extruder, Motion ability, Multimaterial) | Tab.cpp:5499-6327 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/printerPages.ts; web/app/src/sidebar/presetLayout.ts |
| Settings pages: Settings > Save current preset (Save As) | Tab.cpp:333-346 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/SaveProcessDialog.tsx; web/app/src/sidebar/SaveFilamentDialog.tsx |
| Settings pages: Settings > Delete preset | Tab.cpp:334,8442-8499 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/deletePrompt.ts; web/app/src/sidebar/ProcessSettings.tsx |
| Settings pages: Settings > Search in preset | Tab.cpp:371-391,438 | missing | — (Settings Search Ctrl+F is global, per-preset search absent) |
| Settings pages: Settings > Undo / reset to last saved preset (Reset all) | Tab.cpp:369,1524,3400 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/ProcessSettings.tsx; web/app/src/sidebar/SettingsDialog.tsx |
| Settings pages: Settings > Cycle settings visibility (mode switch) | Tab.cpp:486-496 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/ModeSwitch.tsx |
| Settings pages: Settings > Synchronize extruder parameters toggle | Tab.cpp:562-575 | on branch w35/todo798-preset-diff-windows-1231 | branch: web/app/src/sidebar/SyncExtruderDialog.tsx; sidebar/ProcessSettings.tsx |
| Settings pages: Settings > Extruder switch tabs | Tab.cpp:580-609 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/ExtruderSwitch.tsx |
| Settings pages: Settings > Nozzle / variant selector | Tab.cpp:618-633 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/ExtruderGroups.tsx; web/app/src/sidebar/NozzleCountDialog.tsx |
| Settings pages: Settings > Detach from system preset | Tab.cpp:2887-2944 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/SavePresetFields.tsx |
| Settings pages: Settings > Dependencies > All checkbox and Set… compatible printers/processes dialog | Tab.cpp:8589-8758 (MultiChoiceDialog.cpp:21-57) | on branch w41/todo816-dependencies-0101 | branch: web/app/src/sidebar/CompatiblePresets.tsx |
| Settings pages: Settings > Notes page editor | Tab.cpp:5146,5836 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/SettingsPages.tsx; web/app/src/sidebar/presetLayout.ts |
| Settings pages: Settings > Setting Overrides page (filament retraction/ironing overrides) | Tab.cpp:4490-4651 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/presetLayout.ts; web/app/src/sidebar/SettingsPages.tsx |
| Settings pages: Settings > Bed shape editor (Set… / BedShapeDialog) | Tab.cpp:5106-5160; BedShapeDialog.cpp:51-109 | in 0.1.125, in 10f, in 10e | web/app/src/shell/BedShapeDialog.tsx |
| Settings pages: Settings Search dialog (Ctrl+F) | Search.cpp:486-701 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/SettingsSearchDialog.tsx |
| Settings pages: Object/Part per-object settings pages (Frequent / Setting Overrides) | Tab.cpp:3801,3795; TabPrintModel::build | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/objectTable/SidePanel.tsx; web/app/src/sidebar/ObjectSupportSettings.tsx |
| Settings pages: Settings > Compare presets / DiffPresetDialog | ParamsPanel.cpp:312-314; UnsavedChangesDialog.cpp:2287 | on branch w35/todo798-preset-diff-windows-1231 | branch: web/app/src/sidebar/ComparePresetsDialog.tsx |
| Preview: Preview page and sliced result summary | GCodeViewer.cpp:4080-4110; PreviewPage | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/preview/PreviewPage.tsx |
| Preview: Preview plate strip / plate switch | GCodeViewer.cpp:5654 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/preview/PlateStrip.tsx |
| Preview: Legend panel and view type selector | GCodeViewer.cpp:4397-4450 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/preview/Legend.tsx; web/app/src/preview/viewTypes.ts |
| Preview: View type > Summary | GCodeViewer.cpp:1317-1343; 4626-4682 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/preview/viewTypes.ts; web/app/src/preview/Legend*.tsx |
| Preview: View type > Line Type (Feature type) | GCodeViewer.cpp:1317-1343; 4626-4682 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/preview/viewTypes.ts; web/app/src/preview/Legend*.tsx |
| Preview: View type > Filament (Color print) | GCodeViewer.cpp:1317-1343; 4626-4682 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/preview/viewTypes.ts; web/app/src/preview/Legend*.tsx |
| Preview: View type > Speed | GCodeViewer.cpp:1317-1343; 4626-4682 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/preview/viewTypes.ts; web/app/src/preview/Legend*.tsx |
| Preview: View type > Actual Speed | GCodeViewer.cpp:1317-1343; 4626-4682 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/preview/viewTypes.ts; web/app/src/preview/Legend*.tsx |
| Preview: View type > Acceleration | GCodeViewer.cpp:1317-1343; 4626-4682 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/preview/viewTypes.ts; web/app/src/preview/Legend*.tsx |
| Preview: View type > Jerk | GCodeViewer.cpp:1317-1343; 4626-4682 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/preview/viewTypes.ts; web/app/src/preview/Legend*.tsx |
| Preview: View type > Layer Height | GCodeViewer.cpp:1317-1343; 4626-4682 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/preview/viewTypes.ts; web/app/src/preview/Legend*.tsx |
| Preview: View type > Line Width | GCodeViewer.cpp:1317-1343; 4626-4682 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/preview/viewTypes.ts; web/app/src/preview/Legend*.tsx |
| Preview: View type > Flow (Volumetric flow rate) | GCodeViewer.cpp:1317-1343; 4626-4682 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/preview/viewTypes.ts; web/app/src/preview/Legend*.tsx |
| Preview: View type > Actual Flow | GCodeViewer.cpp:1317-1343; 4626-4682 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/preview/viewTypes.ts; web/app/src/preview/Legend*.tsx |
| Preview: View type > Layer Time | GCodeViewer.cpp:1317-1343; 4626-4682 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/preview/viewTypes.ts; web/app/src/preview/Legend*.tsx |
| Preview: View type > Layer Time (log) | GCodeViewer.cpp:1317-1343; 4626-4682 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/preview/viewTypes.ts; web/app/src/preview/Legend*.tsx |
| Preview: View type > Fan Speed | GCodeViewer.cpp:1317-1343; 4626-4682 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/preview/viewTypes.ts; web/app/src/preview/Legend*.tsx |
| Preview: View type > Temperature | GCodeViewer.cpp:1317-1343; 4626-4682 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/preview/viewTypes.ts; web/app/src/preview/Legend*.tsx |
| Preview: View type > Pressure Advance | GCodeViewer.cpp:1317-1343; 4626-4682 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/preview/viewTypes.ts; web/app/src/preview/Legend*.tsx |
| Preview: Legend > visibility toggles (Travel, Wipes, Retract, Unretract, Seams, Filament changes) | GCodeViewer.cpp:4769-4801 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/preview/Legend.tsx |
| Preview: Legend > Line Type legend (time / % / usage per line type) | GCodeViewer.cpp:4610-4624 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/preview/Legend.tsx; web/app/src/preview/legendRows.ts |
| Preview: Legend > Filament legend (usage / model / support / flushed / tower / total) | GCodeViewer.cpp:4679-4708,4968-5034 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/preview/LegendFilament.tsx |
| Preview: Legend > Summary legend (total time / cost / filament) | GCodeViewer.cpp:4003-4024; 5492-5630 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/preview/LegendSummary.tsx |
| Preview: Legend > Estimation legend (time / weight / cost) | GCodeViewer.cpp:5480-5630 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/preview/LegendEstimation.tsx |
| Preview: Legend > Color range legend (height/width/speed/acceleration/jerk/fan/temp/PA/flow/layer time) | GCodeViewer.cpp:4626-4661,4811-5000 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/preview/LegendRange.tsx |
| Preview: Legend > Custom G-code markers and events | GCodeViewer.cpp:5185-5237; 5425-5433 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/preview/LegendCustomGCode.tsx |
| Preview: Legend > Time estimation mode (Normal / Stealth) | GCodeViewer.cpp:5493-5505,5587-5607; GCodeProcessor.cpp:794-811; GCodeProcessor.hpp:1497-1500; PrintConfig.cpp:10055; tests/libslic3r/test_config.cpp:1560-1570 | not reachable in 2.5.5 | — (`silent_mode` is dropped as an obsolete config key at PrintConfig.cpp:10055 and no `enable_stealth_time_estimator` option exists; GCodeProcessor::TimeProcessor::reset enables only Normal at GCodeProcessor.cpp:810, so Stealth.enabled stays false, is_stealth_time_estimator_enabled() is false (GCodeProcessor.hpp:1497-1498), and GCodeViewer::can_show_mode_button sees only one nonzero time (GCodeViewer.cpp:5493-5505,5587-5607)) |
| Preview: Legend > Filament grouping advice (Set to Optimal / Regroup filament) | GCodeViewer.cpp:3915-4029 | on branch w45/todo799-legend-state-1231 | branch: web/app/src/preview/LegendFilamentGrouping.tsx |
| Preview: Legend > Tool position and nozzle marker | GCodeViewer.cpp:427,1123 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/preview/ToolPosition.tsx |
| Preview: Legend > Actual Speed Profile (graph and Show/Hide) | GCodeViewer.cpp:650-660; ActualSpeedProfile | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/preview/ActualSpeedProfile.tsx |
| Preview: Legend > Statistics of All Plates | GCodeViewer.cpp:3472-3747 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/preview/AllPlatesStats.tsx |
| Preview: G-code window | GCodeViewer.cpp:882,920 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/preview/GCodeWindow.tsx |
| Preview: Moves slider | GCodeViewer.cpp:5654; IMSlider.hpp:62 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/preview/MovesSlider.tsx |
| Preview: Layer slider (range, layer height labels, ticks, hover time) | IMSlider.hpp:62; GCodeViewer.cpp:5654 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/preview/LayerSlider.tsx |
| Preview: Layer tick display and tooltips | IMSlider.cpp:697-709,859-868 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/preview/LayerSlider.tsx |
| Preview: Layer tick menu > Add Pause | IMSlider.cpp:1533 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/preview/LayerTickMenu.tsx |
| Preview: Layer tick menu > Add Custom G-code (and editor) | IMSlider.cpp:1332-1409,1539 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/preview/LayerTickMenu.tsx; web/app/src/preview/LayerTickDialogs.tsx |
| Preview: Layer tick menu > Add Custom Template | IMSlider.cpp:1545-1548 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/preview/LayerTickMenu.tsx |
| Preview: Layer tick menu > Jump to layer dialog | IMSlider.cpp:1414-1505,1551 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/preview/LayerTickDialogs.tsx |
| Preview: Layer tick menu > Change Filament | IMSlider.cpp:1559-1568 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/preview/LayerTickMenu.tsx |
| Preview: Layer tick edit > Delete Pause / Custom Template / Custom G-code / Filament Change / Edit Custom G-code | IMSlider.cpp:1588-1621 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/preview/LayerTickMenu.tsx |
| Preview: Section view (canvas toolbar panel) | GLCanvas3D.cpp:11210-11480 | in 0.1.125, in 10f, in 10e | web/app/src/viewport/CanvasToolbar.tsx; web/app/src/viewport/sectionViewState.ts |
| Preview: Preview cut section ring / hide near half | GLCanvas3D.cpp:2046-2074 | in 10e | web/app/src/viewport/cutSection.ts; web/app/src/viewport/sectionToken.ts |
| Preview: Preview slicing progress panel | NotificationManager.cpp:2866-2871 | in 10f | web/app/src/shell/SlicingProgressPanel.tsx |
| Preview: Preview notification overlay / notification column | GLCanvas3D.cpp:2789 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/NotificationHost.tsx; web/app/src/notifications/* |
| Preview: Preview one-layer mode (Show only current layer) | GLCanvas3D.cpp:4325 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/preview/LayerSlider.tsx |
| Dialogs: AboutDialog | AboutDialog.cpp:230 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/AboutDialog.tsx |
| Dialogs: BedShapeDialog | BedShapeDialog.cpp:51; 109 | in 0.1.125, in 10f, in 10e | web/app/src/shell/BedShapeDialog.tsx |
| Dialogs: CloneDialog | CloneDialog.cpp:31 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/CloneDialog.tsx |
| Dialogs: ColorDecomposeDialog | ColorDecomposeDialog.cpp:180 | missing | — (Decompose Color not ported) |
| Dialogs: ColorPickerDialog | ColorPickerDialog.cpp:781 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/ColourPickerDialog.tsx |
| Dialogs: CreatePresetsDialog (create filament/printer presets) | CreatePresetsDialog.cpp:249,723 | in 0.1.125, in 10f, in 10e | web/app/src/sidebar/CreateFilamentDialog.tsx; web/app/src/sidebar/SaveProcessDialog.tsx |
| Dialogs: EditGCodeDialog | EditGCodeDialog.cpp:58 | on branch w29/todo832-edit-gcode-0101 | branch: web/app/src/shell/EditGcodeDialog.tsx |
| Dialogs: ExportPresetBundleDialog | ExportPresetBundleDialog.cpp:42 | in 0.1.125, in 10f, in 10e | web/app/src/shell/ExportPresetBundleDialog.tsx |
| Dialogs: FilamentMapDialog | FilamentMapDialog.cpp:220,376 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/PlateGroupingDialog.tsx; web/app/src/sidebar/FilamentMapPanel.tsx |
| Dialogs: FilamentPickerDialog (Bambu colour library) | FilamentPickerDialog.cpp:87 | missing | — (colour picker only; no official filament library picker) |
| Dialogs: FileArchiveDialog | FileArchiveDialog.cpp:192 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/FileArchiveDialog.tsx |
| Dialogs: KBShortcutsDialog | KBShortcutsDialog.cpp:99 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/ShortcutsDialog.tsx |
| Dialogs: MixedFilamentDialog | MixedFilamentDialog.cpp:144 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/MixedFilamentDialog.tsx |
| Dialogs: MsgDialog | MsgDialog.cpp:63 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/NoticeDialog.tsx; web/app/src/shell/PartMessageDialog.tsx |
| Dialogs: MultiChoiceDialog (dependency preset picker) | MultiChoiceDialog.cpp:21 | on branch w41/todo816-dependencies-0101 | branch: web/app/src/sidebar/CompatiblePresets.tsx |
| Dialogs: ParamsDialog (Process/Filament/Printer settings window) | ParamsDialog.cpp:33 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/SettingsDialog.tsx |
| Dialogs: PlateSettingsDialog | PlateSettingsDialog.cpp:392 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/PlateSettingsDialog.tsx |
| Dialogs: PrimitiveSizeDialog | PrimitiveSizeDialog.cpp:46 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/PrimitiveSizeDialog.tsx |
| Dialogs: PrintHostDialogs (send/upload and upload queue) | PrintHostDialogs.cpp:479 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/PrintHostDialogs.tsx |
| Dialogs: PrintOptionsDialog (bed leveling, flow cali, timelapse, AMS use) | PrintOptionsDialog.cpp:51 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/PrintHostDialogs.tsx; web/app/src/state/printHost.ts |
| Dialogs: PublishSettingsDialog (Publish 3MF) | PublishSettingsDialog.cpp:645 | on branch w41/todo812-gradient-swatches-0101b | branch: web/app/src/shell/PublishDialog.tsx |
| Dialogs: PurgeModeDialog | PurgeModeDialog.cpp:39 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/PurgeModeButton.tsx |
| Dialogs: SavePresetDialog | SavePresetDialog.cpp:354 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/SavePresetFields.tsx; web/app/src/sidebar/SaveProcessDialog.tsx; web/app/src/sidebar/SaveFilamentDialog.tsx |
| Dialogs: SendSystemInfoDialog (via Troubleshoot Centre) | SendSystemInfoDialog.cpp:622 | missing | — (Troubleshoot Centre missing) |
| Dialogs: SingleChoiceDialog (choose part type) | SingleChoiceDialog.cpp:19 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/ObjectMenuVolumes.tsx (Change Type submenu) |
| Dialogs: SpeedDialDialog | SpeedDialDialog.cpp:155 | on branch w41/todo818-speed-dial-code-0101 | branch: web/app/src/speedDial/SpeedDial.tsx |
| Dialogs: StepMeshDialog | StepMeshDialog.cpp:87 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/StepMeshDialog.tsx |
| Dialogs: TextureImportDialog | TextureImportDialog.cpp:1743 | in 10f | web/app/src/shell/TextureImportDialog.tsx (10f; branch w37/todo823-coloured-import-0101) |
| Dialogs: TroubleshootDialog | TroubleshootDialog.cpp:170 | missing | — (Help > Troubleshoot Centre missing) |
| Dialogs: UnsavedChangesDialog | UnsavedChangesDialog.cpp:869 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/UnsavedChangesDialog.tsx |
| Dialogs: WebGuideDialog (GuideFrame first-run wizard) | WebGuideDialog.cpp:222 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/wizard/SetupWizard.tsx |
| Dialogs: WipeTowerDialog > Ramming / Wiping parameters | WipeTowerDialog.cpp:65,217 | missing | — (Ramming/Wiping dialog not ported) |
| Preferences: Language combobox | Preferences.cpp:1697 | missing | — (no language row) |
| Preferences: Units combobox (Metric / Imperial) | Preferences.cpp:1700 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/PreferencesDialog.tsx |
| Preferences: Default page combobox | Preferences.cpp:1705 | missing | — (no default page row) |
| Preferences: Enable dark Mode | Preferences.cpp:1709 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/PreferencesDialog.tsx; web/app/src/state/appearance.ts |
| Preferences: Show splash screen | Preferences.cpp:1723 | missing | — (no splash screen) |
| Preferences: Load behavior | Preferences.cpp:1752 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/PreferencesDialog.tsx |
| Preferences: Auto backup | Preferences.cpp:1755 | on branch w42/todo782-auto-backup-1231 | branch: web/app/src/shell/AutoBackupPreference.tsx |
| Preferences: Maximum recent files | Preferences.cpp:1758 | in 0.1.125, in 10f, in 10e | web/app/src/shell/PreferencesDialog.tsx |
| Preferences: Add STL/STEP files to recent files list | Preferences.cpp:1765 | in 0.1.125, in 10f, in 10e | web/app/src/shell/PreferencesDialog.tsx |
| Preferences: Don't warn when loading 3MF with modified G-code | Preferences.cpp:1772 | in 0.1.125, in 10f, in 10e | web/app/src/shell/PreferencesDialog.tsx |
| Preferences: Show options when importing STEP file | Preferences.cpp:1772 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/PreferencesDialog.tsx |
| Preferences: STEP importing: linear deflection | Preferences.cpp:1777 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/PreferencesDialog.tsx; web/app/src/state/preferences.ts |
| Preferences: STEP importing: angle deflection | Preferences.cpp:1780 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/PreferencesDialog.tsx; web/app/src/state/preferences.ts |
| Preferences: STEP importing: Split into multiple objects | Preferences.cpp:1783 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/PreferencesDialog.tsx; web/app/src/state/preferences.ts |
| Preferences: Quality level for Draco export | Preferences.cpp:1786 | in 0.1.125, in 10f, in 10e | web/app/src/shell/PreferencesDialog.tsx; web/app/src/state/preferences.ts |
| Preferences: Store full source file paths in projects | Preferences.cpp:1795 | missing | — (no preference row) |
| Preferences: Remember printer configuration | Preferences.cpp:1805 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/PreferencesDialog.tsx |
| Preferences: Group user filament presets | Preferences.cpp:1808 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/PreferencesDialog.tsx |
| Preferences: Optimize filaments area height for… | Preferences.cpp:1817 | missing | — (no filament area height row) |
| Preferences: Open the Speed Dial from the keyboard | Preferences.cpp:1830 | missing | — (Speed Dial config on branch w41/todo818-speed-dial-code-0101; no Preferences row) |
| Preferences: Speed Dial recent actions | Preferences.cpp:1836 | missing | — (Speed Dial config on branch w41/todo818-speed-dial-code-0101; no Preferences row) |
| Preferences: CAD feature (experimental) | Preferences.cpp:1847 | missing | — (no CAD feature toggle) |
| Preferences: Pop up to select filament grouping mode | Preferences.cpp:1858 | missing | — |
| Preferences: Auto flush after changing… | Preferences.cpp:1893 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/PreferencesDialog.tsx |
| Preferences: Auto arrange plate after cloning | Preferences.cpp:1896 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/PreferencesDialog.tsx |
| Preferences: Show options when adding a primitive | Preferences.cpp:1899 | in 0.1.125, in 10f, in 10e | — (PrimitiveSizeDialog has per-shape defaults only) |
| Preferences: Auto slice after changes (+ delay) | Preferences.cpp:1907 | in 0.1.125, in 10f, in 10e | web/app/src/shell/PreferencesDialog.tsx |
| Preferences: Remove mixed temperature restriction | Preferences.cpp:1912 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/PreferencesDialog.tsx |
| Preferences: Remember last print action | Preferences.cpp:1915 | in 0.1.125, in 10f, in 10e | web/app/src/shell/PreferencesDialog.tsx |
| Preferences: Camera style | Preferences.cpp:1922 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/PreferencesDialog.tsx |
| Preferences: Orbit speed multiplier | Preferences.cpp:1925 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/PreferencesDialog.tsx |
| Preferences: Zoom to mouse position | Preferences.cpp:1928 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/PreferencesDialog.tsx |
| Preferences: Use free camera | Preferences.cpp:1931 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/PreferencesDialog.tsx |
| Preferences: Reverse mouse zoom | Preferences.cpp:1934 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/PreferencesDialog.tsx |
| Preferences: Draw mate connectors as a face | Preferences.cpp:1940 | missing | — |
| Preferences: Auto-close sketch loops | Preferences.cpp:1949 | missing | — |
| Preferences: Left Mouse Drag action | Preferences.cpp:1960 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/PreferencesDialog.tsx |
| Preferences: Middle Mouse Drag action | Preferences.cpp:1962 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/PreferencesDialog.tsx |
| Preferences: Right Mouse Drag action | Preferences.cpp:1964 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/PreferencesDialog.tsx |
| Preferences: Keyboard shortcuts… button | Preferences.cpp:1970 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/ShortcutsDialog.tsx; web/app/src/shell/PreferencesDialog.tsx |
| Preferences: Clear my choice on > Unsaved projects | Preferences.cpp:1978 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/ClearChoices.tsx |
| Preferences: Clear my choice on > Unsaved presets | Preferences.cpp:1983 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/ClearChoices.tsx |
| Preferences: Clear my choice on > Synchronizing printer preset | Preferences.cpp:1988 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/ClearChoices.tsx |
| Preferences: Smooth normals | Preferences.cpp:2008 | on branch w41/todo830-realistic-s1-0101 | branch: web/app/src/viewport/smoothNormals.ts |
| Preferences: Realistic View > Phong shading | Preferences.cpp:2019 | on branch w41/todo830-realistic-s1-0101 | branch: web/app/src/viewport/phong.ts |
| Preferences: Realistic View > Enable in Preview | Preferences.cpp:2026 | on branch w41/todo830-realistic-s1-0101 | branch: web/app/src/shell/PreferencesDialog.tsx |
| Preferences: Realistic View > SSAO ambient occlusion | Preferences.cpp:2035 | on branch w41/todo830-realistic-s1-0101 | branch: web/app/src/viewport/ssao.ts |
| Preferences: Realistic View > Shadows (Off/Static/Orbit) | Preferences.cpp:2041 | on branch w41/todo830-realistic-s1-0101 | branch: web/app/src/viewport/shadows.ts |
| Preferences: Realistic View > Glossy toolpaths | Preferences.cpp:2056 | on branch w41/todo830-realistic-s1-0101 | branch: web/app/src/shell/PreferencesDialog.tsx |
| Preferences: Anti-aliasing > MSAA Multiplier | Preferences.cpp:2067 | missing | — (MSAA row not on branch) |
| Preferences: Anti-aliasing > FXAA post-processing | Preferences.cpp:2080 | on branch w41/todo830-realistic-s1-0101 | branch: web/app/src/viewport/fxaa.ts |
| Preferences: FPS cap | Preferences.cpp:2092 | missing | — |
| Preferences: Reuse the 3D scene while idle | Preferences.cpp:2104 | missing | — |
| Preferences: Skip unchanged frames | Preferences.cpp:2114 | missing | — |
| Preferences: Show FPS overlay | Preferences.cpp:2125 | missing | — |
| Preferences: Show render timings | Preferences.cpp:2134 | missing | — |
| Preferences: 3D scene benchmark button | Preferences.cpp:2144 | missing | — |
| Preferences: G-code Preview > Default view type | Preferences.cpp:2164 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/PreferencesDialog.tsx |
| Preferences: G-code Preview > Dim lower layers | Preferences.cpp:2174 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/PreferencesDialog.tsx |
| Preferences: G-code Preview > Dimmed layer brightness | Preferences.cpp:2181 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/PreferencesDialog.tsx |
| Preferences: G-code Preview > Translucent filaments | Preferences.cpp:2203 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/PreferencesDialog.tsx |
| Notifications: CustomNotification (generic push_notification) | NotificationManager.hpp:66 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/notifications/center.ts; web/app/src/shell/NotificationHost.tsx |
| Notifications: ExportFinished | NotificationManager.hpp:73 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/notifications/jobs.tsx; web/app/src/shell/ExportNotice.tsx |
| Notifications: ValidateError | NotificationManager.hpp:92 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/notifications/liveValidation.tsx |
| Notifications: ValidateWarning | NotificationManager.hpp:94 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/notifications/liveValidation.tsx |
| Notifications: SlicingError | NotificationManager.hpp:97 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/notifications/sources.tsx |
| Notifications: SlicingSeriousWarning | NotificationManager.hpp:99 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/notifications/sources.tsx |
| Notifications: SlicingWarning | NotificationManager.hpp:102 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/notifications/sources.tsx |
| Notifications: BBLGeneralError (general error notification) | NotificationManager.hpp:104 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/notifications/liveValidation.tsx |
| Notifications: PlaterError (object outside print volume) | NotificationManager.hpp:106 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/notifications/liveValidation.tsx |
| Notifications: LeftExtruderUnprintableError | NotificationManager.hpp:107 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/notifications/liveValidation.tsx |
| Notifications: RightExtruderUnprintableError | NotificationManager.hpp:108 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/notifications/liveValidation.tsx |
| Notifications: PlaterWarning (object outside printable area) | NotificationManager.hpp:110 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/notifications/liveValidation.tsx |
| Notifications: ProgressBar | NotificationManager.hpp:112 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/StatusBar.tsx; web/app/src/notifications/center.ts |
| Notifications: SlicingProgress (status / bar / complete) | NotificationManager.hpp:118 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/StatusBar.tsx; web/app/src/shell/SlicingProgressPanel.tsx (10f) |
| Notifications: EmptyColorChangeCode | NotificationManager.hpp:120; IMSlider.cpp:434 | missing | — (no warning when color change G-code is empty; push_notification at IMSlider.cpp:434) |
| Notifications: CustomSupportsAndSeamRemovedAfterRepair | NotificationManager.hpp:122 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/notifications/column.tsx; web/app/src/shell/FixModelNotices.tsx |
| Notifications: EmptyAutoColorChange | NotificationManager.hpp:124,1114-1115 | not reachable in 2.5.5 | — (only enum and NotificationData template; no push call site in 2.5.5) |
| Notifications: SignDetected | NotificationManager.hpp:126; NotificationManager.cpp:3338; Plater.cpp:13318 | not reachable in 2.5.5 | — (only enum and close/handling code; no push call site in 2.5.5) |
| Notifications: MmSegmentationExceededExtrudersLimit | NotificationManager.hpp:135; Gizmos/GLGizmoMmuSegmentation.cpp:58,70-71 | missing | — (push_notification at Gizmos/GLGizmoMmuSegmentation.cpp:58, called from on_opening at :70-71) |
| Notifications: DidYouKnowHint | NotificationManager.hpp:137 | in 10f | web/app/src/shell/DailyTipsWindow.tsx (10f) |
| Notifications: UpdatedItemsInfo | NotificationManager.hpp:140 | in 0.1.125, in 10f, in 10e | web/app/src/notifications/column.tsx |
| Notifications: ProgressIndicator (status bar progress) | NotificationManager.hpp:142 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/StatusBar.tsx |
| Notifications: SimplifySuggestion | NotificationManager.hpp:145 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/notifications/column.tsx; web/app/src/shell/SimplifyNotices.tsx |
| Notifications: UnknownFont | NotificationManager.hpp:147 | in 0.1.125, in 10f, in 10e | web/app/src/state/embossFonts.ts; web/app/src/viewport/EmbossPanel.tsx |
| Notifications: CgalFinished | NotificationManager.hpp:149 | in 0.1.125, in 10f, in 10e | web/app/src/notifications/column.tsx |
| Notifications: ExportOngoing | NotificationManager.hpp:151; Plater.cpp:11728,11760 | missing | — (no delayed Exporting notice; push_delayed_notification at Plater.cpp:11728 and :11760) |
| Notifications: ArrangeOngoing | NotificationManager.hpp:155; Jobs/ArrangeJob.cpp:685 | missing | — (no delayed arranging notice; push_notification at Jobs/ArrangeJob.cpp:685) |
| Notifications: BBLPlateInfo | NotificationManager.hpp:157 | in 0.1.125, in 10f, in 10e | web/app/src/notifications/jobs.tsx; web/app/src/state/actions.ts |
| Notifications: BBL3MFInfo | NotificationManager.hpp:159 | in 0.1.125, in 10f, in 10e | web/app/src/shell/ProjectPresetWarningDialog.tsx |
| Notifications: BBLObjectInfo | NotificationManager.hpp:161 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/notifications/column.tsx; web/app/src/shell/ObjectInfoNotice.tsx |
| Notifications: BBLSliceEmptyLayer | NotificationManager.hpp:163 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/notifications/sources.tsx |
| Notifications: BBLNeedSupportON | NotificationManager.hpp:165; NotificationManager.cpp:3555-3570 | not reachable in 2.5.5 | — (only unused bbl_show_need_support_on_notification helper; no caller in 2.5.5) |
| Notifications: BBLGcodeOverlap | NotificationManager.hpp:167 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/notifications/sources.tsx |
| Notifications: BBLSeqPrintInfo | NotificationManager.hpp:169 | in 0.1.125, in 10f, in 10e | web/app/src/notifications/jobs.tsx |
| Notifications: BBLFlushingVolumeZero | NotificationManager.hpp:172 | in 0.1.125, in 10f, in 10e | web/app/src/notifications/liveValidation.tsx; web/app/src/state/flushingVolumes.ts |
| Notifications: BBLMixedFilamentBroken | NotificationManager.hpp:174 | in 0.1.125, in 10f, in 10e | web/app/src/notifications/liveValidation.tsx |
| Notifications: BBLPreviewOnlyMode | NotificationManager.hpp:176; Plater.cpp:14191-14193; NotificationManager.cpp:3422-3425 | missing | — (bbl_show_preview_only_notification at NotificationManager.cpp:3422-3425, called at Plater.cpp:14193) |
| Notifications: BBLUserPresetExceedLimit | NotificationManager.hpp:178; GUI_App.cpp:7679 | missing | — (push_notification at GUI_App.cpp:7679) |
| Notifications: BBLFilamentPrintableError | NotificationManager.hpp:179 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/state/sliceCheck.ts; web/app/src/notifications/liveValidation.tsx |
| Notifications: BBLSliceLimitError | NotificationManager.hpp:180; GLCanvas3D.cpp:12836; NotificationManager.cpp:3638-3655 | missing | — (bbl_show_filament_map_invalid_notification_after_slice pushes the type at NotificationManager.cpp:3638-3655, called at GLCanvas3D.cpp:12836) |
| Notifications: BBLSliceMultiExtruderHeightOutside | NotificationManager.hpp:181 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/state/sliceCheck.ts |
| Notifications: BBLBedFilamentIncompatible | NotificationManager.hpp:182 | in 0.1.125, in 10f, in 10e | web/app/src/state/sliceCheck.ts; web/app/src/notifications/liveValidation.tsx |
| Notifications: BBLMixUsePLAAndPETG | NotificationManager.hpp:183 | in 0.1.125, in 10f, in 10e | web/app/src/notifications/liveValidation.tsx |
| Notifications: BBLNozzleFilamentIncompatible | NotificationManager.hpp:184 | in 0.1.125, in 10f, in 10e | web/app/src/notifications/liveValidation.tsx |
| Notifications: BBLSingleExtruderMixedFilamentRisk | NotificationManager.hpp:186 | in 0.1.125, in 10f, in 10e | web/app/src/notifications/liveValidation.tsx |
| Shortcuts: Project > New Project | Shortcuts.cpp:61; KBShortcutsDialog.cpp:150 | missing | — |
| Shortcuts: Project > Open Project | Shortcuts.cpp:62; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Project > Save Project | Shortcuts.cpp:63; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Project > Save Project as | Shortcuts.cpp:64; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Project > Import geometry data from STL/STEP/3MF/OBJ/AMF files | Shortcuts.cpp:65; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Project > Publish 3MF | Shortcuts.cpp:66; KBShortcutsDialog.cpp:150 | on branch w41/todo812-gradient-swatches-0101b | branch: web/app/src/shortcuts/implemented.ts (w41/todo812-gradient-swatches-0101b) |
| Shortcuts: Slicing and printing > Slice plate | Shortcuts.cpp:69; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Slicing and printing > Export plate sliced file | Shortcuts.cpp:70; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Slicing and printing > Print plate | Shortcuts.cpp:71; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Selection > Select all objects | Shortcuts.cpp:75; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Selection > Select all objects on all plates | Shortcuts.cpp:76; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Editing > Undo | Shortcuts.cpp:79; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Editing > Redo | Shortcuts.cpp:80; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Editing > Cut | Shortcuts.cpp:81; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Editing > Copy to clipboard | Shortcuts.cpp:82; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Editing > Paste from clipboard | Shortcuts.cpp:83; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Editing > Delete Selected | Shortcuts.cpp:84; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Editing > Delete All | Shortcuts.cpp:85; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Editing > Clone Selected | Shortcuts.cpp:86; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Objects > Add instance | Shortcuts.cpp:89; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Objects > Remove instance | Shortcuts.cpp:90; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Objects > Toggle printable for object/part | Shortcuts.cpp:91; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Objects > Auto Drop | Shortcuts.cpp:92; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Objects > Reload from disk | Shortcuts.cpp:1; KBShortcutsDialog.cpp:150 | missing | — |
| Shortcuts: Placement > Arrange all objects | Shortcuts.cpp:95; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Placement > Arrange objects on selected plates | Shortcuts.cpp:96; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Placement > Auto orient all/selected objects | Shortcuts.cpp:97; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Placement > Auto orient all objects on current plate | Shortcuts.cpp:98; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Placement > Move selection 10mm in negative X direction | Shortcuts.cpp:99; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Placement > Move selection 10mm in positive X direction | Shortcuts.cpp:100; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Placement > Move selection 10mm in positive Y direction | Shortcuts.cpp:101; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Placement > Move selection 10mm in negative Y direction | Shortcuts.cpp:102; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Placement > Rotate selection 45 degrees counterclockwise | Shortcuts.cpp:103; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Placement > Rotate selection 45 degrees clockwise | Shortcuts.cpp:104; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Gizmos > Gizmo move | Shortcuts.cpp:107; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Gizmos > Gizmo rotate | Shortcuts.cpp:108; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Gizmos > Gizmo scale | Shortcuts.cpp:109; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Gizmos > Gizmo place face on bed | Shortcuts.cpp:110; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Gizmos > Gizmo cut | Shortcuts.cpp:111; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Gizmos > Gizmo mesh boolean | Shortcuts.cpp:112; KBShortcutsDialog.cpp:150 | in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Gizmos > Gizmo FDM paint-on supports | Shortcuts.cpp:113; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Gizmos > Gizmo FDM paint-on seam | Shortcuts.cpp:114; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Gizmos > Gizmo FDM paint-on fuzzy skin | Shortcuts.cpp:115; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Gizmos > Gizmo multi-material painting | Shortcuts.cpp:116; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Gizmos > Gizmo text emboss/engrave | Shortcuts.cpp:117; KBShortcutsDialog.cpp:150 | in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Gizmos > Gizmo measure | Shortcuts.cpp:118; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Gizmos > Gizmo assemble | Shortcuts.cpp:119; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Gizmos > Gizmo brim ears | Shortcuts.cpp:120; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Gizmos > Gizmo texture displacement painting | Shortcuts.cpp:121; KBShortcutsDialog.cpp:150 | on branch w33/todo776-page-0101 | branch: web/app/src/shortcuts/implemented.ts (w33/todo776-page-0101) |
| Shortcuts: Sliders > Jump to layer | Shortcuts.cpp:124; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Sliders > Vertical slider - Move active thumb Up | Shortcuts.cpp:125; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Sliders > Vertical slider - Move active thumb Down | Shortcuts.cpp:126; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Sliders > Horizontal slider - Move active thumb Left | Shortcuts.cpp:127; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Sliders > Horizontal slider - Move active thumb Right | Shortcuts.cpp:128; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Sliders > Horizontal slider - Move to start position | Shortcuts.cpp:129; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Sliders > Horizontal slider - Move to last position | Shortcuts.cpp:130; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Painting tools > Circle | Shortcuts.cpp:133; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Painting tools > Sphere | Shortcuts.cpp:134; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Painting tools > Fill | Shortcuts.cpp:135; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Painting tools > Gap Fill | Shortcuts.cpp:136; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Painting tools > Triangle | Shortcuts.cpp:137; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Painting tools > Height Range | Shortcuts.cpp:138; KBShortcutsDialog.cpp:150 | missing | — |
| Shortcuts: Camera > Camera view - Default | Shortcuts.cpp:141; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Camera > Camera view - Top | Shortcuts.cpp:142; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Camera > Camera view - Bottom | Shortcuts.cpp:143; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Camera > Camera view - Front | Shortcuts.cpp:144; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Camera > Camera view - Behind | Shortcuts.cpp:145; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Camera > Camera Angle - Left side | Shortcuts.cpp:146; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Camera > Camera Angle - Right side | Shortcuts.cpp:147; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Camera > Camera view - Current plate | Shortcuts.cpp:148; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Camera > Zoom in | Shortcuts.cpp:149; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Camera > Zoom out | Shortcuts.cpp:150; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Display > Show object labels in 3D scene. | Shortcuts.cpp:154; KBShortcutsDialog.cpp:150 | in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Display > Show all collision volumes | Shortcuts.cpp:155; KBShortcutsDialog.cpp:150 | missing | — |
| Shortcuts: Display > Show/Hide wireframe | Shortcuts.cpp:156; KBShortcutsDialog.cpp:150 | in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Display > On/Off G-code window | Shortcuts.cpp:157; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Display > On/Off one layer mode of the vertical slider | Shortcuts.cpp:158; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Display > Show raw G-code (belt only) | Shortcuts.cpp:159; KBShortcutsDialog.cpp:150 | missing | — |
| Shortcuts: Application > Preferences | Shortcuts.cpp:162; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Application > Search | Shortcuts.cpp:163; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Application > Switch between Prepare/Preview | Shortcuts.cpp:164; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Application > Collapse/Expand the sidebar | Shortcuts.cpp:165; KBShortcutsDialog.cpp:150 | missing | — |
| Shortcuts: Application > Go to the Home tab | Shortcuts.cpp:167; KBShortcutsDialog.cpp:150 | missing | — |
| Shortcuts: Application > Go to the Design tab | Shortcuts.cpp:169; KBShortcutsDialog.cpp:150 | missing | — |
| Shortcuts: Application > Go to the Prepare tab | Shortcuts.cpp:171; KBShortcutsDialog.cpp:150 | missing | — |
| Shortcuts: Application > Go to the Preview tab | Shortcuts.cpp:172; KBShortcutsDialog.cpp:150 | missing | — |
| Shortcuts: Application > Go to the Project tab | Shortcuts.cpp:175; KBShortcutsDialog.cpp:150 | missing | — |
| Shortcuts: Application > Go to the Calibration tab | Shortcuts.cpp:176; KBShortcutsDialog.cpp:150 | missing | — |
| Shortcuts: Application > Switch to the next tab | Shortcuts.cpp:177; KBShortcutsDialog.cpp:150 | missing | — |
| Shortcuts: Application > Switch to the previous tab | Shortcuts.cpp:178; KBShortcutsDialog.cpp:150 | missing | — |
| Shortcuts: Application > Show keyboard shortcuts list | Shortcuts.cpp:180; KBShortcutsDialog.cpp:150 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shortcuts/implemented.ts; web/app/src/shortcuts/shortcutActions.ts |
| Shortcuts: Speed Dial > Open the Speed Dial | Shortcuts.cpp:184; KBShortcutsDialog.cpp:150 | on branch w41/todo818-speed-dial-code-0101 | branch: web/app/src/shortcuts/implemented.ts (w41/todo818-speed-dial-code-0101) |
| Settings pages: Settings > Global / Objects target switch | ParamsPanel.cpp:286-288,606-634 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/ProcessSection.tsx (Objects toggle) |
| Settings pages: Settings > View all object's settings (Table) button | ParamsPanel.cpp:316-318 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/ProcessSection.tsx; web/app/src/shell/ObjectTableDialog.tsx |
| Sidebar: Printer preset box (select / edit / save / delete / create printer preset) | Plater.cpp:2969; PlaterPresetComboBox; PresetBundle.cpp | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/PrinterSection.tsx; web/app/src/sidebar/PresetCombo.tsx |
| Sidebar: Filament preset box and slots (select / add / remove / edit / color / flushing) | Plater.cpp:3340,3715-3749,3928 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/FilamentSection.tsx; web/app/src/sidebar/FilamentSlotMenu.tsx; web/app/src/sidebar/FlushingVolumesButton.tsx |
| Sidebar: Process preset box (select / save / delete) | Plater.cpp:920-921; ProcessSection; PresetBundle.cpp | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/ProcessSection.tsx; web/app/src/sidebar/ProcessSettings.tsx |
| Sidebar: Mixed filament editor entry in filament box | Plater.cpp filament list; MixedFilamentDialog.cpp:144 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/MixedFilaments.tsx; web/app/src/sidebar/MixedFilamentDialog.tsx |
| Sidebar: Extruder / nozzle boxes (diameter, flow, nozzle count edit) | Plater.cpp:418-460,1023-1140,680-695 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/ExtruderGroups.tsx; web/app/src/sidebar/NozzleCountDialog.tsx |
| Sidebar: Object info / warning icon and tooltip | GUI_ObjectList.cpp:680-761 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/ObjectWarning.tsx; web/app/src/shell/ObjectInfoNotice.tsx |
| Sidebar: Drag-and-drop files (models, projects, configs, G-code) | Plater.cpp:7157,7836 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/dropEntries.ts; web/app/src/shell/ProjectDropDialog.tsx |
| Dialogs: WipeTowerDialog > Flushing volumes | WipeTowerDialog.cpp:273,460 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/FlushingVolumesDialog.tsx |
| Shortcuts dialog: Shortcuts dialog > context tabs (Global / Prepare / Painting / Objects list / Preview) | KBShortcutsDialog.cpp:176-214 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/ShortcutsDialog.tsx |
| Shortcuts dialog: Shortcuts dialog > Edit key capture dialog (press key, OK / Unbind / Cancel) | KBShortcutsDialog.cpp:435-565 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/ShortcutCaptureDialog.tsx |
| Shortcuts dialog: Shortcuts dialog > conflict reassignment prompt | KBShortcutsDialog.cpp:355-381 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/ShortcutQuestionDialog.tsx |
| Shortcuts dialog: Shortcuts dialog > Reset key to default | KBShortcutsDialog.cpp:316,365-368 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/ShortcutsDialog.tsx |
| Shortcuts dialog: Shortcuts dialog > Preferences button for mouse actions | KBShortcutsDialog.cpp:308-310 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/ShortcutsDialog.tsx |
| Shortcuts dialog: Shortcuts dialog > fixed mouse entries (Left/Middle/Right mouse, wheel) | KBShortcutsDialog.cpp:171-195,210 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/ShortcutsDialog.tsx |
| Shortcuts dialog: Shortcuts dialog > Not customizable lock | KBShortcutsDialog.cpp:320-324 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/ShortcutsDialog.tsx |
| Shortcuts dialog: Shortcuts dialog > global shortcut character rule / system key rejection | KBShortcutsDialog.cpp:84,444,557 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/shell/ShortcutCaptureDialog.tsx; web/app/src/shell/ShortcutsDialog.tsx |
| Settings pages: Settings > IDEX/IQEX Configuration (is_imex, zones, tools, margins) | Tab.cpp:6200-6221; IMEXModesCtrl.cpp:30 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/presetLayout.ts |
| Plates: Plate IDEX/IQEX mode selector and per-head filament map | PartPlate.cpp; IMEXModesCtrl.cpp; GCodeViewer.cpp:1128 | in 10e | web/app/src/viewport/PlateImexModeMenu.tsx; web/app/src/state/plateImex.ts |
| Plates: IDEX/IQEX parallel modes table editor | IMEXModesCtrl.cpp:176,326 | on branch w29/todo793-plate-modes-1231 | branch: web/app/src/sidebar/ImexModesTable.tsx |
| Plates: IDEX/IQEX pre-slice parallel mode warnings dialog | Plater.cpp:13650-13855 | on branch w29/todo793-plate-modes-1231 | branch: web/app/src/shell/ImexWarningDialog.tsx; web/app/src/sidebar/ImexPreSliceWarnings.tsx |
| Plates: Preview IDEX/IQEX carriage markers and toolhead boxes | GCodeViewer.cpp:1128,1967-2397; MainFrame.cpp:3501 | on branch w29/todo793-plate-modes-1231 | branch: web/app/src/viewport/imexMarkers.ts |
| Toolbar & gizmos: Gizmo > Cut > Multi-part / multi-copy cuts with Dovetail and connectors | Gizmos/GLGizmoCut.cpp:3581; libslic3r/CutUtils.cpp:100-166 | on branch w29/todo838-multi-part-cuts-0101 | branch: crates/ares-cli/tests/orca_parity/plater_cut/connector_probe.rs |
| Context menu: Object > Rename | GUI_Factories.cpp:1058-1060 | live 0.1.124, in 0.1.125, in 10f, in 10e | web/app/src/sidebar/ObjectMenu.tsx; web/app/src/shell/RenameDialog.tsx |

