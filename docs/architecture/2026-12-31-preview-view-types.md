# Preview view types and legends

Inventory of the OrcaSlicer 2.5.5 preview color-scheme box and legend against the Ares preview,
row by row. The Ares column is against `crates/ares-vgcode`, `crates/ares-wasm` and
`web/app/src/preview`; line references are to the pinned 2.5.5 tree unless they name Ares files.

Three 2.5.5 window captures back the inventory: `799-filament`, `799-speed` and `799-layertime`
(`filament.png`, `speed.png`, `layertime.png` in their respective nvt-window runs), opened from
`tests/parity/type1-compacted-exit/x1c-two-slots.3mf` (X1 Carbon, two used PLA Basic slots), sliced
there, with the G-code window hidden by `C`. The default view is Filament because two extruders are
used; the menu opened in the same run shows the complete 16-item box and its order.

## 1. View type box

`GCodeViewer::update_by_mode` (`GCodeViewer.cpp:1310-1345`) builds the box unconditionally from
the 16 text items; `get_view_type_string` (`:141-179`) supplies the labels. `Tool` is pushed to
`view_type_items` after `view_type_items_str` has been built (`:1343`), so it is the 17th enum
(`Types.hpp:90-115`) but never appears in the box, the Default view type preference
(`default_view_type_choices`, `:1264-1273`) or the config-name map (`:183-202`).

None of the 16 items is hidden by extruder count, filament count, nozzle count, BBL printer or
missing data. A single-extruder print, several filaments, a multi-nozzle printer and an empty view
all list the same 16 items. What changes is the rows and summary inside a view (sections 2-3), plus
the BBL multi-nozzle Filament Grouping block (section 4).

| # | Exact box text | `EViewType` | Config name | Hidden when | Ares today |
|---|---|---|---|---|---|
| 1 | Summary | `Summary` | `summary` | Never | Same item and position; rows/footer differ only by the shared time-mode and Filament Grouping gaps (`LegendSummary.tsx:7-33`, `Legend.tsx:162`). |
| 2 | Line Type | `FeatureType` | `feature_type` | Never | Same item, columns and rows in Normal mode; role/option visibility is reset on every slice and hidden roles are not restored when re-selecting it (`Legend.tsx:177-212`, `gcodeExport.ts:57-63`). |
| 3 | Filament | `ColorPrint` | `color_print` | Never | Same item/table/footer; its Options section is above Time Estimation instead of below it (`Legend.tsx:154-161`, `LegendEstimation.tsx`), and the BBL grouping block is missing (`Legend.tsx:154-161`). |
| 4 | Speed | `Speed` | `speed` | Never | Same item, title, range rows, Travel option and colors (`LegendRange.tsx:14`, `Legend.tsx:166-175`); range labels use the glibc-compatible `printf` helper (`toolPositionFormat.ts:7-18`); Normal mode only (the Stealth estimator is disabled in 2.5.5, `GCodeProcessor.cpp:810,8427-8430`). |
| 5 | Actual Speed | `ActualSpeed` | `actual_speed` | Never | Same as Speed (`crates/ares-vgcode/src/viewer/colors.rs:257-266`); same shared gaps. |
| 6 | Acceleration | `Acceleration` | `acceleration` | Never | Same as Speed (`colors.rs:261`); same shared gaps. |
| 7 | Jerk | `Jerk` | `jerk` | Never | Same as Speed (`colors.rs:262`); same shared gaps. |
| 8 | Layer Height | `Height` | `height` | Never | Same title, 2-decimal range and colors (`LegendRange.tsx:18`, `colors.rs:254`). |
| 9 | Line Width | `Width` | `width` | Never | Same title, 2-decimal range and colors (`LegendRange.tsx:19`, `colors.rs:255`). |
| 10 | Flow | `VolumetricFlowRate` | `volumetric_flow_rate` | Never | Same title, 2-decimal range and colors (`LegendRange.tsx:20`, `colors.rs:263`). |
| 11 | Actual Flow | `ActualVolumetricFlowRate` | `actual_volumetric_flow_rate` | Never | Same title, 2-decimal range and colors (`LegendRange.tsx:21`, `colors.rs:264-266`). |
| 12 | Layer Time | `LayerTimeLinear` | `layer_time_linear` | Never | Same title, 1-decimal linear range and layer colors (`LegendRange.tsx:22`, `colors.rs:267`); Normal mode only, as in 2.5.5 (`GCodeProcessor.cpp:810,8427-8430`). |
| 13 | Layer Time (log) | `LayerTimeLogarithmic` | `layer_time_logarithmic` | Never | Same title, logarithmic range and colors (`LegendRange.tsx:23`, `colors.rs:268`, `color_range.rs:86`); Normal mode only, as in 2.5.5 (`GCodeProcessor.cpp:810,8427-8430`). |
| 14 | Fan Speed | `FanSpeed` | `fan_speed` | Never | Same title, 0-decimal range and colors (`LegendRange.tsx:24`, `colors.rs:258`). |
| 15 | Temperature | `Temperature` | `temperature` | Never | Same title, 0-decimal range and colors (`LegendRange.tsx:25`, `colors.rs:259`). |
| 16 | Pressure Advance | `PressureAdvance` | `pressure_advance` | Never | Same title, 3-decimal range and colors (`LegendRange.tsx:26`, `colors.rs:260`). |
| - | (Tool, never listed) | `Tool` | none | Always hidden from the box; no preference value and no config name | Backend contains `Tool` in `ViewType::ALL` and colors it (`crates/ares-vgcode/src/viewer/colors.rs:269-271`) but the UI list omits it (`LegendRange.tsx:10-27`): same hidden state as 2.5.5. |

