# Saved sliced painted brim at width zero

## Boundary

Upstream `PrintObject::has_brim()` (`Print.hpp:419-423`) is

```cpp
((brim_type != btNoBrim && brim_width > 0.) || brim_type == btAutoBrim
  || (brim_type == btPainted && !model_object()->brim_points.empty()))
&& !has_raft()
```

The third arm counts a painted object with loaded brim points as
brimmed at any width, including exactly zero. The test is the raw
loaded point list (`model_object()->brim_points`), not the z-filtered
ear centers `make_brim_ears` later derives (`Brim.cpp:411-428`).

`Print::has_brim()` is the any-over-objects form (`Print.cpp:852-854`).
Its consumers include the `make_brim` gate and defined-box recording
(`Print.cpp:3863`, `Brim.cpp:963-984`), skirt grouping
(`Print.cpp:3895`), the first-layer bbox replacement
(`Print.cpp:3220`), extruder collection (`PrintRegion.cpp:117`),
support trimming (`SupportCommon.cpp:416`, `TreeSupport.cpp:2137`), and
the spiral-vase first-layer gate (`GCode.cpp:6659`).

Brim generation itself has no width condition for painted ears:
`make_brim_ears` early-returns only on an empty point set
(`Brim.cpp:354-361`) and sizes each disc from the point radius
(`Brim.cpp:395-457`); `outer_inner_brim_area` routes painted objects
to it whenever `has_outer_brim`/`has_inner_brim` hold
(`Brim.cpp:501-503,582-594`), independent of `brim_width`.

Ares carries the predicate as `supported_brim` in
`project/effective_config/usage.rs`, a duplicate in
`project_slice/extruders.rs`, and two inline copies in
`support_material/project.rs` and
`support_material/project/tree_input.rs`. None has the painted arm, so
a `brim_type=painted`, `brim_width=0` object with points is treated as
brimless everywhere: no ears are generated (`gcode_emit/brim.rs`
generation gate plus its `emits_brim`/width early returns), and the
first-layer footprint/center gates skip the support coverage and brim
bounds (`footprint/first_layer.rs`).

## Included behaviour

- One predicate mirroring `Print.hpp:419-423`, written once in
  `usage.rs` and called from every site that carries a copy today
  (usage collection, mixed-temperature validation, project-object
  extruders, support-entry spacing, support-material per-object and
  tree inputs, brim generation gate, first-layer footprint and
  center). Raw-point presence is threaded from the source
  `ProjectObject`; the arm reads the loaded point list, not the
  filtered ear centers. The extruders duplicate and both inline
  support copies are deleted in favour of the one function.
- Brim generation gates widen only where upstream has no width
  condition: a painted object with raw points emits brim area at
  width zero (`Brim.cpp:354-361,395-457,501-503,582-594`). Other brim
  types keep their width conditions unchanged.
- Measured effect on a Native-resaved bridge project seeded with
  `brim_type=painted`, `brim_width=0`, and one ear point, then
  Native-resaved again: Native writes the painted-ear `Brim` feature
  block in the first layer, plate bounds including the front support
  coverage (`[113,118,143,137.322586]`), and derived time/filament
  figures. Without points the same input is already byte-equal, so
  the no-points painted input is the control guard.

## Deferred behaviour

- Wipe-tower `bbox_objects` entry and its `bbox_all` merge
  (`OrcaSlicer.cpp:8026-8042`); its `area`/`layer_height` are never
  assigned upstream, so that slice needs its own ruling.
- Plate `filament_ids`/`filament_colors` breadth
  (`OrcaSlicer.cpp:8045-8049`).
- Belt brim (`Print.hpp:431` `has_belt_brim`, a deliberately separate
  predicate) and the spiral-vase caller, which reads brim-plan
  presence rather than the predicate; a painted object whose points
  are all filtered out by the ear z-filter keeps the defined-box
  behaviour through the predicate gates above but generates no plan.

## Witnesses

Measured at this slice's base in both lanes, Native first, on the
tracked bridge fixture Native-resaved unsliced, sliced with
`--slice 1 --arrange 0 --export-3mf`:

- Painted, width 0, no points (control): both engines write the same
  archive (13 members; G-code equal modulo the generated-by line).
- Painted, width 0, one ear point (Native-resaved input): Native
  writes 14 members with the ear block in `plate_1.gcode` and plate
  bounds `[113,118,143,137.322586]`; Ares writes no ears and bounds
  `[113,123,143,133]`. `slice_info.config` differs only in the derived
  prediction and first-layer time.
