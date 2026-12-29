# Preview Statistics of All Plates

## Source boundary

OrcaSlicer 2.5.5 (`GLCanvas3D.cpp`, `GCodeViewer.cpp`).

- The Preview plate toolbar has an all-plates statistics item when more than one plate is non-empty
  (`GLCanvas3D.cpp:7822-7831`). The only caller passing `force_selected = true` is
  `Plater.cpp:13879` at the end of `on_action_slice_all`, so a Slice All selects the item once the
  Preview is shown.
- The item's state follows the non-empty plates (`GLCanvas3D.cpp:10623-10648`): `sliced_plates_cnt`
  counts non-empty plates whose slice result is valid and ready for print; `percent` is that count over
  the non-empty plate count; zero is `UNSLICED`, all is `SLICED`, between is `SLICING`; any failed plate
  turns the item `SLICE_FAILED` and deselects it. The item is `Slice all` / `sliced / total` while
  unsliced or slicing, `Failed` / `sliced / total` on failure, and `All Plates` / `Stats` when sliced
  (`:10771-10834`).
- Selecting the item triggers Slice All when not failed and not running (`:10780-10790`); selecting a
  plate clears the all-plates selection (`:10908`). Switching back to the 3D view or loading files
  clears it (`Plater.cpp:12729,18474`).
- The table is drawn only when the item is selected, its state is `SLICED`, and every non-empty plate's
  slice result has moves (`GLCanvas3D.cpp:10647-10661`). `render_all_plates_stats` (`GCodeViewer.cpp:3452-3760`)
  sums the four per-extruder volume buckets over every non-empty plate's `get_extruders(true)` list
  (`PartPlate.cpp:3111-3126`), skipping extruder ids past the last plate's colour list. Columns are
  Filament, Model/Support/Flushed/Tower when any summed filament is non-zero, and Total when any non-Model
  column exists (`:3585-3668`). Each cell formats meters as `%.2f m` and compact grams as
  `%.2f g/kg/t`, using the first plate's diameters/densities and the last plate's filament colours
  (`:3482-3484,3563-3625,3690-3740`). Below the table it prints `Total estimation`, `Total time`
  (`short_time(get_time_dhms(total_time))`, f32 sum of Normal mode times) and `Total cost`
  (`%.2f`, f32 sum of each plate's `PrintStatistics::total_cost`) (`:3742-3760`).

## Included behaviour

1. The Preview plate toolbar shows the all-plates item only when more than one plate has instances.
   Its text/state follows the non-empty plates as above; clicking it selects the item and runs Slice All;
   clicking a plate clears the selection; leaving Preview clears it.
2. The statistics table is shown only while selected, every non-empty plate is sliced and ready for
   print, and every plate's result has moves. Otherwise the normal Preview stays visible.
3. The engine computes all sums and unit conversions from each slice result's core data and returns the
   ready-to-display column names, row cells, total time and total cost; the web view only renders them.
4. Any failure to obtain the table is shown, not swallowed.

## Verification

- Core test for the all-plates aggregation and formatting.
- Unit test for the item state transitions (`web/scripts/all-plates-state.test.mjs`).
- Browser E2E (`web/e2e/allPlatesStats.spec.ts`): the item is absent with one non-empty plate, appears with
  two; clicking it slices all and shows the table; selecting a plate or Prepare clears it; table rows,
  total time and total cost match the core result; an unsliced or move-less plate hides the table.