The Ares preference list (`web/app/src/preview/viewTypes.ts:2-21`,
`web/app/src/shell/PreferencesDialog.tsx:354-364`) has the same two leading choices,
`Automatic` and `Last used`, followed by the same 16 labels and config values in the same order.

## 2. Rows, columns and actions inside view types

### 2.1 Line Type (FeatureType)

Original (`GCodeViewer.cpp:4575-4659`, `:4809-4851`):

- Header: `Line Type | Time | % | Usage | (Display)`, with Time, %, length and weight aligned.
- One row per role present in the viewer's extrusion-role map (`m_viewer.get_extrusion_roles()`),
  in role-id order. Label is `ExtrusionEntity::role_to_string`: Inner wall, Outer wall, Overhang wall,
  Sparse infill, Internal solid infill, Top surface, Ironing, Bridge, Gap infill, Skirt, Support,
  Support interface, Prime tower, Custom, Bottom surface, Internal Bridge, Brim, Support transition,
  Multiple, Undefined.
- Time is that role's estimated time in the current time mode, formatted `short_time(get_time_dhms)`;
  empty when 0. Percent is `time / total_estimated_time`; `0` when 0, `<0.1` up to 0.001, otherwise
  `%.1f` without a `%` sign. Total is `mode.time` when positive, else the viewer's accumulated total.
- Usage is `used_filament_per_role`: meters and `format_compact_weight(grams)` (metric `g`/`kg`/`t`,
  imperial `oz`), two decimals, no space before the unit (`%.2fm`, `%.2fin`, `%.2fg`, etc.; `:4597-4598`).
- Then the detected option rows (`m_viewer.get_options()`), Travel first when detected, then
  Wipes/Retractions/Unretractions/Seams/ToolChanges in option-id order. Travel shows Time, %,
  Distance (`%.0fmm` under 1 m, `%.2fm`, or `%.2fin`) and move count; other options show Time, %,
  Distance for Wipe/Retract/Unretract/Seams and count for every option (`:4722-4766`). Seams uses
  `total_seam_gap_distance + total_seam_scarf_distance` when positive, else the move distance.
  ToolChanges time is load + unload + tool-change time, not the ToolChange vertex time.
- Clicking a role row or option row toggles its visibility (`toggle_extrusion_role_visibility` /
  `toggle_option_visibility`) and rebuilds the moves slider; the eye icon itself is drawn, not a
  separate button. Range rows and summary rows are not clickable.
- Selecting Line Type in the combo calls `reset_visible(FeatureType)` (`GCodeViewer.hpp:495-505`):
  every present extrusion role becomes visible again.

Ares today (`Legend.tsx:177-212`, `legendRows.ts`): same labels, header, role/time/percent/usage
formulas and option cells in Normal mode; same click effects through `hiddenRoles` / `visibleOptions`
bits. Differences: `setSliceResult` resets `hiddenRoles` to 0 on every slice and resets
`visibleOptions` to the fresh engine default (`gcodeExport.ts:57-63`), so toggles do not survive a
reslice or plate switch; selecting FeatureType in the combo does not restore hidden roles
(`previewActions.ts:50-56`).

### 2.2 Filament (ColorPrint)

Original (`GCodeViewer.cpp:4681-4717`, `:4968-5110`, `:5603-5622`):

- Table columns in order: `Filament` (only when Model is displayed), then nonzero/present buckets in
  this fixed order: `Model`, `Support`, `Flushed`, `Tower`, then `Total` if any non-Model bucket is
  present, and an unlabeled Display column at the right for eye icons. The screenshot has
  `Filament | Model | Flushed | Tower | Total`.
