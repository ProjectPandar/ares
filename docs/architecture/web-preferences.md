# Browser Preferences dialog (OrcaSlicer 2.5.5)

Source boundary: `slic3r/GUI/Preferences.cpp` (`PreferencesDialog::create_items`, starting at line 1695),
`libslic3r/AppConfig.cpp` (`AppConfig::set_defaults`), and the readers listed in **Effect**.
The dialog has the tabs General, Control, Graphics, Online, Associate (Windows), Developer.
Classes: **(a)** already stored in the browser's `StoredConfig` (`web/app/src/state/persistence.ts`);
**(b)** the browser has the function but it always works one way (the preference is not stored/wired yet);
**(c)** the function is absent from the browser and is left out of the dialog.

## Already stored browser preferences outside `PreferencesDialog` (class a)

| Page / group | Text | Key | Default | Effect (`file:line`) | Class |
|---|---|---|---|---|---|
| App / View | Theme (dark/light) | `dark_color_mode` / stored `theme` | light (`0`) | `web/app/src/shell/Shell.tsx:58-61`; `state/persistence.ts:48`, `actions.ts:58-61`; `GLCanvas3D.cpp:1757` | (a) browser stores `theme` (dark default, Shell `data-theme`) |
| App / Mode | Simple/Advanced/Expert | `user_mode` | simple | `web/app/src/state/actions.ts:63-66`; `persistence.ts:49`; `GUI_App.cpp:7775-7802` | (a) browser stores `mode` |
| Preview | Show G-code window | `show_gcode_window` | true | `web/app/src/state/previewActions.ts:38-43`; `preview/PreviewPage.tsx:81,201`; `AppConfig.cpp:397-398` | (a) browser stores `gcodeWindow` |
| Arrange | Arrange settings | `arrange` section (each `arrange_settings` key) | native plater defaults | `web/app/src/state/arrange.ts:35-91`; `persistence.ts:65-66`; `GLCanvas3D.cpp:1526-1561` | (a) browser stores `arrange` |
| Filament map | Preferred filament map mode | `prefered_filament_map_mode` | Auto For Flush | `web/app/src/state/extruders.ts:14,60`; `persistence.ts:63-84`; `AppConfig.cpp:566-570` | (a) browser stores `preferredFilamentMapMode` |
| General / Project | STEP importing values | `linear_deflection`, `angle_deflection`, `is_split_compound` | `0.003`, `0.5`, `false` | `web/app/src/state/stepImport.ts:10-46`; `persistence.ts:69-71`; `AppConfig.cpp:700-708` | (a) browser stores `stepImport` |
| Developer / Experimental | Keep painted feature after mesh change | `keep_painting` | false | `web/app/src/state/persistence.ts` `keepPainting` + `keepPaintingAfterMeshChange()`; `Preferences.cpp:2376-2377`; core split/fix paths | (a) that field belongs to the stored config; use it, no second one |

## General

