# Web keyboard shortcuts

The browser shortcut system ports OrcaSlicer 2.5.5's `ShortcutRegistry`, `KeyChord` and `KBShortcutsDialog` (docs/architecture/web-preferences.md follows the same source-cited rewrite rule). The registry keeps all 98 rows of `OrcaSlicer/src/slic3r/GUI/Shortcuts.cpp` metadata; UI rows appear only when an action exists (see §Actions and the Gap list).

## Source table and verification

- `web/scripts/shortcuts-source.mjs` parses `Shortcuts.cpp` (id, config key, description, section, contexts, default chord on Windows/Linux and macOS, repeatable, modifier variants). It reads the `#ifdef __APPLE__` block for the five platform-dependent default constants (Preferences, Delete Selected, TabNext, TabPrevious, Mouse3DSettings), expands `CANVAS` to `Plater + Preview`, and resolves the section table (`Shortcuts.cpp:193-215`).
- `web/scripts/extract-shortcuts.mjs` writes the generated metadata `web/app/src/shortcuts/shortcutTable.ts` from the source checkout. Do not hand-edit that file. Canonical chords use `Ctrl+` for `wxMOD_CONTROL` on every platform (so a macOS stored chord is still `Ctrl+...`); `RawCtrl+` is the physical Control key on macOS; display converts Ctrl to ⌘ and Alt to ⌥ on macOS.
- A unit test reads the original `Shortcuts.cpp` directly (not a second hand-written copy), compares every generated entry field for all 98 rows, and checks the Gap list below. Every source row must be either an implemented action or in the Gap list; a row in neither, in both, or a duplicate fails. The gap list is the authoritative record of rows whose action does not exist in the browser yet.
- Existing rules and sources are documented in the 2.5.5 files: `Shortcuts.cpp/.hpp`, `KeyChord.cpp/.hpp`, `KBShortcutsDialog.cpp/.hpp`, callers `MainFrame.cpp:846-987`, `GLCanvas3D.cpp:4172,4213-4407,4529`, `GLGizmosManager.cpp:1124-1127`, `GUI_ObjectList.cpp:1874-1930`, `Preferences.cpp:1967-1974`.

## KeyChord event field rules

- Modifier state comes from the browser event: on macOS `event.metaKey` is `wxMOD_CONTROL` (Ctrl/Cmd in the table and ⌘ in display) and `event.ctrlKey` is `RawCtrl` (physical Control, ⌃); elsewhere `event.ctrlKey` is Ctrl; `event.shiftKey` and `event.altKey` map to Shift and Alt/Option.
- `fromKeyboardEvent` reads printable characters and named special keys from `event.key` first. When `event.key` is not ASCII (for example a non-Latin layout letter), letters and digits fall back to `event.code` (`KeyA`..`KeyZ`, `Digit0`..`Digit9`) so letter shortcuts still work on those layouts.
- Numpad keys fold to their main-keyboard counterparts: `Numpad0`..`Numpad9` and `NumpadAdd`/`NumpadSubtract` provide digits and the `+`/`-` shortcuts even when `event.key` differs; the same folding covers multiply/divide/decimal/equal/enter as `KeyChord::from_event` does.
- Printable punctuation drops Shift because the produced character already carries it (`?`, `+`, `-`); letters and digits keep Shift. Pure modifier presses and keys outside the bindable set produce no chord. `event.repeat` is compared with the row's repeatable flag by the dispatcher.
- `parseChord`/`formatChord` use the canonical `KeyChord::to_string` form for persistence. `parseChord` accepts aliases (Control/Cmd/Command, Option, Back, Return, Delete, Insert, PageUp/PageDown, Escape) and rejects Shift on printable punctuation. `display` uses platform labels; `editsText`, `isMenuAccelerator` and Windows `isSystemShortcut` (Alt+F4 / Alt+Space) follow `KeyChord.cpp:181-230`.

## Registry

- `ShortcutRegistry` holds overrides over the generated 98-row table. Contexts use bit masks (Global, Plater, Preview, ObjectList, Painting); `match` tries exact lookup and then `modifier_variants` step matching (`Shift`/`Ctrl` added to a stepping binding, combined Shift+Ctrl allowed, exact match wins). `conflicts` finds other bound rows in a shared context (overlap or either Global); `stepOwner` blocks assigning a single Shift/Ctrl step of another stepping row in a shared context, but allows the combined step.
- `bind(id, chord)` stores an override, or removes it when the chord equals the platform default; `null` is an explicit unbound override; `reset` removes one override; `resetAll` removes all; index rebuilds on every change. `load`/save follow AppConfig `[shortcuts]`: only overrides are stored, `"none"` means unbound, malformed/unknown entries are ignored per key, and a Global row cannot load a chord that is not a menu accelerator.
- Browser-owned chords: no hard/preventable sets and no extra capture refusal. The only rule is that the dispatcher calls `preventDefault()` when an action matched and is available. A short browser list is used only to show the note "The browser may use this key itself" on affected rows: Ctrl/Cmd+N, Ctrl/Cmd+T, Ctrl/Cmd+W, Ctrl/Cmd+Shift+N/T/W, Ctrl+Tab, Ctrl+Shift+Tab, F5, Ctrl+Shift+R, Ctrl/Cmd+1..9, Ctrl/Cmd+Shift+I/J/C, F11/F12, Alt+F4, Alt+Space, Cmd+Q. Original default chords stay unchanged.