- One row per used extruder id (`get_used_extruders_ids()`), numbered `id + 1`, with its filament
  color swatch; only used extruders appear. Header `Filament` and `Model` cells each show the total
  in two lines: `%.2f m`/`%.2f in` and compact weight.
- Each cell: `%.2f m` or `%.2f in` and compact weight; when a Total column exists the two values are
  on separate lines (`\n`), otherwise four spaces separate them. Values come from vertex volumes:
  length `0.001 * volume / (PI * (0.5 * diameter)^2)` (or `1 / in_to_mm` imperial), weight
  `volume * density * 0.001`; per-row Total sums in float, column totals in double.
- `Total` row only when more than one used extruder, preceded by a separator line; it has no swatch
  (append_item None) and sums each displayed column. The `Total` column sum is model + support +
  flushed + tower.
- Footer after the table: `Filament change times: <compact count>`, `Tool changes: <compact count>`,
  `Cost: %.2f` (`:5089-5110`). Counts use `format_compact_count` (K/M/B/T/P/E, one tenth digit).
- After the shared time-estimation footer, a separate `Options` header and one row per detected
  supported option (Travel, Wipe, Retract, Unretract, Seams, Filament changes) with swatches and
  visibility icons, no statistics cells (`:5609-5621`). Clicking toggles option visibility and
  updates the moves slider.
- Filament rows themselves have a no-op callback and no checkbox; they are not toggles. Custom
  G-code rows are below all view content and above Time Estimation.

Ares today (`LegendFilament.tsx:22-99`, `Legend.tsx:154-161`): table columns, row numbering,
swatches, length/weight math, `Total` column/row rules, footer counts/cost match; columns come from
`ares-vgcode::filament_legend` (`crates/ares-vgcode/src/filament_legend.rs:131-219`). Differences:
the `Options` block is rendered immediately below the footer and above `Time Estimation`
(`Legend.tsx:154-161`, `LegendEstimation.tsx:88-116`), while 2.5.5 renders it below Time Estimation;
the BBL multi-nozzle Filament Grouping block is absent; option visibility is
not remembered across slices (`gcodeExport.ts:60`). The eye icon is drawn as a checkbox
(`preview.css:309-330`), not the eye glyph.

### 2.3 Summary

Original (`GCodeViewer.cpp:4945-4967`, `:5492-5607`): `Total:` `%.2f m / <compact weight>` (or
`%.2f in / ...`), `Cost:` `%.2f`, `Total time:` `short_time(get_time_dhms(time_mode.time))`; then
the Custom G-code overview, then the `Time Estimation` footer (Prepare time when nonzero,
Model printing time = time - prepare, Total time = time) and the stealth-mode button when two mode
time strings differ (`:5494-5514`; Stealth is disabled in 2.5.5, `GCodeProcessor.cpp:810,8427-8430`). No `Total Filament` / `Model Filament` rows in Summary; those exist only in Line Type.

Ares (`LegendSummary.tsx:7-33`, `LegendEstimation.tsx:36-86`): same three rows and the same
Time Estimation footer in Normal mode. The Stealth mode suffix/button (`[Normal mode]`,
`Show stealth mode` / `Show normal mode`) is enabled only when two mode strings differ
(`GCodeViewer.cpp:5492-5514`); 2.5.5 never enables the Stealth machine (`GCodeProcessor.cpp:810,
8427-8430`), so neither implementation shows it. Also missing the BBL multi-nozzle Filament
Grouping block below Summary.

### 2.4 Range views: title, columns, units, range derivation, colors

Original range legend peeks `get_color_range` (`GCodeViewer.cpp:4853-4930`, `:4220-4239`): title,
then one swatch row per range value, top-palette color first, formatted `%.Nf`. The palette is the
11-color `DEFAULT_RANGES_COLORS` blue-to-red (`ColorRange.hpp:12-24`), interpolated linearly or
logarithmically (`ColorRange.cpp:62-88`); `append_range` prints one value at palette[0] for a
single detected value, palette[10] max then palette[0] min for two values, otherwise one row per
palette color top-down. `ColorRange::update` tracks the first/last distinct value to choose 1 vs 2
vs 11 rows (`ColorRange.cpp:92-137`). Range labels are not clickable. Each view also gets the
common Custom G-code overview and Time Estimation footer (no filament/cost rows).