| Page / group | Text | Key | Default | Effect (`file:line`) | Class |
|---|---|---|---|---|---|
| General / Settings | Language | `language` | empty (system/English) | `Preferences.cpp:1697,398-520`; `GUI_App.cpp:72-74` | (c) no translation/UI language bundles in the browser |
| General / Settings | Units | `use_inches` | `0` (Metric) | `Preferences.cpp:1701`; `GCodeViewer.cpp:3484,4089`; `web/app/src/state/units.ts` | (a) shared `StoredConfig.useInches`; Units dialog and fields wired |
| General / Settings | Default page | `default_page` | `0` (Home) | `Preferences.cpp:1705`; `GUI_App.cpp:8884`; `web/app/src/shell/Shell.tsx:1` (Prepare is startup route) | no meaning in browser: no Home page exists, Prepare is the only start route; left out |
| General / Settings | Enable dark Mode | `dark_color_mode` | `0` | `Preferences.cpp:1709,1005-1050`; `GLCanvas3D.cpp:1757`; `web/app/src/shell/Shell.tsx:58-61` | (a) browser stores `theme` instead (general row above) |
| General / Settings | Allow only one OrcaSlicer instance | `single_instance` | false | `Preferences.cpp:1713-1722`; `GUI_App.cpp:9686` | (c) browser tabs are independent; single-instance is desktop process behavior |
| General / Settings | Show splash screen | `show_splash_screen` | true | `Preferences.cpp:1723`; `GUI_App.cpp:3468`; `AppConfig.cpp:509` | (c) browser has no splash screen |
| General / Settings | Use window buttons on left side | `window_buttons_on_left` | false | `Preferences.cpp:1727`; `BBLTopbar.cpp:253`; `AppConfig.cpp:718` | (c) browser has no desktop window titlebar |
| General / Settings | Render on the discrete GPU | `prefer_discrete_gpu` | false | `Preferences.cpp:1731-1740`; `AppConfig.cpp:721` | (c) browser WebGL GPU choice is the browser/OS's |
| General / Settings | Downloads folder | `download_path` | empty | `Preferences.cpp:1744,1265-1300`; `GUI_App.cpp:2698` | (c) browser downloads are managed by the browser |
| General / Project | Load behavior | `project_load_behaviour` | `ask_when_relevant` | `Preferences.cpp:1752`; `AppConfig.hpp:22-26`; `web/app/src/shell/ThreeMfImportDialog.tsx:1-58`; `state/preferenceActions.ts` | (b) wired: dialog asks through `ThreeMfImportDialog`; preference stored in `StoredConfig.preferences` |
| General / Project | Auto backup | `backup_switch`, `backup_interval` | true, `10` sec | `Preferences.cpp:1755,881-1004`; `MainFrame.cpp:786-788`; `AppConfig.cpp:645-650` | (c) no project backup timer in the browser |
| General / Project | Maximum recent files | `max_recent_count` | `18` | `Preferences.cpp:1758-1764`; `MainFrame.cpp:448`; `AppConfig.cpp:629` | (c) no recent-file menu |
| General / Project | Add STL/STEP files to recent files list | `recent_models` | `0` | `Preferences.cpp:1765`; `Plater.cpp:19104,19127`; `AppConfig.cpp:633` | (c) no recent-file menu |
| General / Project | Don't warn when loading 3MF with modified G-code | `no_warn_when_modified_gcodes` | false | `Preferences.cpp:1768`; `Plater.cpp:9590-9622`; `docs/architecture/web-project-preset-warning.md`; `web/app/src/state/preferences.ts`; `shell/ProjectPresetWarningDialog.tsx` | (b) wired: suppresses the open-time Modified G-code / Customized Preset question; the dialog's Don't show again checkbox writes the same preference |
| General / Project | Show options when importing STEP file | `enable_step_mesh_setting` | true | `Preferences.cpp:1771-1776`; `Plater.cpp:9837`; `GUI_ObjectList.cpp:2461`; `web/app/src/state/stepImport.ts:1-46`; `shell/StepMeshDialog.tsx:31-176` | (b) wired: false imports with saved STEP defaults; dialog toggle stored |
| General / Project | STEP importing: linear deflection | `linear_deflection` | `0.003` mm | `Preferences.cpp:1777`; `Plater.cpp:9806`; `web/app/src/state/stepImport.ts:18-46` | (a) stored in `stepImport` |
| General / Project | STEP importing: angle deflection | `angle_deflection` | `0.5` | `Preferences.cpp:1780`; `Plater.cpp:9808`; `web/app/src/state/stepImport.ts:18-46` | (a) stored in `stepImport` |
| General / Project | STEP importing: Split into multiple objects | `is_split_compound` | false | `Preferences.cpp:1783-1785`; `Plater.cpp:9810`; `web/app/src/state/stepImport.ts:18-46` | (a) stored in `stepImport` |
| General / Project | Quality level for Draco export | `drc_bits` | `0` (lossless) | `Preferences.cpp:1786-1794`; `Plater.cpp:20161-20163`; `Format/DRC.hpp:6-9` | (c) no Draco export UI in the browser |
| General / Project | Store full source file paths in projects | `export_sources_full_pathnames` | false | `Preferences.cpp:1795-1802`; `Plater.cpp:16376,19960`; `web/app/src/state/saveProject.ts` | no meaning in browser: File API has no absolute source paths; saved projects store filenames only; left out |
| General / Preset | Remember printer configuration | `remember_printer_config` | true | `Preferences.cpp:1805`; `Tab.cpp:7784`; `web/app/src/state/presetPersistence.ts:67` | (b) wired: false keeps the current compatible process/filaments on printer change |
| General / Preset | Group user filament presets | `group_filament_presets` | `1` (None) | `Preferences.cpp:1808-1816`; `PresetComboBoxes.cpp:1489`; `web/app/src/sidebar/filamentGroups.ts:48-80` | (b) wired: All (Custom) / None / By type / By vendor |
| General / Preset | Optimize filaments area height for... | `filaments_area_preferred_count` | `10` filaments | `Preferences.cpp:1817-1820`; `Plater.cpp:4323,5479`; `web/app/src/sidebar/FilamentSection.tsx` | no meaning in browser: sidebar is one scrolling column without a separately sized filaments area; left out |
| General / Preset | Show shared profiles notification | `show_shared_profiles_notification` | true | `Preferences.cpp:1821`; `Plater.cpp:13152`; `NotificationManager.cpp:2400` | (c) no cloud/shared-profile notification |
| General / Features | Multi device management | `enable_multi_machine` | false | `Preferences.cpp:1827`; `GUI_App.hpp:397`; `AppConfig.cpp:392` | (c) no multi-device cloud management |
| General / Features | Open the Speed Dial from the keyboard | `enable_speed_dial` | true | `Preferences.cpp:1830-1834`; `GUI_App.cpp:2870-2871`; `MainFrame.cpp` SpeedDial | (c) no Speed Dial/action palette in the browser |
| General / Features | Recent actions | `speed_dial_recent_count` | `5` | `Preferences.cpp:1835-1846`; `AppConfig.hpp:59`; `AppConfig.cpp:1767-1780` | (c) no Speed Dial |
| General / Features | CAD feature (experimental) | `enable_cad_feature` | false | `Preferences.cpp:1847-1852` (`#ifdef SLIC3R_CAD`); `GUI_App.hpp:399`; `AppConfig.cpp:367` | (c) Design/CAD tab is desktop-only |
| General / Plugins | Visible plugin pages | `plugin_pages_visible_count` | `5` | `Preferences.cpp:1865-1876`; `AppConfig.hpp:54`; `AppConfig.cpp:1751-1765` | (c) browser has no plugin pages/tab bar |
| General / (conditional CAD) | Draw mate connectors as a face | `design_connector_face_glyph` | true | `Preferences.cpp:1940-1946`; `AppConfig.cpp:379`; CAD only | (c) CAD absent |
| General / (conditional CAD) | Auto-close sketch loops | `auto_close_sketch_loops` | true | `Preferences.cpp:1949-1957`; `AppConfig.cpp:373-375`; CAD only | (c) CAD absent |

