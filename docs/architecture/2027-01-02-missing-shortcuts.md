# Missing keyboard shortcuts (TODO 868)

Source: OrcaSlicer 2.5.5 `Shortcuts.cpp:55-180`, `KBShortcutsDialog.cpp:150-260`,
`MainFrame.cpp:846-987`, `GLCanvas3D.cpp:4240-4407`, `GUI_Factories.cpp:1708-1726`.
Scope: the shortcut rows and small existing actions that Ares can expose without new features;
"Reload from disk" (TODO 869) is excluded. S2 (Show all collision volumes) is a proposal only.

## Command table

| id | default key | context | original behaviour (source) | Ares today | decision |
| --- | --- | --- | --- | --- | --- |
| `NewProject` | Ctrl+N | Global | `MainFrame.cpp:928` calls `Plater::new_project`; File menu action at `MainFrame.cpp:3046-3048`, enabled by `can_start_new_project` (`:1964-1967`) while not slicing; `Shortcuts.cpp:61` | File > New Project calls `newProjectWithConfirm()` and routes to Prepare; disabled while slicing (`FileMenu.tsx:87-94`); row is in the table but not implemented/gap list | Wire the existing function: confirm, replace the project, route to Prepare; disabled while slicing. Ctrl/Cmd+N is browser-owned (below); the editor shows the browser note and a user rebound works. |
| `PaintToolHeightRange` | H | Painting | `Shortcuts.cpp:140`; tool row in `GLGizmoMmuSegmentation.cpp:507-553`; `GLGizmoPainterBase.cpp:425-489` draws the height-range tool | Color Painting has the `heightRange` tool (`ColorPaintingPanel.tsx:23-30`, `colorPainting.ts:8`); Support/Fuzzy/Seam panels do not | Wire only for `mmuSegmentation` (Color Painting), selecting the existing Height Range tool; unavailable in other painting gizmos. |
| `ToggleBeltRawGcode` | B | Preview | `Shortcuts.cpp:161`; `GLCanvas3D.cpp:4328-4336` toggles designed/raw belt view (`m_belt_view_enabled`), then `Plater::refresh_belt_view()`; canvas menu row at `GLCanvas3D.cpp:11435-11444` | No belt preview/raw conversion state in Ares | Keep in Gap list: nothing existing to toggle. |
| `ShowCollisionVolumes` | Ctrl+Shift+K | Global | `Shortcuts.cpp:157`; `MainFrame.cpp:964-966` toggles `show_collision_volumes` for `ptFFF` view3D; menu `MainFrame.cpp:3555-3561`; drawing in `PartPlate.cpp:2130-2420` and `4603` and collision checking in `3DScene.cpp:1481-1560` | No configured collision-volume preview or toggle in Ares | S2 proposal only; keep in Gap list until its own milestone. |
| `CollapseSidebar` | Shift+Tab | Plater, Preview | `Shortcuts.cpp:167`; `GLCanvas3D.cpp:4298-4300` posts `EVT_GLCANVAS_COLLAPSE_SIDEBAR`; `Plater.cpp:8145,8212` toggles `collapse_sidebar`; `Plater.cpp:8656-8668` updates the edge button tooltip with the shortcut | Phones have the drawer `Settings panel` button (`Sidebar.tsx:61-72`); desktop has no collapse state or edge arrow | Add desktop collapse/expand state and the small edge arrow button; Shift+Tab toggles it (and the phone drawer state). |
| `GoToHome` | unbound | Global | `Shortcuts.cpp:169`; `MainFrame.cpp:861` selects `TAB_ID_HOME` | No Home tab/route; root redirects to Prepare | Keep in Gap list: no tab exists. |
| `GoToDesign` | unbound | Global | `Shortcuts.cpp:171` (`SLIC3R_CAD`); `MainFrame.cpp:863` selects `TAB_ID_DESIGN` | No Design tab/route | Keep in Gap list: no tab exists. |
| `GoToPrepare` | unbound | Global | `Shortcuts.cpp:173`; `MainFrame.cpp:865` selects `TAB_ID_PREPARE` | `/prepare` exists; route navigation exists | Wire to `navigate("/prepare")`. |
| `GoToPreview` | unbound | Global | `Shortcuts.cpp:174`; `MainFrame.cpp:866` selects `TAB_ID_PREVIEW` | `/preview` exists; route navigation exists | Wire to `navigate("/preview")`. |
| `GoToDevice` | unbound | Global | `Shortcuts.cpp:175`; `MainFrame.cpp:867-870` selects Monitor, falling back to Monitor web when the page vetoes | `/devices` exists only while signed in; signed out it redirects to Prepare | Wire when signed in to `navigate("/devices")`; unavailable when signed out (no fallback page). |
| `GoToMultiDevice` | unbound | Global | `Shortcuts.cpp:176`; `MainFrame.cpp:871` selects `TAB_ID_MULTI_DEVICE` | No Multi-device tab | Keep in Gap list: no tab exists. |
| `GoToProject` | unbound | Global | `Shortcuts.cpp:177`; `MainFrame.cpp:872` selects `TAB_ID_PROJECT` | No Project tab | Keep in Gap list: no tab exists. |
| `GoToCalibration` | unbound | Global | `Shortcuts.cpp:178`; `MainFrame.cpp:873` selects `TAB_ID_CALIBRATION` | Calibration is a top-bar menu with dialogs, not a tab | Keep in Gap list: no tab exists. |
| `TabNext` | Ctrl+Tab (mac RawCtrl+Tab) | Global | `Shortcuts.cpp:179`; `MainFrame.cpp:874-897` cycles the tab bar with wraparound and skips pages that veto selection | Prepare/Preview always exist; Devices exists only signed in | Wire cycling over the existing tabs in order, wrapping; host method. |
| `TabPrevious` | Ctrl+Shift+Tab (mac Shift+RawCtrl+Tab) | Global | `Shortcuts.cpp:180`; same handler as TabNext with reverse step | same | Wire reverse cycling over the same tabs. |
| menu row "Show Labels" | Ctrl+E (existing `ShowLabels` row) | empty-bed default menu | `GUI_Factories.cpp:1723-1725` appends a check item to `m_default_menu`; toggles `show_view3D_labels` and reflects `are_view3D_labels_shown`; available when the 3D view is shown | `useViewMenu.labels` and `toggleViewMenu("labels")` exist and drive object labels; `DefaultMenu` has only Add Primitive/Add Handy models/Add Models/Text | Add the check item `Show Labels` at the end of `DefaultMenu` (after the separator), bound to the existing `labels` state. |