| View | Title text | Decimals | Range values collected (only where stated) | Range type | Vertex colors / exceptions | Travel option row | Ares status |
|---|---|---|---|---|---|---|---|
| Layer Height | `Layer height (mm)` | 2 | Extrusions only: `round_to_bin(v.height)` (`ViewerImpl.cpp:2146-2159`) | Linear | Extrusions by range; travels/Wipes/options by option color | No | Same (`LegendRange.tsx:18`, `colors.rs:254`, `:331-351`). |
| Line Width | `Line width (mm)` | 2 | Extrusions except custom-G-code width when Custom role hidden: `round_to_bin(v.width)` | Linear | Same as Layer Height | No | Same (`LegendRange.tsx:19`, `colors.rs:255`, `:340-351`). |
| Speed | `Speed (mm/s)` | 0 | `v.feedrate` raw for extrusions, plus travels if Travels visible, plus wipes if Wipes visible; no `round_to_bin` (`ViewerImpl.cpp:2160-2170`) | Linear | Every vertex (travels/wipes included) by feedrate; option vertices by option color; wipes are range-colored | Yes, `Options` header + Travel eye row (`:4855-4872`) | Same (`LegendRange.tsx:14`, `colors.rs:256`, `:336-345`); range labels use `toFixed`, not `sprintf`. |
| Actual Speed | `Actual Speed (mm/s)` | 0 | `v.actual_feedrate` raw with the same visible travel/wipe inclusion | Linear | Every vertex by actual feedrate; options option color; wipes range-colored | Yes | Same formulas (`LegendRange.tsx:15`, `colors.rs:257`, `:336-345`); same formatting note. |
| Acceleration | `Acceleration (mm/s²)` | 0 | `v.acceleration` raw, extrusions + visible travels + visible wipes | Linear | Every vertex by acceleration; options option color | Yes | Same (`LegendRange.tsx:16`, `colors.rs:261`, `:336-345`). |
| Jerk | `Jerk (mm/s)` | 1 | `v.jerk` raw, extrusions + visible travels + visible wipes | Linear | Every vertex by jerk; options option color | Yes | Same (`LegendRange.tsx:17`, `colors.rs:262`). |
| Flow | `Volumetric flow rate (mm³/s)` | 2 | Extrusions except custom-G-code flow when Custom role hidden: `round_to_bin(feedrate * mm3_per_mm)` | Linear | Extrusions by range; travels/wipes/options option color | No | Same (`LegendRange.tsx:20`, `colors.rs:263`, `:332-351`). |
| Actual Flow | `Actual volumetric flow rate (mm³/s)` | 2 | Extrusions except custom-G-code flow when Custom role hidden: `round_to_bin(actual_feedrate * mm3_per_mm)` | Linear | Same as Flow | No | Same (`LegendRange.tsx:21`, `colors.rs:264-266`, `:332-351`). |
| Layer Time | `Layer Time` | 1 | `m_layers.get_times(time_mode)`: every vertex's time summed per layer (all move types); no rounding | Linear | Extrusions by layer time; travels/options/wipe by option color | No | Same Normal colors/title (`LegendRange.tsx:22`, `colors.rs:267`); Normal mode only (`GCodeProcessor.cpp:810,8427-8430`). |
| Layer Time (log) | `Layer Time (log)` | 1 | Same layer times; logarithmic step is `ln(max/min) / (palette-1)`; if min is 0 the step is 0 | Logarithmic | Same as Layer Time | No | Same Normal (`LegendRange.tsx:23`, `colors.rs:268`, `color_range.rs:60-118`); Normal mode only (`GCodeProcessor.cpp:810,8427-8430`). |
| Fan Speed | `Fan speed (%)` | 0 | Extrusions only: `round_to_bin(v.fan_speed)` | Linear | Extrusions by range; travels/wipes/options option color | No | Same (`LegendRange.tsx:24`, `colors.rs:258`, `:332-347`). |
| Temperature | `Temperature (℃)` | 0 | Extrusions only: `round_to_bin(v.temperature)` | Linear | Extrusions by range; travels/wipes/options option color | No | Same (`LegendRange.tsx:25`, `colors.rs:259`). |
| Pressure Advance | `Pressure Advance` | 3 | Extrusions only where `v.pressure_advance >= 0`; raw value, no rounding | Linear | Extrusions by range; travels/wipes/options option color | No | Same (`LegendRange.tsx:26`, `colors.rs:260`, `:332-357`). |