## Storage

One browser AppConfig store remains `StoredConfig` in `web/app/src/state/persistence.ts` (localStorage `ares.config`, version 1). Add:

```ts
shortcuts?: Partial<Record<string, string>>; // AppConfig config key -> canonical KeyChord string or "none"; absent = default
```

Only customized rows are written; Reset deletes the key. `cleanShortcutOverrides` validates each key independently (unknown keys and invalid chords are dropped without invalidating the surrounding record; Global menu-accelerator rule applies). Old records without the field load with defaults.

## Actions and visibility

- `shortcuts/implemented.ts` lists the row ids that have an action in the browser; `shortcutActions.ts` maps those ids to guards and handlers (typed so a listed id without an action is a compile error). The dialog shows only rows in that list; rows without actions live only in the Gap list below until their action exists.
- Dispatch context: Global first (unless a text field and `editsText`), then Painting only while a painting gizmo is open, then Preview/Plater canvas, and ObjectList for selected object keys. Actions keep the existing guards from the old handlers (ready/loading/slicing checks, current selection, `window.getSelection` copy/cut exception, Tab only from body focus). File-dialog shortcuts (Ctrl+O, Ctrl+I) call the hidden input click synchronously inside the user gesture so the browser does not block the chooser.
- Slice order: A chords/registry/storage; B Global+canvas dispatcher replacing old listeners; C ObjectList/sliders/painting keys plus Move/Rotate selection keys (1 mm, Shift = 1 mm, Ctrl = camera space; 45 degrees; PageUp/PageDown); D editor dialog (pages Global/Prepare/Painting/Objects list/Preview, capture, conflict, reset, unbind, browser note); E registry labels in menus/tooltips plus Ctrl+S, Ctrl+Shift+S, N, D, Ctrl+7, Ctrl+Shift+G.

## Gap list