## Control

| Page / group | Text | Key | Default | Effect (`file:line`) | Class |
|---|---|---|---|---|---|
| Control / Behavior | Auto flush after changing... | `auto_calculate_flush` | `all` (`all` / `color change` / `disabled`) | `Preferences.cpp:1893`; `Plater.cpp:6473,6476`; `web/app/src/state/flushingVolumes.ts:97-140` | (b) browser always recalculates all flushing volumes; no setting |
| Control / Behavior | Auto arrange plate after cloning | `auto_arrange` | true | `Preferences.cpp:1896`; `CloneDialog.cpp:58`; `Plater.cpp:19390`; `web/app/src/sidebar/CloneDialog.tsx:12-19`; `state/clipboard.ts:139-151` | (b) clone dialog checkbox always defaults on; preference not stored |
| Control / Behavior | Show options when adding a primitive | `enable_primitive_size_dialog` | true | `Preferences.cpp:1899-1903`; `GUI_ObjectList.cpp:2591-2596` | open: browser has no add-primitive flow yet; left out |
| Control / Slicing | Auto slice after changes | `auto_slice_after_change`, `auto_slice_change_delay_seconds` | false, `1` sec | `Preferences.cpp:1906-1912,946-1004`; `Plater.cpp:11167,11208,11233`; browser slices only on explicit action (`state/actions.ts:260-285`) | (c) no automatic re-slice timer in the browser |
| Control / Slicing | Remove mixed temperature restriction | `enable_high_low_temp_mixed_printing` | false | `Preferences.cpp:1912`; `Plater.cpp:11466,22973`; `crates/ares-core/src/print/validate/mixed_temperature.rs:1-120` | (b) browser validation always enforces the restriction |
| Control / Slicing | Remember last print action | `remember_print_action` | false | `Preferences.cpp:1915`; `MainFrame.cpp:2290,2298`; `web/app/src/shell/TopBar.tsx:164-181` | open: output action is fixed to Export G-code; remembering last print action not wired yet |
| Control / Camera | Camera style | `camera_navigation_style` | `0` (Default) | `Preferences.cpp:1922-1927`; `GLCanvas3D.cpp:5694`; `web/app/src/viewport/Viewport.ts:97-108` | (b) browser uses one OrbitControls style (no Touchpad style) |
| Control / Camera | Orbit speed multiplier | `camera_orbit_mult` | `1.0` (0.05-2.0) | `Preferences.cpp:1925,791-838`; `GLCanvas3D.cpp:5395`; `web/app/src/viewport/Viewport.ts:345` | (b) fixed orbit sensitivity |
| Control / Camera | Zoom to mouse position | `zoom_to_mouse` | false | `Preferences.cpp:1928`; `GLCanvas3D.cpp:4649`; `web/app/src/viewport/Viewport.ts:369-374` | (b) zoom always scales about the controls target |
| Control / Camera | Use free camera | `use_free_camera` | false | `Preferences.cpp:1931`; `GLCanvas3D.cpp:5409`; `Camera.cpp:393`; `web/app/src/viewport/Viewport.ts:97` | (b) browser has constrained orbit only |
| Control / Camera | Reverse mouse zoom | `reverse_mouse_wheel_zoom` | false | `Preferences.cpp:1934`; `GLCanvas3D.cpp:4647`; `web/app/src/viewport/Viewport.ts:145-147,369-374` | (b) wheel direction fixed |
| Control / Camera | Left Mouse Drag | `left_mouse_drag_action` | `2` (Rotate) | `Preferences.cpp:1960`; `GLCanvas3D.cpp:5112`; `web/app/src/viewport/Viewport.ts:97-108` | (b) left drag always rotates |
| Control / Camera | Middle Mouse Drag | `middle_mouse_drag_action` | `1` (Pan) | `Preferences.cpp:1962`; `GLCanvas3D.cpp:5113`; `web/app/src/viewport/Viewport.ts:97-108` | (b) middle drag always pans |
| Control / Camera | Right Mouse Drag | `right_mouse_drag_action` | `1` (Pan) | `Preferences.cpp:1964`; `GLCanvas3D.cpp:5114`; `web/app/src/viewport/Viewport.ts:97-108` | (b) right drag fixed to pan |
| Control / Keyboard | Keyboard shortcuts | (action; opens `ShortcutsDialog`) | — | `Preferences.cpp:1970-1975`; `Shortcuts.cpp:63-69`; `web/app/src/shell/ShortcutsDialog.tsx:78` | (b) read-only shortcut dialog exists; no shortcut editing |
| Control / Clear my choice on... | Unsaved projects | `save_project_choise` | empty (ask) | `Preferences.cpp:1978-1982`; `Plater.cpp:19276-19282` | (b) no stored unsaved-project choice; browser save flow fixed |
| Control / Clear my choice on... | Unsaved presets | `save_preset_choise` | empty (ask) | `Preferences.cpp:1983-1987`; `UnsavedChangesDialog.cpp:917` | (b) no stored unsaved-preset choice; flow fixed |
| Control / Clear my choice on... | Synchronizing printer preset | `sync_after_load_file_show_flag` | empty/unset | `Preferences.cpp:1988-1991`; `Plater.cpp:10172-10176` | (b) no cloud preset sync flow; no stored choice |