`round_to_bin` rounds to at least two significant digits with a fast round-up table
(`ViewerImpl.cpp:47-63`; Ares `color_range.rs:139-161`). Range values are deduplicated against
the current min/max before incrementing `ColorRange::count` (`ColorRange.cpp:128-136`; Ares
`color_range.rs:123-132`). Ares's color matrix and defaults are identical (`colors.rs:17-87`,
`color_range.rs:7-19`); Ares additionally filters non-finite/unset ranges to `null`
(`crates/ares-wasm/src/colors.rs:96-120`, `LegendRange.tsx:52-74`), whereas the original
`append_range` calls `get_values()` without a `count == 0` guard and computes from the
`FLT_MAX`/`-FLT_MAX` sentinel range when no value was ever collected. The empty range was opened
in the 2.5.5 window with a G-code whose extrusions are all `Custom`, Custom hidden and Line Width
selected: it shows eleven rows, ten `-inf` and one `-nan` (capture `799-empty-range3/width.png`,
with `hidden.png` showing Custom off). Ares keeps showing nothing because `colorRange` maps the
unset range to `null` (`crates/ares-wasm/src/colors.rs:99-120`). Range labels use the existing
`printf` helper (`web/app/src/preview/toolPositionFormat.ts:7-18`) for `sprintf("%.*f")` half-even
rounding at exact ties.

### 2.5 Shared legend sections below the rows

- **Custom G-code overview** (`GCodeViewer.cpp:5417-5486`): present for every view type when the
  current plate has custom G-codes; title columns `Custom G-code | Layer | Time`. Labels: Pause,
  Template, Tool Change, Custom, Unknown (ColorChange has no switch case and falls to Unknown).
  Layer is the nearest layer Z within epsilon 0.0011, printed `layer + 1` (0 for no match); Time is
  the sum of earlier layers' Normal-mode times, `short_time(get_time_dhms)`. Ares: same rows from
  `crates/ares-vgcode/src/viewer/custom_gcode_overview.rs:23-65` and
  `web/app/src/preview/LegendCustomGCode.tsx:10-34`. Same.
- **Settings** (`GCodeViewer.cpp:5359-5416`): shown only when the preview was opened from a G-code
  file (`m_only_gcode_in_preview`), only in Line Type or Tool (`:5370-5371`), and only when
  printer/print/filament settings ids exist (`:5360-5368`); title `Settings` (`:5389`), rows
  `Printer:` and `Print settings:` (`:5395-5404`), and `Filament:` when one extruder is used or
  `Filament N:` per used extruder (`:5405-5414`), each value from `GCodeProcessorResult.settings_ids`
  (`GCodeProcessor.cpp:3490-3499`). Opening a `.gcode` file parses its `; CONFIG_BLOCK_START` …
  `; CONFIG_BLOCK_END` config (`Config.cpp:1406-1508`), processes it with `GCodeProcessor`
  (`Plater.cpp:18317-18335`), keeps `only_gcode` (`:18300,18309`) and applies the same default-view
  rule (`GCodeViewer.cpp:1286-1308`). **Ares rule:** `importFiles`/`dispatchFiles` accept `.gcode`
  and call `slicer.openGcode` (`web/app/src/state/gcodeOpen.ts`), which parses the config block in
  Rust (`crates/ares-core/src/gcode_open.rs`), processes the file with `open_gcode_preview` and
  returns `SliceResult` with `onlyGcode=true` and `settingsIds`; the page renders
  `LegendSettings` only in Line Type when `onlyGcode`, and only when the ids exist (`Legend.tsx`,
  `LegendSettings.tsx`).
- **Time Estimation / Total estimation footer** (`GCodeViewer.cpp:5489-5607`): title
  `Total estimation` in Line Type, `Time Estimation` otherwise; optional `[Normal mode]` suffix
  when mode times differ. Line Type adds `Total Filament:` `%.2f m  <compact weight>`,
  `Model Filament:` total minus support/flushed/tower, `Cost:` `%.2f`. Every view adds
  `Prepare time:` when nonzero, `Model printing time:` time - prepare, `Total time:`; then
  `Show stealth mode` / `Show normal mode` button when two different nonzero mode time strings
  exist (`can_show_mode_button`, `:5494-5514`). The pinned 2.5.5 never enables the Stealth machine:
  `TimeProcessor::reset` enables only Normal (`GCodeProcessor.cpp:810`), and
  `update_estimated_times_stats` resets Stealth unless it is enabled (`:8427-8430`), so the button
  and `[Normal mode]` suffix never appear and only Normal times/columns are shown. Ares renders
  those Normal-mode rows and titles (`LegendEstimation.tsx:36-116`); its unused backend mode
  switches (`crates/ares-wasm/src/layer_colors.rs:79-100`) do not change that. No gap here.
