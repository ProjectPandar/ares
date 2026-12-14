# CLI arrange: no GUI unprintable filter, unprintable items arranged, every object exported as STL

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

- **CLI global arrange** (`OrcaSlicer.cpp:5691-5711`): every instance that is
  not locked goes to `selected` when `ModelInstance::printable` is set, and to
  `unprintable` otherwise. Nothing else is filtered: no polygon-area or
  `printable_height` test. Both lists are arranged (`:6011-6012`), the
  printable ones against the bed with `arrange_cfg.printable_height` as a
  scoring input only. The unprintable items are arranged on their own,
  against the same shrunk bed (`get_shrink_bedpts`, `:5990`), and then moved
  to the virtual bed after the last plate (`:6078-6087`).
- **GUI arrange job** (`slic3r/GUI/Jobs/ArrangeJob.cpp:697-720`):
  `ArrangeJob::check_unprintable` moves items with an area below 0.001 or a
  height above `printable_height` to the unprintable list. This step belongs
  to the GUI job only. The GUI job never arranges `m_unprintable`; it only
  moves those items to the virtual bed (`:914-920`).
- **STL export** (`OrcaSlicer.cpp:6398-6403`): `CLI::export_models`
  (`:8332-8370`) walks `model.objects` in model order and writes each one with
  `store_stl(model_object)` (`Format/STL.cpp:53-57`). There is no plate
  filter, so an object outside the print volume after arrangement is
  exported at its arranged position.

## Ares today

- **Filter:** `plater/arrange_job.rs` applies `check_unprintable` for both
  `ArrangeOrigin::Gui` and `ArrangeOrigin::Cli`. A CLI object taller than
  `printable_height` is moved to the unprintable bed instead of being
  arranged onto the plate.
- **Unprintable items:** the global CLI path never arranges them. Each one
  keeps its loaded position, shifted onto the virtual bed. A saved project
  whose only instance is `printable="0"` at (5, 5) ends up at (5, -259);
  Native centres it at (110, -154).
- **Export:** `project_slice/cli_stl.rs::arranged_instance_placements` takes
  the STL placements from `plate.instances()`. The CLI rebuild's outside
  admission removes an outside instance from its plate, so such an object
  never reaches the export.

Example: a 10×10×120 tower under the default `printable_height` of 100,
or a mirrored box that stands 100.2 tall after `--orient 1`. Native exports
either one centred on the bed; Ares refuses the export with
"unsupported arranged STL export placement".

## Destination

- **`plater/arrange_job.rs`:** the `check_unprintable` partition runs only
  for `ArrangeOrigin::Gui`, the GUI/web arrange job. CLI arrangement keeps
  every selected item. After the selected items, it arranges the unprintable
  list on its own against the shrunk bed (`:6012`). The finalize step still
  moves that list to the virtual bed.
- **`project_slice/cli_stl.rs::arranged_instance_placements`:** returns one
  placement per instance of every project object, in project object order.
  That order is the model order after
  `rebuild_plates_after_arrangement`, as `CLI::export_models` uses it.

## Included

- Plain 3MF and STL inputs on the arranged `--export-stl` routes: plain
  arrange, `--convert-unit`, and `--orient 1` with arrange.
- The shared CLI arrange change. It also applies to `--slice` arrangement;
  the RR shows the arranging slice-route suites green in both lanes.
- Unprintable items on the global CLI arrange of a saved project
  (`--arrange 1 --export-3mf`).

## Deferred

- The `--slice` error string for an object taller than the print volume.
  Native reports "No object is fully inside the print volume…" from
  `OrcaSlicer.cpp:6563-6572`; Ares reports the empty-plate reason.
- `--orient` on a plain 3MF `--slice` (Ares refuses it).
- Multi-instance objects: `ModelObject::mesh()` merges every instance into
  one STL.
- The GUI/web route keeps `check_unprintable` unchanged.

## Witnesses

The tests stage the X1C preset (`printable_height` 250). Each witness is
compared byte-for-byte with live Native output in both lanes:

1. A 10×10×300 tower, arranged.
2. The same tower with `--convert-unit`, arranged. It is above the unit
   thresholds, so it is not converted.
3. A mirrored 260.2×50.5×20.6 box, `--orient 1` with arrange; orientation
   stands it 260.2 tall.
4. A saved single-object fixture with its instance moved to (5, 5) and set
   `printable="0"`, exported with `--arrange 1 --export-3mf`.