## Graphics

| Page / group | Text | Key | Default | Effect (`file:line`) | Class |
|---|---|---|---|---|---|
| Graphics / General | Smooth normals | `opengl_phong_smooth_normals` | false | `Preferences.cpp:2007-2012`; `GLModel.cpp:448`; `web/app/src/viewport/models.ts` (Three geometry normals) | (b) fixed renderer normals; no preference |
| Graphics / Realistic View | Phong shading | `opengl_realistic_phong` | true | `Preferences.cpp:2018-2022`; `GLCanvas3D.cpp:9779`; `AppConfig.cpp:338-339` | (c) WebGL viewport has no realistic Phong shading |
| Graphics / Realistic View | Enable in Preview | `opengl_realistic_preview` | false | `Preferences.cpp:2025-2031`; `GLCanvas3D.cpp:8646`; `AppConfig.cpp:341-342` | (c) realistic view absent |
| Graphics / Realistic View | SSAO ambient occlusion | `opengl_phong_ssao` | false | `Preferences.cpp:2034-2037`; `GLCanvas3D.cpp:8654,9795`; `AppConfig.cpp:354-355` | (c) SSAO absent |
| Graphics / Realistic View | Shadows | `opengl_realistic_shadows` | `off` (unless old basic shadows) | `Preferences.cpp:2047-2052`; `GLCanvas3D.cpp:8693`; `AppConfig.cpp:347-349` | (c) cast-shadow modes absent |
| Graphics / Realistic View | Glossy toolpaths | `opengl_realistic_gloss` | true | `Preferences.cpp:2055-2060`; `GLCanvas3D.cpp:10098`; `AppConfig.cpp:250-251` | (c) realistic-view gloss absent |
| Graphics / Anti-aliasing | MSAA Multiplier | `opengl_antialiasing_samples` | `4` | `Preferences.cpp:2066-2077`; `3DScene.cpp:614`; `OpenGLManager.cpp:533`; `web/app/src/viewport/sharedGl.ts:33` | (b) WebGL antialias is a fixed boolean (no sample count preference) |
| Graphics / Anti-aliasing | FXAA post-processing | `opengl_fxaa_enabled` | false | `Preferences.cpp:2079-2084`; `GLCanvas3D.cpp:8637`; `AppConfig.cpp:301-302` | (c) no FXAA pass in browser |
| Graphics / FPS | FPS cap | `opengl_fps_cap` | `0` (unlimited) | `Preferences.cpp:2091-2101`; `GLCanvas3D.cpp:8664`; `AppConfig.cpp:304-315` | (c) browser uses requestAnimationFrame; no cap |
| Graphics / FPS | Reuse the 3D scene while idle | `opengl_scene_cache` | true | `Preferences.cpp:2103-2110`; `GLCanvas3D.cpp:8740`; `AppConfig.cpp:318-319` | (c) no scene-cache mode |
| Graphics / FPS | Skip unchanged frames | `opengl_skip_identical_frames` | true | `Preferences.cpp:2113-2121`; `GLCanvas3D.cpp:8765`; `AppConfig.cpp:321-322` | (c) no frame-skip mode |
| Graphics / FPS | Show FPS overlay | `opengl_show_fps_overlay` | false | `Preferences.cpp:2124-2132`; `GLCanvas3D.cpp:8677`; `AppConfig.cpp:329-330` | (c) no FPS overlay |
| Graphics / FPS | Show render timings | `opengl_show_render_timings` | false | `Preferences.cpp:2133-2141`; `GLCanvas3D.cpp:8735`; `AppConfig.cpp:332-333` | (c) no render-timing overlay |
| Graphics / FPS | 3D scene benchmark | (action) | — | `Preferences.cpp:2144-2151`; `SceneBenchmark.cpp` | (c) no benchmark command |
| Graphics / G-code Preview | Default view type | `preview_default_view_type` | `auto` | `Preferences.cpp:2163-2172`; `GCodeViewer.cpp:1243-1282`; `web/app/src/state/store.ts:87-88,258` (`viewType: "FeatureType"`) | (b) browser always opens Line Type; no stored default/last view |
| Graphics / G-code Preview | Dim lower layers | `preview_dim_previous_layers` | false | `Preferences.cpp:2173-2179`; `GCodeViewer.cpp:1387`; `web/app/src/preview/LayerSlider.tsx` / toolpath colors (no dim) | (b) browser always full-brightness visible layers |
| Graphics / G-code Preview | Dimmed layer brightness | `preview_dim_previous_layers_brightness` | `40` % (0-99) | `Preferences.cpp:2180-2201`; `GCodeViewer.cpp:1388`; `web/app/src/preview` | (b) no dim brightness; fixed rendering |
| Graphics / G-code Preview | Translucent filaments | `preview_translucent_filaments` | true | `Preferences.cpp:2202-2207`; `GCodeViewer.cpp:1389`; `web/app/src/viewport/segmentShader.ts` | (b) browser has one filament alpha behavior; no preference |