- **Filament Grouping recommendation** (`GCodeViewer.cpp:3770-4037`, `:5623-5625`): shown only
  when the printer is BBL and has more than one `nozzle_diameter` value (`m_nozzle_nums > 1`;
  non-BBL is forced to 1 at `:1752-1754`) and only in Summary or Filament (`:5623-5625`). The block
  title `Filament Grouping` heads two columns `Left nozzle` / `Right nozzle` (`:3915-3954`): each
  used extruder (`viewer.get_used_extruders_ids()`, `:1758-1765`) goes to the left when its
  `filament_map` is 1 and to the right otherwise, with display type `Sup.<type>` when
  `filament_is_support` and type is PLA/PA/ABS (`:3855-3860`). The placement text is `Please place
  filaments on the printer based on grouping result.` (`:3964`). The tip compares the current slice
  grouping with single-nozzle and optimal grouping (`:3839-3853, 3958-4008`):
  `Current grouping of slice result is not optimal.` in orange when
  `delta_weight_to_best > EPSILON || delta_change_to_best > 0`, with the `Increase/Save ... compared
  to optimal grouping` sentence and `Set to Optimal` (`:4013-4022`); otherwise when
  `delta_weight_to_single > EPSILON || delta_change_to_single > 0` it shows `Save ... compared to a
  printer with one nozzle.` (`:3983-4006`). `Set to Optimal` confirms then sets Auto For Flush and
  slices (`:3788-3802`); `Regroup filament` opens the plate grouping dialog (`:3780-3786`) whose OK
  from the viewer re-slices (`Plater.cpp:23346-23370`). Ares currently has the plate grouping
  dialog elsewhere but no preview legend block or statistics: missing.

## 3. Option rows

`Settings.hpp:42-57` initializes `options_visibility`: Travels false, Wipes false, Retractions
false, Unretractions false, Seams true, ToolChanges false, ColorChanges false, PausePrints false,
CustomGCodes false (plus ToolMarker true when compiled in). `m_options` in `ViewerImpl::load`
collects every `move_type_to_option` present and sorts/dedups it (`ViewerImpl.cpp:1150-1152,
1224-1226`). `render_legend` only draws rows for the six supported option branches
(`GCodeViewer.cpp:4770-4805`); ColorChanges, PausePrints and CustomGCodes are detected but have no
active row (`Custom G-code` appears only in the overview and the commented-out code at `:5350-5355`).

| Option row label | `EOptionType` | Where it appears | Default visible | Statistics cells (when full layout) | Click effect | Remembered? | Ares today |
|---|---|---|---|---|---|---|---|
| Travel | `Travels` | Line Type (detected), Filament Options, Speed/Actual Speed/Acceleration/Jerk Options | Off | Line Type: time, %, distance, moves; Speed views/Filament: none | Toggles Travel visibility; updates ranges, moves slider, view range | In `ViewerImpl::m_settings` only, for the viewer lifetime; not in app config; survives reslices/file loads because `reset()` does not reset `m_settings` (`ViewerImpl.cpp:974-1010`) | Same labels/placement/initial default through engine `visibleOptions`; reset on every slice (`gcodeExport.ts:60`), so not remembered. |
| Wipe | `Wipes` | Line Type (detected), Filament Options | Off | time, %, distance, count | Toggles Wipe visibility and wipes in range | Same in-memory rule; not view-reset | Same initial/labels; same reset difference; `OPTION_ROWS` maps `Wipes` (`Legend.tsx:42-49`). |
| Retract | `Retractions` | Line Type (detected), Filament Options | Off | time, %, distance, count | Toggles Retract visibility | Same in-memory rule | Same initial/labels; reset difference. |
| Unretract | `Unretractions` | Line Type (detected), Filament Options | Off | time, %, distance, count | Toggles Unretract visibility | Same in-memory rule | Same initial/labels; reset difference. |
| Seams | `Seams` | Line Type (detected), Filament Options | On | time, %, distance (gap + scarf if positive), count | Toggles Seam visibility | Same in-memory rule | Same initial/labels; reset difference. |
| Filament changes | `ToolChanges` | Line Type (detected), Filament Options | Off | time = load + unload + tool-change time, %, count | Toggles ToolChange visibility | Same in-memory rule | Same initial/label (`Legend.tsx:42-49`); reset difference. |

Option rows are absent when the move type is not detected (except the unconditional Travel row in
the four speed views). No other row exists for ColorChange, PausePrint or CustomGCode. Toggling an
option calls `m_viewer.toggle_option_visibility` then `update_moves_slider()`
(`GCodeViewer.cpp:4799-4802`, `:4866-4871`); the viewer recomputes enabled segments/options,
ranges and the visible range (`ViewerImpl.cpp:1678-1694`). Ares sends the toggled bit through
`visibleOptions` into `viewColors`, `movesSlider` and `movesHigher` (`Legend.tsx:116`,
`PreviewPage.tsx:50-59`, `MovesSlider.tsx:114-135`), which reaches the same engine toggles.

