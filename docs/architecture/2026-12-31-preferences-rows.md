# Preferences rows (OrcaSlicer 2.5.5)

Inventory of the `create_item_*` rows in `Preferences.cpp:1695-2150`, checked
against `web/app/src/shell/PreferencesDialog.tsx` and the code that reads each
key. Defaults are `AppConfig::set_defaults` (`AppConfig.cpp`); the effect column
is the native reader line. "has it" gives the browser file:line. The four
G-code Preview rows after the cited block are listed at the end because the
dialog already has them. Rows needing a printer connection or cloud account are
out (noted once here: Online/cloud sync, multi-device and shared-profile rows
have no browser effect and are not added).

| Row / label (source line) | Tooltip | Key | Default | Effect (`src/slic3r`) | Status |
|---|---|---|---|---|---|
| Language (1697) | (empty; label) | `language` | empty (system/English) | `Preferences.cpp:398-520`; `GUI_App.cpp:72-74` | no meaning in a browser, because there are no translation catalogs and the UI is English only |
| Units (1701) | (empty) | `use_inches` | `0` Metric | `GCodeViewer.cpp:3484,4089`; `web/app/src/state/units.ts:6` | has it — `PreferencesDialog.tsx:108`; `state/preferenceActions.ts:11`; `state/units.ts:6` |
| Default page (1705) | Set the page opened on startup. | `default_page` | `0` Home | `GUI_App.cpp:8884`; `web/app/src/shell/Shell.tsx:1` | no meaning in a browser, because there is no Home page; Prepare is the only startup route |
| Enable dark Mode (1709) | (empty) | `dark_color_mode` | `0` | `Preferences.cpp:1005-1050`; `GLCanvas3D.cpp:1757` | has it — `PreferencesDialog.tsx:124` (stored as `theme`, `state/actions.ts`, `shell/Shell.tsx:58-61`) |
| Allow only one OrcaSlicer instance (1713) | If this is enabled, when starting OrcaSlicer and another instance is running, that instance will be reactivated instead. | `single_instance` | false | `GUI_App.cpp:9686` | no meaning in a browser, because browser pages are independent and there is no process lock |
| Show splash screen (1723) | Show the splash screen during startup. | `show_splash_screen` | true | `GUI_App.cpp:3468`; `AppConfig.cpp:509` | no meaning in a browser, because there is no native startup splash |
| Use window buttons on left side (1727) | (Requires restart) | `window_buttons_on_left` | false | `BBLTopbar.cpp:253`; `AppConfig.cpp:718` | no meaning in a browser, because the browser window chrome belongs to the OS/browser |
| Render on the discrete GPU (1731) | On a computer with two GPUs, run OrcaSlicer on the discrete GPU... (Requires restart) | `prefer_discrete_gpu` | false | `AppConfig.cpp:721` | no meaning in a browser, because WebGL adapter choice belongs to the browser/OS |
| Downloads folder (1744) | Target folder for downloaded items | `download_path` | empty | `GUI_App.cpp:2698`; `Preferences.cpp:1265-1300` | no meaning in a browser, because download location is managed by the browser |
| Load behavior (1752) | Should printer/filament/process settings be loaded when opening a 3MF file? | `project_load_behaviour` | `ask_when_relevant` | `Plater.cpp:19003-19029`; `state/preferenceActions.ts:24` | has it — `PreferencesDialog.tsx:130`; `state/preferenceActions.ts:24`; `state/loadFiles.ts:43` |
| Auto backup (1755) | Backup your project periodically to help with restoring from an occasional crash. | `backup_switch`, `backup_interval` | true, `10` sec | `MainFrame.cpp:786-788`; `AppConfig.cpp:645-650` | belongs to another task — auto backup and the restore question are TODO 782; left out |
| Maximum recent files (1758) | Maximum count of recent files | `max_recent_count` | `18` | `MainFrame.cpp:448,3877-3889`; `AppConfig.cpp:629`; `state/recentFiles.ts` | has it — `PreferencesDialog.tsx`; `state/recentFiles.ts` |
| Add STL/STEP files to recent files list (1765) | (empty) | `recent_models` | `0` false | `Plater.cpp:19104,19127`; `AppConfig.cpp:633`; `state/recentFiles.ts` | has it — `PreferencesDialog.tsx`; `state/loadFiles.ts`; `state/recentFiles.ts` |
| Don't warn when loading 3MF with modified G-code (1768) | (empty) | `no_warn_when_modified_gcodes` | false | `Plater.cpp:9590-9607` | no meaning in a browser, because 3MF loading has no modified-G-code validation warning to suppress |
| Show options when importing STEP file (1771) | If enabled, a parameter settings dialog will appear during STEP file import. | `enable_step_mesh_setting` | true | `Plater.cpp:9837`; `GUI_ObjectList.cpp:2461`; `state/stepImport.ts:1-46` | has it — `PreferencesDialog.tsx:153`; `shell/StepMeshDialog.tsx:31-176` |
| STEP importing: linear deflection (1777) | Linear deflection used when meshing imported STEP files... Default: 0.003 mm. | `linear_deflection` | `0.003` mm | `Plater.cpp:9806`; `state/stepImport.ts:18-46` | has it — `PreferencesDialog.tsx:156`; `state/stepImport.ts:18-46` |
| STEP importing: angle deflection (1780) | Angle deflection used when meshing imported STEP files... Default: 0.5. | `angle_deflection` | `0.5` | `Plater.cpp:9808`; `state/stepImport.ts:18-46` | has it — `PreferencesDialog.tsx:172`; `state/stepImport.ts:18-46` |
| STEP importing: Split into multiple objects (1783) | If enabled, compound and compsolid shapes in imported STEP files are split into multiple objects... Default: disabled. | `is_split_compound` | false | `Plater.cpp:9810`; `state/stepImport.ts:18-46` | has it — `PreferencesDialog.tsx:194`; `state/stepImport.ts:18-46` |
| Quality level for Draco export (1786) | Controls the quantization bit depth used when compressing the mesh to Draco format... 0 = lossless... | `drc_bits` | `0` lossless | `Plater.cpp:20161-20163`; `Format/DRC.hpp:6-9` | no meaning in a browser, because there is no Draco export |
| Store full source file paths in projects (1795) | If enabled, saved projects store the absolute path to imported source files... | `export_sources_full_pathnames` | false | `Plater.cpp:16376,19960`; `state/saveProject.ts` | no meaning in a browser, because the File API exposes filenames only and saved projects store no absolute source paths |
| Remember printer configuration (1805) | If enabled, Orca will remember and switch filament/process configuration for each printer automatically. | `remember_printer_config` | true | `Tab.cpp:7784`; `state/presetPersistence.ts:67` | has it — `PreferencesDialog.tsx:205`; `state/presetPersistence.ts:67` |
| Group user filament presets (1808) | Group user filament presets based on selection | `group_filament_presets` | `1` None | `PresetComboBoxes.cpp:1489`; `sidebar/filamentGroups.ts:48-80` | has it — `PreferencesDialog.tsx:208`; `sidebar/filamentGroups.ts:48-80` |
| Optimize filaments area height for... (1817) | Optimizes filament area maximum height by chosen filament count. | `filaments_area_preferred_count` | `10` filaments | `Plater.cpp:4323,5479`; `sidebar/FilamentSection.tsx` | no meaning in a browser, because the sidebar is one scrolling column with no separately sized filaments area |
| Show shared profiles notification (1821) | Show a notification with a link to browse shared profiles when the selected printer is changed. | `show_shared_profiles_notification` | true | `Plater.cpp:13152`; `NotificationManager.cpp:2400` | no meaning in a browser, because shared-profile cloud notifications are absent (cloud account) |
| Multi device management (1827) | With this option enabled, you can send a task to multiple devices at the same time and manage multiple devices. | `enable_multi_machine` | false | `GUI_App.hpp:397`; `AppConfig.cpp:392` | no meaning in a browser, because multi-device management requires the desktop printer/cloud stack (printer connection) |
| Open the Speed Dial from the keyboard (1830) | When enabled, the Speed Dial keyboard shortcut (Space by default) opens the action search from any page. | `enable_speed_dial` | true | `GUI_App.cpp:2870-2871`; `MainFrame.cpp` SpeedDial | belongs to another task — Speed Dial is not ported |
| Recent actions (1835) | How many recently launched actions to show at the top of the Speed Dial. Set to 0 to hide recent actions. | `speed_dial_recent_count` | `5` | `AppConfig.hpp:59`; `AppConfig.cpp:1767-1780` | belongs to another task — Speed Dial is not ported |
| CAD feature (experimental) (1847) | With this option enabled, the Design tab is shown... | `enable_cad_feature` | false | `GUI_App.hpp:399`; `AppConfig.cpp:367` | belongs to another task — the Design/CAD tab is absent |
| Visible plugin pages (1865) | Number of plugin pages shown as fixed tabs before the remaining pages collapse into a dropdown on the last tab. | `plugin_pages_visible_count` | `5` pages | `AppConfig.hpp:54`; `AppConfig.cpp:1751-1765` | belongs to another task — plugin tab pages are absent |
| Auto flush after changing... (1893) | Auto calculate flushing volumes when selected values changed | `auto_calculate_flush` | `all` | `Plater.cpp:6473,6476`; `state/flushingVolumes.ts` | has it — `PreferencesDialog.tsx:230`; `state/presets.ts`; `state/filamentColours.ts` |
| Auto arrange plate after cloning (1896) | (empty) | `auto_arrange` | true | `CloneDialog.cpp:58`; `Plater.cpp:19390` | has it — `PreferencesDialog.tsx:250`; `sidebar/CloneDialog.tsx:12-19` |
| Show options when adding a primitive (1899) | If enabled, a dialog asks for the dimensions of a primitive shape before it is added. | `enable_primitive_size_dialog` | true | `GUI_ObjectList.cpp:2591-2596`; `state/primitiveSize.ts:96` | has it — `PreferencesDialog.tsx:272-282`; `shell/PrimitiveSizeDialog.tsx`; `state/primitiveSize.ts:96` |
| Auto slice after changes (1906) | If enabled, OrcaSlicer will re-slice automatically whenever slicing-related settings change. / Delay in seconds... Use 0 to slice immediately. | `auto_slice_after_change`, `auto_slice_change_delay_seconds` | false, `1` sec | `Plater.cpp:11164-11238`; `state/autoReslice.ts` | has it — `PreferencesDialog.tsx:280-312`; `state/autoReslice.ts`; `shell/Shell.tsx` |
| Remove mixed temperature restriction (1912) | With this option enabled, you can print materials with a large temperature difference together. | `enable_high_low_temp_mixed_printing` | false | `Plater.cpp:11466,22973`; `print/validate/mixed_temperature.rs` | has it — `PreferencesDialog.tsx:261`; `state/actions.ts` slice option `allow_mix_temp` |
| Remember last print action (1915) | If enabled, OrcaSlicer will remember the last selected option in the print button's dropdown... and use it as the default on next startup. | `remember_print_action`, `last_print_action` | false, empty | `MainFrame.cpp:2288-2311`; `shell/TopBar.tsx`; `shell/SplitAction.tsx` | has it — `PreferencesDialog.tsx:318-328`; `shell/TopBar.tsx`; `shell/SplitAction.tsx` |
| Camera style (1922) | Select camera navigation style. Default: LMB+move for rotation, RMB/MMB+move for panning. Touchpad: Alt+move for rotation, Shift+move for panning. | `camera_navigation_style` | `0` Default | `GLCanvas3D.cpp:5694`; `viewport/cameraNavigation.ts:69` | has it — `PreferencesDialog.tsx:267`; `viewport/cameraNavigation.ts:69` |
| Orbit speed multiplier (camera_orbit_mult) | Multiplies the orbit speed for finer or coarser camera movement. | `camera_orbit_mult` | `1.0` (0.05-2.0) | `GLCanvas3D.cpp:5395`; `Preferences.cpp:791-838` | has it — `PreferencesDialog.tsx:279`; `viewport/cameraNavigation.ts:39` |
| Zoom to mouse position (1928) | Zoom in towards the mouse pointer's position in the 3D view, rather than the 2D window center. | `zoom_to_mouse` | false | `GLCanvas3D.cpp:4649`; `viewport/camera.ts:282` | has it — `PreferencesDialog.tsx:299`; `viewport/cameraNavigation.ts:169` |
| Use free camera (1931) | If enabled, use free camera. If not enabled, use constrained camera. | `use_free_camera` | false | `GLCanvas3D.cpp:5409`; `Camera.cpp:393` | has it — `PreferencesDialog.tsx:307`; `viewport/cameraNavigation.ts:50` |
| Reverse mouse zoom (1934) | If enabled, reverses the direction of zoom with mouse wheel. | `reverse_mouse_wheel_zoom` | false | `GLCanvas3D.cpp:4647` | has it — `PreferencesDialog.tsx:315`; `viewport/cameraNavigation.ts:168` |
| Draw mate connectors as a face (1940) | In the Design tab, draw a mate connector as a small face instead of the conventional disc with a roll quadrant... | `design_connector_face_glyph` | true | `Preferences.cpp:1940-1946`; `AppConfig.cpp:379` | belongs to another task — CAD/Design is absent |
| Auto-close sketch loops (1949) | Treat sketch endpoints within 0.001 mm as one joint and weld the loop shut... Saved with each design... | `auto_close_sketch_loops` | true | `Preferences.cpp:1949-1957`; `AppConfig.cpp:373-375` | belongs to another task — CAD/Design is absent |
| Left Mouse Drag (1960) | Set the action that dragging the left mouse button should perform. | `left_mouse_drag_action` | `2` Rotate | `GLCanvas3D.cpp:5112`; `viewport/cameraNavigation.ts:43` | has it — `PreferencesDialog.tsx:325-332`; `viewport/cameraNavigation.ts:43` |
| Middle Mouse Drag (1962) | Set the action that dragging the middle mouse button should perform. | `middle_mouse_drag_action` | `1` Pan | `GLCanvas3D.cpp:5113`; `viewport/cameraNavigation.ts:44` | has it — `PreferencesDialog.tsx:325-332`; `viewport/cameraNavigation.ts:44` |
| Right Mouse Drag (1964) | Set the action that dragging the right mouse button should perform. | `right_mouse_drag_action` | `1` Pan | `GLCanvas3D.cpp:5114`; `viewport/cameraNavigation.ts:45` | has it — `PreferencesDialog.tsx:325-332`; `viewport/cameraNavigation.ts:45` |
| Keyboard shortcuts (1970) | Choose the key for each action. | (action) | — | `Shortcuts.cpp:63-69`; `shell/ShortcutsDialog.tsx` | add — the read-only shortcut dialog exists, but the Preferences row is missing |
| Unsaved projects (1978) | Clear my choice on the unsaved projects. | `save_project_choise` | empty (ask) | `Plater.cpp:19276-19282`; `state/persistence.ts:247` | has it — `ClearChoices.tsx:9-17`; `state/persistence.ts:247` |
| Unsaved presets (1983) | Clear my choice on the unsaved presets. | `save_preset_choise` | empty (ask) | `UnsavedChangesDialog.cpp:917`; `state/persistence.ts:243` | has it — `ClearChoices.tsx:20-28`; `state/persistence.ts:243` |
| Synchronizing printer preset (1988) | Clear my choice for synchronizing printer preset after loading the file. | `sync_after_load_file_show_flag` | empty/unset | `Plater.cpp:10172-10176` | no meaning in a browser, because there is no cloud preset sync flow (cloud account) |
| Smooth normals (2007) | Applies smooth normals to the model... Requires manual scene reload... | `opengl_phong_smooth_normals` | false | `GLModel.cpp:448`; `viewport/models.ts` | belongs to another task — rendering worker |
| Phong shading (2018) | Uses Phong shading inside realistic view. | `opengl_realistic_phong` | true | `GLCanvas3D.cpp:9779`; `AppConfig.cpp:338-339` | belongs to another task — rendering worker |
| Enable in Preview (2025) | Also applies realistic view to the Preview canvas, not just Prepare... | `opengl_realistic_preview` | false | `GLCanvas3D.cpp:8646`; `AppConfig.cpp:341-342` | belongs to another task — rendering worker |
| SSAO ambient occlusion (2034) | Applies SSAO in realistic view. | `opengl_phong_ssao` | false | `GLCanvas3D.cpp:8654,9795`; `AppConfig.cpp:354-355` | belongs to another task — rendering worker |
| Shadows (2047) | Renders cast shadows on the plate... Static/Orbit... | `opengl_realistic_shadows` | `off` | `GLCanvas3D.cpp:8693`; `AppConfig.cpp:347-349` | belongs to another task — rendering worker |
| Glossy toolpaths (2055) | Highlights the toolpaths in Preview as glossy plastic in realistic view... | `opengl_realistic_gloss` | true | `GLCanvas3D.cpp:10098`; `AppConfig.cpp:250-251` | belongs to another task — rendering worker |
| MSAA Multiplier (2066) | Set the Multi-Sample Anti-Aliasing level... Requires application restart. | `opengl_antialiasing_samples` | `4` | `3DScene.cpp:614`; `OpenGLManager.cpp:533` | belongs to another task — rendering worker |
| FXAA post-processing (2079) | Applies Fast Approximate Anti-Aliasing as a screen-space pass... Takes effect immediately. | `opengl_fxaa_enabled` | false | `GLCanvas3D.cpp:8637`; `AppConfig.cpp:301-302` | belongs to another task — rendering worker |
| FPS cap (2091) | (0 = unlimited) | `opengl_fps_cap` | `0` unlimited | `GLCanvas3D.cpp:8664`; `AppConfig.cpp:304-315` | belongs to another task — rendering worker |
| Reuse the 3D scene while idle (2103) | Skips redrawing the 3D scene when only the mouse cursor moves... Takes effect immediately. | `opengl_scene_cache` | true | `GLCanvas3D.cpp:8740`; `AppConfig.cpp:318-319` | belongs to another task — rendering worker |
| Skip unchanged frames (2113) | Skips drawing a frame altogether when it would be identical... Takes effect immediately. | `opengl_skip_identical_frames` | true | `GLCanvas3D.cpp:8765`; `AppConfig.cpp:321-322` | belongs to another task — rendering worker |
| Show FPS overlay (2124) | Displays rendering counts in the top-right corner of the viewport... | `opengl_show_fps_overlay` | false | `GLCanvas3D.cpp:8677`; `AppConfig.cpp:329-330` | belongs to another task — rendering worker |
| Show render timings (2133) | Displays how many milliseconds each part of a frame that redraws the 3D scene takes... | `opengl_show_render_timings` | false | `GLCanvas3D.cpp:8735`; `AppConfig.cpp:332-333` | belongs to another task — rendering worker |
| 3D scene benchmark (2144) | Replaces the current project with the OrcaSliced Combo, then measures the frame rate and render timings... | (action) | — | `SceneBenchmark.cpp` | belongs to another task — rendering worker |