## Online

| Page / group | Text | Key | Default | Effect (`file:line`) | Class |
|---|---|---|---|---|---|
| Online / Connection | Login region | `region` | empty (Asia-Pacific) | `Preferences.cpp:2223,591-669`; `WebGuideDialog.cpp:763,792` | (c) no Orca cloud login/region |
| Online / Connection | Stealth mode | `stealth_mode` | false | `Preferences.cpp:2226`; `GUI_App.cpp:5600`; `AppConfig.cpp:482` | (c) no cloud features to disable |
| Online / Connection | Hide login side panel | `hide_login_side_panel` | false | `Preferences.cpp:2229`; `WebGuideDialog.cpp`/home webview | (c) no login/home webview |
| Online / Connection | Network test | (action) | — | `Preferences.cpp:2232-2237`; `NetworkTestDialog` | (c) no network test dialog |
| Online / Cloud Providers | Enable Bambu Cloud | cloud provider list (`bbl` etc.) | false | `Preferences.cpp:2241,1301-1327`; `AppConfig.cpp` cloud provider API | (c) no cloud providers |
| Online / Update & sync | Check for stable updates only | `check_stable_update_only` | false | `Preferences.cpp:2247`; `GUI_App.cpp:6656`; `AppConfig.cpp:504` | (c) no update checker |
| Online / Update & sync | Auto sync user presets (Printer/Filament/Process) | `sync_user_preset` | false | `Preferences.cpp:2250`; `AppConfig.cpp:585`; `CreatePresetsDialog.cpp:3549` | (c) no cloud preset sync |
| Online / Update & sync | Filament sync mode | `sync_ams_filament_mode` | `0` (Filament & Color) | `Preferences.cpp:2258-2264`; `Plater.cpp:6424`; `SyncAmsInfoDialog.cpp:3369` | (c) no AMS/cloud sync |
| Online / Update & sync | Update built-in presets automatically. | `sync_system_preset` | true | `Preferences.cpp:2265`; `GUI_App.cpp:1150`; `AppConfig.cpp:641` | (c) no preset updater |
| Online / Update & sync | Use encrypted file for token storage | `use_encrypted_token_file` | true on Linux, false elsewhere | `Preferences.cpp:2268-2273`; `AppConfig.cpp:496-500` | (c) no desktop token store |
| Online / Bambu network plug-in | Enable Bambu network plug-in | `installed_networking` | false | `Preferences.cpp:2276`; `AppConfig.cpp:713` | (c) no native network plug-in |
| Online / Bambu network plug-in | Network plug-in version | `network_plugin_version` | latest available | `Preferences.cpp:2279,1329-1444`; `AppConfig.cpp` network version API | (c) no native network plug-in |