## 4. Folding and shortcuts

| Behavior | OrcaSlicer 2.5.5 | Ares today |
|---|---|---|
| Legend folding | `m_fold` defaults false (`GCodeViewer.hpp:241`); glyph button at the left of the legend header flips it (`GCodeViewer.cpp:4394-4403`). Folded legend keeps only fold button, G-code-window button and view-type combo (`:4457-4466`); no totals line, no view rows, no Time Estimation. Picking a view type sets `m_fold=false` (`:4426`). Fold state is not persisted. | **Rule (Ares):** default expanded at every width; the fold button (`aria-expanded`, `aria-label` Collapse/Expand slicing result) and a G-code-window toggle sit at the left of the legend’s view-type row (`Legend.tsx`, `preview.css`); folded hides every other legend child, `.slice-result-stats`, `.preview-note` and `.legend-filament-grouping`, and shows no `.slice-result-brief` totals line (`preview.css` — the earlier collapsed brief is disabled); picking a view type in the combo sets folded false (`Legend.tsx` onChange). Fold state is component state, not persisted. |
| Legend fold shortcut | None found: no key binding or key handler references `m_fold`; folding is pointer-only. | None: collapse is only the header button; no shortcut id exists. Same (no shortcut). |
| G-code window shortcut | `ToggleGcodeWindow` / config `toggle_gcode_window`, label `On/Off G-code window`, default `C`, Preview context (`Shortcuts.cpp:159`); also View > Show G-code Window (`MainFrame.cpp:3475-3483`). Persisted as `show_gcode_window`, default true (`AppConfig.cpp:397-398`; `GUI_App.cpp:921-924`). | `ToggleGcodeWindow` config `toggle_gcode_window`, name `On/Off G-code window`, default `C`, Preview context (`shortcutTable.ts:867-876`), action toggles/persists `gcodeWindow` (`shortcutActions.ts:362-365`, `previewActions.ts:41-48`); Preferences has Show G-code window (`PreferencesDialog.tsx:402-410`). Same. |
| Other preview legend keys | `L` one-layer mode (`Shortcuts.cpp:160`), `B` belt raw G-code (`:161`), `Shift+G` jump to layer (`:126`), arrows/Home/End sliders (`:127-132`). | Same shortcut table entries (`shortcutTable.ts:867-880` and slider actions); no legend-folding key. Same. |

## 5. Which view type is selected

- **After slicing**: `GCodeViewer::load_as_gcode` calls `apply_default_view_type`
  (`GCodeViewer.cpp:1749`; also at init `:1222`). `apply_default_view_type` (`:1286-1308`) reads
  `preview_default_view_type` (default `auto`, `AppConfig.cpp:256-257`): a fixed config value picks
  that view; `last` reads `preview_last_view_type` and falls back to Line Type if invalid/missing;
  `auto` picks Filament when `get_used_extruders_count() > 1`, otherwise Line Type. The derived key
  is `auto_multi_material` / `auto_single_material` / `last` / the fixed name; if the key equals the
  last applied key, `apply_default_view_type` returns without changing the view, so a hand pick
  survives a reslice with the same default key. Picking a view in the combo writes
  `preview_last_view_type` (`:4431-4433`).
- **After opening a G-code file**: `Plater::load_gcode` loads the file's settings and previews it
  through the same `load_as_gcode` path (`Plater.cpp:18215-18300`, `GLCanvas3D.cpp:3915-3935`), so
  the same `apply_default_view_type` rule applies to the extruders actually used in the G-code;
  the file-open-only Settings section appears in Line Type/Tool (section 2.5). Ares has no G-code
  file open path (`importFile` handles models/3MF/STEP only, `actions.ts:76`), so this case is
  missing.
- **After changing plates**: loading another plate's G-code runs the same load path, so `auto` can
  switch between Filament and Line Type if the used-extruder count changes (the key changes), while
  a manual pick survives when the key is unchanged; the viewer's option/role maps are not reset by
  loading. Ares `selectPlate` calls `setSliceResult` for the cached plate (`plates.ts:20-39`), which
  uses the same key rule (`gcodeExport.ts:44-51`) and preserves `viewType` on the same key, but
  resets `hiddenRoles` and `visibleOptions` (`gcodeExport.ts:57-63`), unlike 2.5.5.

## 6. Ares gaps and slice proposal

The box itself is complete: all 16 selectable entries exist with exact text and order, and Tool is
unselectable in both. The remaining work is inside the legend and its state.

