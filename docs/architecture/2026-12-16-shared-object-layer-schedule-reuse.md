# Shared print-object layer schedule reuse

## Scope

Upstream print objects with identical meshes, transforms and per-object
configuration share the representative object's sliced layers. The sharing
predicate intentionally ignores `layer_config_ranges`, so a clone without its
own ranges still receives the representative's range-derived layer schedule.
This slice ports that behavior to Ares range/profile planning.

Upstream boundary (`src/libslic3r`):

- `Print.cpp:3314-3358` `is_print_object_the_same` checks the exact print
  transform matrix, volume count, object configuration and extruder presence,
  each volume's type, shared mesh pointer, transform, extruder presence/value,
  supported/seam/MMU/fuzzy facet annotations and full configuration, plus the
  stored object layer-height profile and object configuration. It does not
  compare `layer_config_ranges`.
- `Print.cpp:3360-3380` selects the first earlier non-shared print object as
  representative, iterating `m_objects` in model-object and sorted-transform
  order; `belt_printer` disables sharing.
- `Print.cpp:3155-3179` `PrintObject::copy_layers_from_shared_object` copies
  the representative's layers and support layers; the clone is not sliced.
- `PrintApply.cpp:184-265` groups instances by the print transform after
  clearing XY translation and sorting transforms, with separate belt copies.
- `PrintObject.cpp:3805-3833` selects a stored profile or regenerates from
  `layer_config_ranges`; `Slicing.cpp:232-304` builds the profile from ranges.

Ares boundary:

- `project/domain/sharing.rs` owns `shares_print_toolpaths` but omits
  `seam_facets`, precise-seam volume type, and object-level region overrides
  compared by upstream.
- `project/effective_config/grouping.rs`, `candidates.rs` and `types.rs` build
  the print-object groups and resolved range candidates.
- `project_slice/planning.rs` selects the profile per resolved object;
  `capabilities.rs` and `raw_intersections.rs` validate stored/range data.
- `project_slice/gcode_emit/motion/shared_reversals.rs` currently recomputes a
  separate sharing representative only for reversal carryover.

## Decisions

1. `shares_print_toolpaths` is aligned with `is_print_object_the_same`:
   compare object and region overrides, each volume's type including precise
   seam subtype, mesh identity, transform, supported/seam/MMU/fuzzy annotations,
   and region overrides, plus the stored `layer_height_profile`. It continues
   to omit `layer_config_ranges`, matching upstream.
2. Representative selection runs once over print objects in upstream order
   (source-object order, then sorted transform groups) with exact transform
   equality. A belt printer disables sharing. Each resolved print-object group
   records its earlier representative, and motion reversal ownership consumes
   that same representative instead of recomputing it.
3. Ares reuses the representative's inputs rather than copying layer objects:
   a shared source object carries the representative's
   `schedule_source_object_index`, and its resolved range data
   (`layer_candidates`, `gradient_volume_slots`, `all_regions`) plus profile
   and ranges come from that source object. Geometry, volume transforms and
   print transforms remain owned by the clone. When a source object's transform
   groups map to different representatives, it retains its own schedule.
4. Planning, range validation, and print-height inspection read the effective
   schedule source. Object-extruder collection, raw shrink compensation, and
   usage still inspect every model object's own raw ranges where upstream does.
5. Object profiles on two otherwise identical objects still prevent sharing
   because the stored profile is part of the predicate. Modifiers and painted
   seam facets also prevent sharing.
6. Upstream avoids re-slicing the clone by copying layer pointers in
   `copy_layers_from_shared_object`. Ares recomputes geometry from the same
   representative inputs for this slice; reusing the sliced layer geometry is
   deferred to a performance follow-up.

## Included and deferred

Included: the plain `--slice 1 --outputdir` schedule witness for two
Native-resaved identical objects where the first has the 0.3-0.6 mm range at
0.1 mm height and the second has no ranges, plus absent, stored-profile,
modifier and seam-painted sibling controls.

Deferred: selected-plate archive export of the ranges witness; that check
belongs with the stored-member export series after its predecessor lands.
Also deferred: layer-geometry caching for shared clones, and per-print-object
schedule divergence when transform groups of one source object map to separate
representatives.
