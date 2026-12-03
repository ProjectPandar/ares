# Negative volume and parameter modifier on one belt placement

## OrcaSlicer source

OrcaSlicer v2.5.0 at `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19` computes the placement tilt and lift in `BeltSliceStrategy::apply_preslice_transforms`, using printable model-part vertices and the belt floor. `slice_volumes_inner` applies the resulting owner transform to model parts, cutters, and modifiers with each volume's own matrix. [Owner transform](../../OrcaSlicer/src/libslic3r/BeltSliceStrategy.cpp#L12-L75) · [Mesh slicing](../../OrcaSlicer/src/libslic3r/PrintObjectSlice.cpp#L109-L125) · [Volume transform](../../OrcaSlicer/src/libslic3r/PrintObjectSlice.cpp#L171-L233)

`PrintApply` builds region records in volume order and associates each effective modifier with its parent region. `slices_to_regions` partitions the parent by intersection and difference when visiting a modifier, and subtracts a negative slice from overlapping preceding regions. For a model part followed by a cutter and modifier, the modifier partitions the remaining part. For a model part followed by a modifier and cutter, the cutter subtracts from both preceding regions where they overlap. [Region records](../../OrcaSlicer/src/libslic3r/PrintApply.cpp#L1156-L1196) · [Region slicing](../../OrcaSlicer/src/libslic3r/PrintObjectSlice.cpp#L479-L505)

## Ares boundary

`project_slice::belt::admit` is a temporary compatibility shell around the upstream belt slicing and ordered region behavior. Extend its negative-volume admission to one printable model part, one negative volume, and one parameter modifier on a plate with one printable placement and one configured filament slot. Cover both cutter and modifier orders using the existing owner-frame slicing and `region_slices::complex::compose_complex_region_slices`. [Belt admission](../../crates/ares-core/src/project_slice/belt.rs#L58) · [Region composition](../../crates/ares-core/src/project_slice/region_slices/complex.rs#L17)

Continue to reject support-volume combinations and other compositions containing a negative volume outside the existing part with one or two cutters and the new part with one cutter and one modifier. The existing multipart rejection also applies to plates with multiple printable placements or multiple configured filament slots.

## CLI parity

Slice a synthetic 10 mm cube on a stock IdeaFormer IR3 V2 0.4 mm project with a single Generic PLA slot. Use an overlapping cutter and a modifier that reduces the wall count from two to one. Exercise both cutter and modifier orders and compare complete ordered G-code with only the generator line normalized. Use the plain cube, cutter only, modifier only, and a modifier that retains the stock wall count as controls. Both OrcaSlicer reference builds slice the combined cases to 41 layers with matching motion for the two orders. Changing the wall count changes the combined toolpath relative to cutter only, and adding the cutter changes it relative to modifier only.