1. **Visibility lifetime and reset semantics** (different).
   - Change `setSliceResult` / preview state so option visibility and hidden extrusion roles are
     kept across reslice and plate selection (initial state from the engine default: Seams visible,
     all roles visible), and reset hidden roles to visible when the combo switches to Line Type,
     matching `GCodeViewer.cpp:4426-4433`, `GCodeViewer.hpp:495-505`, and `Settings.hpp:42-70`.
   - Red page test first: slice the two-slot fixture, hide one role and one option, change view,
     switch back to Line Type, reslice; assert the role was restored on Line Type re-selection,
     the option toggle survives the reslice, and the color/moves requests carry the kept masks.
     (Some assertions fail today because `gcodeExport.ts:57-63` resets both masks and
     `previewActions.ts:50-56` never resets roles.)
2. **Filament options position** (different).
   - Move the ColorPrint `Options` block below `Time Estimation` (`GCodeViewer.cpp:5492-5621`).
   - Red page test first: slice two-filament fixture, select Filament, assert `Options` comes after
     the `Time Estimation` section in DOM order; fails today (`Legend.tsx:154-161`).
3. **Stealth / silent time mode** (not a gap in 2.5.5).
   - `GCodeProcessor.cpp:810` enables only the Normal time machine at reset; no source line sets
     the Stealth machine's `enabled` flag, and `update_estimated_times_stats` resets it otherwise
     (`:8427-8430`). The native PrintStatistics probe reports `stealth_time == 0` for the summary
     fixtures (`web/e2e/estimation.spec.ts:223`), so `can_show_mode_button` (`GCodeViewer.cpp:
     5492-5514`) is always false: the `[Normal mode]` suffix and `Show stealth mode` button never
     render, and only Normal times and columns are shown. Adding an enabled stealth estimator would
     diverge from 2.5.5. No code change.
4. **Range rows: exact number formatting and empty ranges** (different).
   - Replace `toFixed` with the shared glibc-compatible `printf` helper for range values and decide
     the empty-range output against `ColorRange::get_values` (`ColorRange.cpp:92-115`,
     `GCodeViewer.cpp:4220-4239`; Ares `LegendRange.tsx:71`, `colors.rs:297-315`).
   - Red page test first: choose Layer Height/Jerk/Pressure Advance values near formatting ties
     and a view with zero collected values and assert rows match the 2.5.5 output (the sentinel
     empty-range case needs a window-checked expectation); currently `toFixed` rounds ties up and
     wasm returns `null` for empty ranges (`crates/ares-wasm/src/colors.rs:99-120`).
5. **BBL multi-nozzle Filament Grouping block** (missing).
   - Part A core: expose `statistics_by_extruder`/optimal-grouping deltas and the block's data as a
     pure function (`GCodeViewer.cpp:3770-4037`); red core test against a dual-nozzle fixture and a
     single-nozzle control. Part B page: render `Filament Grouping` on Summary and Filament only
     when BBL and `nozzle_diameter.len() > 1` (`GCodeViewer.cpp:5623-5625`); red page test first on
     X2D/H2C fixture asserting visibility by view type and printer, plus `Set to Optimal` /
     `Regroup filament` actions.
6. **Open-from-disk G-code preview and Settings section** (missing).
   - Part A: accept `.gcode` in the file import path, load its embedded settings/print stats into a
     read-only preview result, and apply the same default-view rule and `only_gcode` flag; red
     E2E test first opening a G-code file and asserting the preview, default view (single vs multi
     tool), and no project mutation. Part B: render the Settings block only in Line Type/Tool when
     `only_gcode` and ids exist (`GCodeViewer.cpp:5359-5416`); red page test asserts the rows and
     their absence after switching to Summary/Filament, and in a sliced project.
7. **Legend folding parity** (different, lower priority).
   - Move the fold control beside the view combo, remove the collapsed `EstimationBrief` totals
     line, keep only top controls while folded, default expanded, unfold on view selection
     (`GCodeViewer.cpp:4394-4466`). Red page test first: collapse and assert all rows, custom
     G-code, and Time Estimation are hidden while combo and fold control remain, then choose a view
     and assert it expands; fails today due `preview.css:134-138` and `LegendEstimation.tsx:88-116`.
   - No keyboard shortcut belongs to the fold in either implementation; `C` toggles the G-code
     window and is already present, so no slice for a folding key.

No slice is proposed for the view type list order/labels or for Tool: those match 2.5.5, including
Tool's deliberate absence from the box/preference map. The page currently exposes every option in the
box, so the earlier "some native view types missing" note is not reproducible against the current
branch; the gaps are the legend behaviors above.
