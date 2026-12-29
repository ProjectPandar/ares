# Preview legend rows and Filament view

## Source boundary

OrcaSlicer 2.5.5 (`GCodeViewer.cpp`). Paths are relative to `src/slic3r/GUI/`.

- **Line Type view (`FeatureType`).** Headers and row cells are built at `GCodeViewer.cpp:4599-4624`
  (`Line Type`, `Time`, `%`, `Usage`; `Display` is hidden at `:4154-4162`).
  - Extrusion-role rows show time, percent and the two usage cells: filament meters and compact weight
    (`:4606-4614`, `used_filament_per_role` `:4370-4378`).
  - The Travel row shows time and percent (`:4608-4617`) and the two usage cells: travel distance and compact
    travel move count (`print_statistics.total_travel_distance`, `:4612-4617`).
  - Option rows show the stats in `option_stats` (`:4724-4752`): a move type's Normal time and percent,
    format distance, and compact move count. Only `Wipes`, `Retractions`, `Unretractions` and `Seams` have a
    distance cell; `Seams` uses `total_seam_gap_distance + total_seam_scarf_distance` when that sum is positive
    (`:4747-4748`). `ToolChanges` takes its time from
    `total_filament_load_time + total_filament_unload_time + total_tool_change_time` (`:4741-4744`), and has no
    distance cell. A missing distance moves its count cell one column left (`:4764-4765`). Option labels are
    `Wipe`, `Retract`, `Unretract`, `Seams`, `Filament changes`, `Travel` (`:4784-4807`).
- **Filament view (`ColorPrint`).** The table is built at `GCodeViewer.cpp:3749-3767,4044-4141`; its only
  footer lines are `Filament change times` (`format_compact_count(total_filament_changes)`), `Tool changes`
  (`format_compact_count(total_extruder_changes)`), and `Cost` (`PrintStatistics::total_cost`, `%.2f`)
  (`:5086-5106`). The Options section under the Filament view lists the used display options
  (`:5614-5622`); with the two-column layout it has no time, percent, distance or count cells.
- **No ColorPrint detail blocks.** `color_print_ranges` is defined at `:4285-4322` but only referenced by the
  commented-out call at `:4973-4976`. Partial print records (`Print`, `Pause`, `Color change`) are built at
  `:5136-5250` but their only drawing block is commented out at `:5255-5280`. No line draws "Printed colors",
  "Color-change layer brackets", "Partial print records" or "Partial usage unavailable"; all four blocks,
  their tests and the core structures used only by them are removed.
- **Core sources of the missing totals.** Filament-change counters:
  `GCodeProcessor.cpp:7527-7690` (`total_filament_changes`, `total_extruder_changes`, load/unload/tool-change
  times). Travel moves: `:7767-7770`. Seam gap and scarf distance additions:
  `GCode.cpp:8624-8804` (perimeter loops only). Per-move-type counts, times and distances:
  `GCodeViewer.cpp:1713-1731` (non-internal moves, f32 sums).

## Included behaviour

1. The FeatureType legend renders role rows, the Travel row and the used option rows in one list with the
   `Line Type`, `Time`, `%`, `Usage` headers. Usage cells carry role filament meters/grams, Travel
   distance/moves, and option distance/count exactly in the source columns; a missing distance places the
   count in the first usage column.
2. The Filament view keeps its usage table, hides the `Display` header text as the original does, and adds
   the footer lines `Filament change times`, `Tool changes` and `Cost` using core totals.
3. The Filament view lists its used options with colour swatch, label and display checkbox.
4. Core computes and transports all missing totals and move-type statistics; web code only formats them.
5. The four invented ColorPrint detail blocks, their component, CSS, tests and now-unused core
   `color_print_legend`/`ColorPrintLegend` code are removed.

## Verification

- Unit tests for the option/usage formatting and column placement (`web/scripts/legend-rows.test.mjs`).
- Core test for the new Filament legend statistics.
- Browser Preview E2E (`web/e2e/filamentView.ts`, `web/e2e/roleTimes.ts`) compares the whole Filament view
  table, hidden Display header, footer and options, and FeatureType usage/option rows against the upstream
  move oracle.