## Associate (Windows-only in upstream)

| Page / group | Text | Key | Default | Effect (`file:line`) | Class |
|---|---|---|---|---|---|
| Associate / Associate files | Associate 3MF files to OrcaSlicer | `associate_3mf` | false | `Preferences.cpp:2317`; `AppConfig.cpp:154`; `GUI_App.cpp` associate_files | (c) OS file association is desktop-only |
| Associate / Associate files | Associate DRC files to OrcaSlicer | `associate_drc` | false | `Preferences.cpp:2320`; `AppConfig.cpp:156` | (c) OS file association |
| Associate / Associate files | Associate STL files to OrcaSlicer | `associate_stl` | false | `Preferences.cpp:2323`; `AppConfig.cpp:158` | (c) OS file association |
| Associate / Associate files | Associate STEP files to OrcaSlicer | `associate_step` | false | `Preferences.cpp:2326`; `AppConfig.cpp:160` | (c) OS file association |
| Associate / Web links | Associate prusaslicer:// | URL scheme `prusaslicer` | not registered | `Preferences.cpp:1450-1490,2332`; Windows registry | (c) OS URL scheme association absent |
| Associate / Web links | Associate bambustudio:// | URL scheme `bambustudio` | not registered | `Preferences.cpp:2335`; Windows registry | (c) OS URL scheme association absent |
| Associate / Web links | Associate cura:// | URL scheme `cura` | not registered | `Preferences.cpp:2338`; Windows registry | (c) OS URL scheme association absent |

## Developer