- `NewProject` (`new_project`) — not wired in the browser yet.
- `OpenProject` (`open_project`) — not wired in the browser yet.
- `SaveProject` (`save_project`) — not wired in the browser yet.
- `SaveProjectAs` (`save_project_as`) — not wired in the browser yet.
- `ImportModel` (`import_model`) — not wired in the browser yet.
- `Publish3mf` (`publish_3mf`) — not wired in the browser yet.
- `SlicePlate` (`slice_plate`) — not wired in the browser yet.
- `ExportSlicedFile` (`export_sliced_file`) — not wired in the browser yet.
- `PrintPlate` (`print_plate`) — not wired in the browser yet.
- `PrintHostQueue` (`print_host_queue`) — not wired in the browser yet.
- `SelectAll` (`select_all`) — not wired in the browser yet.
- `SelectAllPlates` (`select_all_plates`) — not wired in the browser yet.
- `Undo` (`undo`) — not wired in the browser yet.
- `Redo` (`redo`) — not wired in the browser yet.
- `Cut` (`cut`) — not wired in the browser yet.
- `Copy` (`copy`) — not wired in the browser yet.
- `Paste` (`paste`) — not wired in the browser yet.
- `DeleteSelected` (`delete_selected`) — not wired in the browser yet.
- `DeleteAll` (`delete_all`) — not wired in the browser yet.
- `CloneSelected` (`clone_selected`) — not wired in the browser yet.
- `AddInstance` (`add_instance`) — not wired in the browser yet.
- `RemoveInstance` (`remove_instance`) — not wired in the browser yet.
- `TogglePrintable` (`toggle_printable`) — not wired in the browser yet.
- `ToggleAutoDrop` (`toggle_auto_drop`) — not wired in the browser yet.
- `ReloadFromDisk` (`reload_from_disk`) — not wired in the browser yet.
- `Arrange` (`arrange`) — not wired in the browser yet.
- `ArrangePlate` (`arrange_plate`) — not wired in the browser yet.
- `Orient` (`orient`) — not wired in the browser yet.
- `OrientPlate` (`orient_plate`) — not wired in the browser yet.
- `MoveSelectionLeft` (`move_selection_left`) — not wired in the browser yet.
- `MoveSelectionRight` (`move_selection_right`) — not wired in the browser yet.
- `MoveSelectionUp` (`move_selection_up`) — not wired in the browser yet.
- `MoveSelectionDown` (`move_selection_down`) — not wired in the browser yet.
- `RotateSelectionLeft` (`rotate_selection_left`) — not wired in the browser yet.
- `RotateSelectionRight` (`rotate_selection_right`) — not wired in the browser yet.
- `GizmoMove` (`gizmo_move`) — not wired in the browser yet.
- `GizmoRotate` (`gizmo_rotate`) — not wired in the browser yet.
- `GizmoScale` (`gizmo_scale`) — not wired in the browser yet.
- `GizmoFlatten` (`gizmo_flatten`) — not wired in the browser yet.
- `GizmoCut` (`gizmo_cut`) — not wired in the browser yet.
- `GizmoMeshBoolean` (`gizmo_mesh_boolean`) — not wired in the browser yet.
- `GizmoFdmSupports` (`gizmo_fdm_supports`) — not wired in the browser yet.
- `GizmoSeam` (`gizmo_seam`) — not wired in the browser yet.
- `GizmoFuzzySkin` (`gizmo_fuzzy_skin`) — not wired in the browser yet.
- `GizmoMmuSegmentation` (`gizmo_mmu_segmentation`) — not wired in the browser yet.
- `GizmoEmboss` (`gizmo_emboss`) — not wired in the browser yet.
- `GizmoMeasure` (`gizmo_measure`) — not wired in the browser yet.
- `GizmoAssembly` (`gizmo_assembly`) — not wired in the browser yet.
- `GizmoBrimEars` (`gizmo_brim_ears`) — not wired in the browser yet.
- `GizmoDisplacement` (`gizmo_displacement`) — not wired in the browser yet.
- `GoToLayer` (`go_to_layer`) — not wired in the browser yet.
- `LayerSliderUp` (`layer_slider_up`) — not wired in the browser yet.
- `LayerSliderDown` (`layer_slider_down`) — not wired in the browser yet.
- `MovesSliderLeft` (`moves_slider_left`) — not wired in the browser yet.
- `MovesSliderRight` (`moves_slider_right`) — not wired in the browser yet.
- `MovesSliderStart` (`moves_slider_start`) — not wired in the browser yet.
- `MovesSliderEnd` (`moves_slider_end`) — not wired in the browser yet.
- `PaintToolCircle` (`paint_tool_circle`) — not wired in the browser yet.
- `PaintToolSphere` (`paint_tool_sphere`) — not wired in the browser yet.
- `PaintToolFill` (`paint_tool_fill`) — not wired in the browser yet.
- `PaintToolGapFill` (`paint_tool_gap_fill`) — not wired in the browser yet.
- `PaintToolTriangle` (`paint_tool_triangle`) — not wired in the browser yet.
- `PaintToolHeightRange` (`paint_tool_height_range`) — not wired in the browser yet.
- `ViewDefault` (`view_default`) — not wired in the browser yet.
- `ViewTop` (`view_top`) — not wired in the browser yet.
- `ViewBottom` (`view_bottom`) — not wired in the browser yet.
- `ViewFront` (`view_front`) — not wired in the browser yet.
- `ViewRear` (`view_rear`) — not wired in the browser yet.
- `ViewLeft` (`view_left`) — not wired in the browser yet.
- `ViewRight` (`view_right`) — not wired in the browser yet.
- `ViewPlate` (`view_plate`) — not wired in the browser yet.
- `ZoomIn` (`zoom_in`) — not wired in the browser yet.
- `ZoomOut` (`zoom_out`) — not wired in the browser yet.
- `Mouse3DSettings` (`mouse3d_settings`) — not wired in the browser yet.
- `ShowLabels` (`show_labels`) — not wired in the browser yet.
- `ShowCollisionVolumes` (`show_collision_volumes`) — not wired in the browser yet.
- `ShowWireframe` (`show_wireframe`) — not wired in the browser yet.
- `ToggleGcodeWindow` (`toggle_gcode_window`) — not wired in the browser yet.
- `ToggleOneLayerMode` (`toggle_one_layer_mode`) — not wired in the browser yet.
- `ToggleBeltRawGcode` (`toggle_belt_raw_gcode`) — not wired in the browser yet.
- `Preferences` (`preferences`) — not wired in the browser yet.
- `Search` (`search`) — not wired in the browser yet.
- `SwitchView` (`switch_view`) — not wired in the browser yet.
- `CollapseSidebar` (`collapse_sidebar`) — not wired in the browser yet.
- `GoToHome` (`go_to_home`) — not wired in the browser yet.
- `GoToDesign` (`go_to_design`) — not wired in the browser yet.
- `GoToPrepare` (`go_to_prepare`) — not wired in the browser yet.
- `GoToPreview` (`go_to_preview`) — not wired in the browser yet.
- `GoToDevice` (`go_to_device`) — not wired in the browser yet.
- `GoToMultiDevice` (`go_to_multi_device`) — not wired in the browser yet.
- `GoToProject` (`go_to_project`) — not wired in the browser yet.
- `GoToCalibration` (`go_to_calibration`) — not wired in the browser yet.
- `TabNext` (`tab_next`) — not wired in the browser yet.
- `TabPrevious` (`tab_previous`) — not wired in the browser yet.
- `ReloadDevicePage` (`reload_device_page`) — not wired in the browser yet.
- `KeyboardShortcuts` (`keyboard_shortcuts`) — not wired in the browser yet.
- `Quit` (`quit`) — not wired in the browser yet.
- `SpeedDial` (`speed_dial`) — not wired in the browser yet.