### New Project and browser-owned Ctrl/Cmd+N

Ares cannot receive or prevent the browser's New Window command consistently:

- **Chrome/Chromium/Edge**: Ctrl+N on Windows/Linux and Cmd+N on macOS are reserved browser
  accelerators. The browser opens a new window and the page cannot cancel it reliably; with the
  default chord the Ares action is not guaranteed to run.
- **Firefox**: Ctrl+N / Cmd+N is also handled by the browser as New Window; a page cannot rely on
  `preventDefault()` to keep the key, so the default chord is not a dependable binding.
- **Safari**: Cmd+N on macOS (and Ctrl+N on Windows Safari) is a browser menu command for New
  Window and is not available to page content for cancellation.

The shortcut remains in the registry with its source default `Ctrl+N` (matching `Shortcuts.cpp:61`)
and the action is available in the editor; the existing browser note in `ShortcutsDialog` ("The
browser may use this key itself") is shown for `Ctrl+N`. Users who need it should rebind New Project
to a non-browser chord (for example Ctrl+Alt+N); the editor's capture accepts it and the dispatcher
then receives it in every browser. Playwright's desktop chromium can dispatch Ctrl+N synthetically,
so the action is exercised in tests through the shortcut handler.

## S1 groups

1. Menu row `Show Labels` in `DefaultMenu`, bound to `labels`.
2. Existing tabs: `GoToPrepare`, `GoToPreview`, `GoToDevice` (signed in only), `TabNext`,
   `TabPrevious`.
3. `NewProject` via `newProjectWithConfirm`; `CollapseSidebar` with the desktop edge arrow and
   `Shift+Tab`; `PaintToolHeightRange` for Color Painting only.

All three groups also appear in the Keyboard Shortcuts editor (`implemented.ts`), and the existing
Speed Dial `go_to_tab` dynamic phase lists the same existing tabs (Prepare, Preview, and Devices
when signed in). No new Speed Dial catalog rows match `NativeCommands.cpp` for the other commands.

## S2 proposal (not implemented): Show all collision volumes

`MainFrame::handle_shortcut` toggles the AppConfig boolean `show_collision_volumes`
(`MainFrame.cpp:964-966,3555-3561`) only for FFF printers (`printer_technology() == ptFFF`,
`:965`). In Ares terms this is Prepare/Preview 3D view for FFF machines with configured
`bed_exclude_volumes` (shared) or `extruder_bed_exclude_volumes` (per-extruder) regions; legacy
`bed_exclude_area` keep-outs remain the existing grey 2D bed preview and are not the collision
volumes (`PrintConfig.cpp:14100-14267,14385-14398`).

What the original draws (`PartPlate.cpp:2130-2420`, `GLCanvas3D.cpp:2884-2916`):

- Collision volumes are 2D bed polygons with optional `z_min..z_max` height (`BedExcludeRegion`
  `has_z_range`). With the toggle off, the prism preview is limited to the tallest nearby object
  intersecting the footprint; with `Show all collision volumes` on, `preview_height` is forced to 0
  and every configured collision volume draws its full `z_max` prism, including on an empty bed
  (`PartPlate.cpp:2130-2139,2258-2267`).
- Grey footprint floor and ribbon: regions starting at `z <= 0` draw a filled floor at
  `GROUND_Z + 0.01`; regions with `z_min > 0` draw an outline ribbon 1.6 mm wide at `GROUND_Z + 0.018`
  (`PartPlate.cpp:2198-2300`). Colours: floor selected (0.86,0.86,0.86,0.70), unselected
  (0.60,0.60,0.60,0.30); ribbon (0.60,0.60,0.60,0.70); prism (0.52,0.52,0.52,0.38)
  (`PartPlate.cpp:2373-2394`).
- Per-nozzle ownership border (multi-extruder with per-extruder/toolhead-offset mode): a 0.55 mm
  border at `GROUND_Z + 0.026`, coloured by the extruder/filament colour at alpha 0.92 (fallback
  six colours) (`PartPlate.cpp:2150-2160,2236-2262`).
- Objects intersecting a collision volume draw their clipped intersection in dark red
  (0.68,0.02,0.02,0.58) during the translucent pass (`PartPlate.cpp:2404-2417`,
  `GLCanvas3D.cpp:2904-2915`), and `3DScene.cpp:1481-1560` uses the same per-extruder regions for
  printable checks so the red intersects correspond to real collisions.
- Size in Ares terms: a new bed/plate overlay mesh (floor + ribbon + full-height prisms + red
  intersection triangles) driven by the existing config resolver; no camera/selection changes.
  Picture: no original capture is included here because the available fixture/original profiles
  configure no `bed_exclude_volumes`; the next milestone should capture one with a custom printer
  profile carrying a configured collision volume.