| Page / group | Text | Key | Default | Effect (`file:line`) | Class |
|---|---|---|---|---|---|
| Developer / Settings | Developer mode | `developer_mode` | false | `Preferences.cpp:2357`; `AppConfig.cpp:453`; `GUI_App.cpp` update_mode | (b) browser has no developer mode branch; always normal preset UI |
| Developer / Settings | Skip AMS blacklist check | `skip_ams_blacklist_check` | false | `Preferences.cpp:2360`; AMS sync compatibility checks | (c) no AMS blacklist filter |
| Developer / Settings | Show unsupported presets | `show_unsupported_presets` | false | `Preferences.cpp:2363`; `Plater.cpp` sidebar update_presets; `web/app/src/state/presets.ts:95-158` | (b) browser always filters to compatible presets |
| Developer / Settings | Export statistics with G-code | `export_statistics` | false | `Preferences.cpp:2366-2372`; `Plater.cpp` export; `crates/ares-core/src/slicer_context.rs:331`; `web/app/src/state/gcodeExport.ts` | (b) browser always exports plain G-code with no statistics sidecar |
| Developer / Experimental | Keep painted feature after mesh change | `keep_painting` | false | `Preferences.cpp:2376-2377`; `web/app/src/state/persistence.ts` `keepPainting`/`keepPaintingAfterMeshChange()`; `fixModel.ts`/`platerOps.ts` | (a) that field belongs to the stored config; use it, do not add another field |
| Developer / Experimental | Use printer agents instead of print hosts | `use_printer_agents` | false | `Preferences.cpp:2379-2384`; `AppConfig.cpp:727`; `Plater.cpp:3859` | (c) no printer plug-in agent route in browser |
| Developer / Storage | Allow Abnormal Storage | `allow_abnormal_storage` | false | `Preferences.cpp:2388`; `AppConfig.cpp:488` | (c) no printer storage-card management |
| Developer / Log Level | Log Level | `log_severity_level` | `info` | `Preferences.cpp:2394,671-697`; `AppConfig.cpp:465` | (c) browser console logging has no level setting |
| Developer / Debug | Enable SSL(MQTT) | `enable_ssl_for_mqtt` | true | `Preferences.cpp:2430-2451`; `AppConfig.cpp:459` | (c) no cloud/network client |
| Developer / Debug | Enable SSL(FTP) | `enable_ssl_for_ftp` | true | `Preferences.cpp:2430-2451`; `AppConfig.cpp:462` | (c) no cloud/network client |
| Developer / Debug | Internal developer mode | `internal_developer_mode` | false | `Preferences.cpp:2454`; `AppConfig.cpp:468` | (c) no internal developer mode/log window |
| Developer / Debug | Host Setting (DEV/QA/PRE/Product host) | `iot_environment` | `3` (Product) | `Preferences.cpp:2456-2555`; `AppConfig.cpp:666` | (c) no cloud host selection |

## Wired slices and original behaviour

- **Dialog**: `web/app/src/shell/PreferencesDialog.tsx`, opened from the top Menu > Preferences (Ctrl+P (Cmd+, on Apple) since `Shortcuts.cpp:37/43,164`, `MainFrame.cpp:3634`), with original left-tab pages and groups; only stored or wired controls are shown. Values write `StoredConfig.preferences` through `state/preferenceActions.ts`; `state/preferences.ts` validates each present key so older records keep their values.
- **`auto_calculate_flush`** (`Preferences.cpp:1890-1893`, labels All / Color / None, values `all` / `color change` / `disabled`, default `all`, `AppConfig.cpp:536-538`): All recalculates every slot on a printer change (`Plater.cpp:13035-13036`), the picked slot on a filament preset change (`13178-13179`), colours (`14134-14136`), support-filament toggles (`13037`), nozzle volume type and long-retraction options (`Tab.cpp:2554,2568,2607`). Color recalculates only on colour changes (`14134`, `!= "disabled"`); None never recalculates automatically. The Flushing volumes dialog's Re-calculate and OK still work in every mode. Browser: `presets.ts` gates printer/filament recalculations on `all`; `filamentColours.ts` sends `colour` for All/Color and `colour_keep_flush` for None (`plater/physical_slots.rs`, `slot_colour.rs`).
- **`auto_arrange`** (`Preferences.cpp:1896`, default true, `AppConfig.cpp:512-513`): CloneDialog reads it for its checkbox default and arranges after cloning only when checked (`CloneDialog.cpp:56-58,104-108`). Browser: `sidebar/CloneDialog.tsx` initial state from `preferences.autoArrange`.
- **`project_load_behaviour`** (`Preferences.cpp:1752`, default `ask_when_relevant`, `AppConfig.hpp:22-26`): `load_all` opens a 3MF as a project without a dialog (`Plater.cpp:19003,19021-19024`); `always_ask` always shows ProjectDropDialog and Cancel aborts (`18991-19000`); `load_geometry_only` loads geometry only without a dialog (`18988-18889,19026-19029`); `ask_when_relevant` asks only on a non-empty plate (`19016`) and otherwise opens the project. Browser: `preferenceActions.ts` `threeMfLoadAction`, used by File Import/drop (`importing = true`) and Open Project (`importing = false`, `Plater.cpp:16262-16266`).
- **`enable_high_low_temp_mixed_printing`** (`Preferences.cpp:1912`, default false, `AppConfig.cpp:552-554`): false enables Print's mixed-temperature compatibility check (`Print::set_check_multi_filaments_compatibility(true)`, `Plater.cpp:11466`), so incompatible used nozzles fail validation; true disables the check, so the same combination slices and only the warning is kept (`mixed_temperature.rs:54-65`). Browser: `ProfileSliceOptions.allow_mix_temp` and `PlaterSession.slice` option pass to `SlicerContext::with_allow_mix_temp`.
- **`preview_default_view_type`** (`Preferences.cpp:2163-2172`, default `auto`, `AppConfig.cpp:272-273`): fixed names choose that view; `auto` chooses Filament for multi-material and Line Type for single material; `last` restores `preview_last_view_type` (written when the view combo changes, `GCodeViewer.cpp:4428-4433`) or Line Type if unknown; the default is re-applied only when its key changes (`1286-1307`). Browser: `preview/viewTypes.ts`, `state/gcodeExport.ts`, `state/previewActions.ts`.

