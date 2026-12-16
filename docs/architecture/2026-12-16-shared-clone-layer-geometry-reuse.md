# Shared-clone layer geometry reuse

## Boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) selects one
print object per group of identical print objects (`Print.cpp:3314-3380`).
`need_slicing_objects` excludes the shared clones from slicing
(`Print.cpp:3427`), perimeter generation (`Print.cpp:3447-3449`), infill
(`Print.cpp:3477`), support generation (`Print.cpp:3523-3525`) and overhang
lift detection (`Print.cpp:3546-3548`). Before G-code generation,
`copy_layers_from_shared_object` (`Print.cpp:3155-3179`, called at
`Print.cpp:3590-3592`) gives every clone the representative's `m_layers`,
`m_support_layers`, `firstLayerObjSliceByVolume` and
`firstLayerObjSliceByGroups`; `copy_layers_overhang_from_shared_object`
(`Print.cpp:3182-3192`) copies overhang data.

Ares previously shared only the layer-range/profile source for such objects:
planning and every geometry stage still ran once per print object. This port
runs the geometry pipeline once per shared representative and populates the
clones from the representative's prepared geometry before the per-object
post-processing stages. Seam placement, path simplification and G-code
emission remain per print object, matching `Print.cpp:3540-3592` and
`SeamPlacer.cpp:2115-2172`.

## Representative layout

`ResolvedPrintObjectConfig.representative` already records the earlier print
object `(source object, transform group)` selected by
`shares_print_toolpaths`; belt printers keep self representatives and
therefore never share.

A flattened print-object layout maps each resolved print-object transform
group to a geometry slot. A group is a shared clone only when:

- its `representative` is an earlier source object and transform group;
- the representative group is itself a geometry slot;
- the transform groups are equal;
- the resolved layer candidates, gradient volume slots and region options are
  equal.

The last check keeps mixed-representative range schedules conservative: a
clone with different resolved region data keeps its own geometry instead of
copying the representative's. Non-eligible groups remain their own geometry
slots.

## Reused geometry

The geometry pipeline receives only the geometry slots:

- planning and raw mesh slicing (`project_slice/state.rs`,
  `project_slice/raw_intersections.rs`);
- pre-closing unions, closing, largest contours and simplification
  (`project_slice/load_stages.rs`);
- region bounds and complex region slices (`project_slice/load_stages.rs`);
- conical overhang, painted/fuzzy regions, interlocking and XY compensation
  (`project_slice/compensation` and region stages);
- perimeter input contexts, classic/Arachne perimeters and redistribution
  (`project_slice/perimeters`);
- surface detection, shells, infill combination, fills and thin fills
  (`project_slice/prepare_infill.rs`, `project_slice/fill_entities.rs`);
- support generation and extrusion islands (`project_slice/support_material`,
  `project_slice/extrusion_islands.rs`).

Every stage that flattens resolved print objects filters to the same geometry
slots so object vectors remain aligned. Per-object resolved lookups by
`(source_object_index, transform_index)` continue to use the full resolved
configuration.

Before overhang/curl estimation, path simplification, seam placement and
G-code emission, shared clones are inserted at their original print-object
positions. The representative's ordered layers, support layers, top surfaces,
wiping volumes, surface-type records and classic traversal object chain are
cloned. Each clone keeps its own source-object and transform identity:
`PlannedPrintObject` and perimeter input records are rewritten to the clone's
identity, while resolved configuration, instance lists, labels and placement
come from the full resolved project. Candidate geometry, seam selection,
path simplification and emission therefore still run per print object.

## Invariants

- Output is byte-identical to slicing each print object separately: geometry
  inputs are equal for reused clones, and post-geometry stages run per clone
  with the clone identity.
- Belt printers never share geometry.
- Mixed-representative schedules and the conservative fallback for differing
  resolved region data leave existing schedules unchanged.
- Reuse is a cache only: any toggling of the sharing predicate or resolved
  region data changes eligibility without changing slice semantics.
