# Extra overhang perimeters require a lower layer, not nonempty lower slices

Status: implemented (`perimeters/classic/extra_perimeters/apply.rs`).

## Source boundary

`PerimeterGenerator::apply_extra_perimeters` (`OrcaSlicer/src/libslic3r/PerimeterGenerator.cpp:1333-1360`) enables the nested overhang loops only when `this->lower_slices != nullptr` (line 1335). `lower_slices` is the pointer to the previous `Layer`'s slice list, set whenever a lower layer object exists. An empty lower slice list is still a non-null pointer: `process_classic` builds `m_lower_slices_polygons = offset(*this->lower_slices, ...)` (line 1490), which is empty for that layer, so `generate_extra_perimeters_over_overhangs` treats the whole infill area as overhang and emits the nested loops.

Ares `perimeters/classic/extra_perimeters/apply.rs::context` previously called `traversal.lower_slices(index)?`. That helper skips layers whose `PerimeterInputRecord` is absent (`Option::flatten().next()`) and therefore returns `None` when the preceding physical layers have no slice records, even though the lower layer pointer exists. On `support-continuity/floating-indep0.3mf` with `extra_perimeters_on_overhangs=1`, layer 20.2 (the first nonempty layer after empty layers) lost its nested overhang perimeter in Ares (native 68 nested moves; Ares only the two outer loops, then bridge).

## Fix boundary

Check `record.lower_layer_index?` instead; this is the `Layer*` predecessor identity from `PerimeterInputRecord` and exists for every layer after the first, matching `lower_slices != nullptr`. The lower polygons still come from `prelude.records[index].lower_slices_polygons` (the offset of the lower slices, empty when those slices are empty), matching line 1490.