### Open (not shown in the dialog until wired)

- Graphics / G-code Preview: `preview_dim_previous_layers`, `preview_dim_previous_layers_brightness`, `preview_translucent_filaments`.
- Control / Camera: `camera_navigation_style`, `camera_orbit_mult`, `zoom_to_mouse`, `use_free_camera`, `reverse_mouse_wheel_zoom`, `left_mouse_drag_action`, `middle_mouse_drag_action`, `right_mouse_drag_action`.
- Control / Behavior, Slicing and General / Preset, Project `b` items still one-way: `enable_step_mesh_setting`, `enable_primitive_size_dialog`, `remember_print_action`, `remember_printer_config`, `group_filament_presets`, `filaments_area_preferred_count`, `use_inches`, `default_page`, `export_sources_full_pathnames`.
- `keep_painting`: field is `StoredConfig.keepPainting` (`keepPaintingAfterMeshChange()`), wired there to Fix Model; this branch has no Fix Model path, so no switch is shown yet.

## Units (`use_inches`)

One stored value: top-level `StoredConfig.useInches` (`persistence.ts`) that the Measure and Assemble tools read. The General / Settings Units combobox is a second place to write it. Original fields following it:
- `GizmoObjectManipulation` (`GizmoObjectManipulation.cpp:206-216,497-498`): Position and Size (move/size) display `mm_to_in` and commit `in_to_mm`; Rotate stays degrees and Scale stays percent.
- `GLGizmoCut3D` (`GLGizmoCut.cpp:298-299,611-627,2557-2563`): Cut position, cut Size line, and connector Depth/Size fields; browser CutPanel has Cut position and Size.
- `GLGizmoMeasure` / Assemble (`GLGizmoMeasure.cpp:1271-1274,2151-2152,2257`; the Measure and Assemble tools): measured distances and units through the same stored key.
- `GCodeViewer` (`GCodeViewer.cpp:3484,3571-3572,4089,4358-4388,4501-4502,5544`): legend/estimation filament lengths in inches and weights in oz, role usage, travel distances, ColorPrint legend, Statistics of All Plates; wired in browser legend and `all_plates_stats`.
- Also in upstream: `GLGizmoEmboss`/`GLGizmoSVG` (not present in this browser base), Plater object info tooltip (`Plater.cpp:23792`), SelectMachine/Send pages (cloud pages).

`Load Geometry Only` in the browser currently replaces the scene instead of adding the geometry to the current plate; upstream `Plater::open_3mf_file` takes an `"Import Object"` snapshot and calls `load_files(..., LoadModel)` (`Plater.cpp:19026-19029`). That gap is closed by TODO 721, not by this preference.