## G-code Preview rows outside the cited line block (already in the dialog)

| Row / label (source line) | Tooltip | Key | Default | Effect (`src/slic3r`) | Status |
|---|---|---|---|---|---|
| Default view type (2163) | The color scheme the sliced preview opens with... | `preview_default_view_type` | `auto` | `GCodeViewer.cpp:1243-1282`; `state/gcodeExport.ts:56` | has it — `PreferencesDialog.tsx:345`; `state/gcodeExport.ts:56` |
| Dim lower layers (2173) | When scrubbing the layer slider in the sliced preview, render the layers below the current one darkened... | `preview_dim_previous_layers` | false | `GCodeViewer.cpp:1387`; `preview/PreviewPage.tsx:77` | has it — `PreferencesDialog.tsx:365`; `preview/PreviewPage.tsx:77` |
| Dimmed layer brightness (2180) | How brightly the dimmed layers are rendered when "Dim lower layers" is enabled... | `preview_dim_previous_layers_brightness` | `40` % (0-99) | `GCodeViewer.cpp:1388`; `preview/PreviewPage.tsx:78` | has it — `PreferencesDialog.tsx:368`; `preview/PreviewPage.tsx:78` |
| Translucent filaments (2202) | Draw the toolpaths of filaments whose color is partly transparent as see-through... | `preview_translucent_filaments` | true | `GCodeViewer.cpp:1389`; `preview/PreviewPage.tsx:79` | has it — `PreferencesDialog.tsx:393`; `preview/PreviewPage.tsx:79` |

Online, Associate and Developer rows are outside the cited 1695-2150 block; they
need a cloud account, desktop OS integration or native development tooling, so
they are not browser preferences here.

## Add list before step e

- Auto backup (`backup_switch`, `backup_interval`, default true/10 s).
- Maximum recent files (`max_recent_count`, default 18).
- Add STL/STEP files to recent files list (`recent_models`, default false).
- Keyboard shortcuts Preferences row (opens the existing read-only dialog).

Already added in slices a, b and d: Auto slice after changes
(`auto_slice_after_change`, `auto_slice_change_delay_seconds`), Show options
when adding a primitive (`enable_primitive_size_dialog`), Remember last print
action (`remember_print_action`, `last_print_action`).

## Auto slice after changes

`auto_slice_after_change` and `auto_slice_change_delay_seconds` follow
`Plater::priv::schedule_auto_reslice_if_needed` (`Plater.cpp:11164-11238`):
the setting is on, the Preview page is shown (`is_preview_shown`), the model has
objects and the current plate has at least one printable instance
(`has_printable_instances`). The source calls it from `Plater::on_config_change`
(`Plater.cpp:21816`) and from renaming a plate whose name is used in the G-code
file name (`Plater.cpp:24071`). The browser watches the config edits (preset
selection, process/printer/filament drafts, overrides and plate names), not
file, scene or current-plate changes. A positive delay is one restartable
timer, so quick edits start one slice; delay 0 queues one call after the edit
event. A validation error blocks the automatic slice. **One difference:** the
native code stops a running background slice and restarts it
(`Plater.cpp:11180-11184`, `:13593-13595`); the browser worker cannot abort a
running slice, so the page marks it for restart and waits for it to stop before
scheduling the new slice.
