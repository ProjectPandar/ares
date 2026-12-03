# Two negative volumes on one belt placement

## OrcaSlicer source

OrcaSlicer v2.5.0 at `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19` applies `BeltSliceStrategy::apply_preslice_transforms` to the owning placement. The strategy rotates the placement and derives the shared lift from printable model-part vertices and the belt floor. `slice_volumes_inner` includes the negative meshes and `slice_volume` composes each mesh's volume matrix with the owner transform. [BeltSliceStrategy.cpp:12–75](../../OrcaSlicer/src/libslic3r/BeltSliceStrategy.cpp#L12) · [PrintObjectSlice.cpp:109–125 and 171–233](../../OrcaSlicer/src/libslic3r/PrintObjectSlice.cpp#L171)

`slices_to_regions` subtracts each negative slice from the overlapping precursor regions in volume order. `applyNegtiveVolumes` collects negative slices and subtracts them from grouped printable islands. [PrintObjectSlice.cpp:488–510](../../OrcaSlicer/src/libslic3r/PrintObjectSlice.cpp#L488) · [PrintObjectSlice.cpp:676–690](../../OrcaSlicer/src/libslic3r/PrintObjectSlice.cpp#L676)

## Ares boundary

The base combines `c893d393e` with the accepted overhang reference-speed chain through `d12c0d7a3`. `project_slice::belt::admit` checks the printable model part and currently requires exactly two volumes when a negative volume is present. Extend this gate to admit one printable model part and two negative volumes on a plate with one printable placement and one configured filament slot. The existing owner transform in `raw_intersections::slice_projected_objects` and ordered subtraction in `region_slices::complex` cover both cutter meshes. Other three-volume compositions, larger compositions, additional placements, and multiple configured filament slots are outside this slice. [Admission gate](../../crates/ares-core/src/project_slice/belt.rs#L57) · [Region subtraction](../../crates/ares-core/src/project_slice/region_slices/complex.rs#L63)

## CLI parity

Use the stock IdeaFormer IR3 V2 0.4 mm project with one cube and two disjoint `10 × 10 × 2 mm` cutters at `(2, 6, 0)` and `(-7, -6, 0)` relative to the cube. Both Native lanes emit 41 layers. Compare complete ordered G-code with generator-only normalization through `--slice 1 --outputdir out`. The clean tests commit should report the belt volume rejection for the pair in Ares after Native emits its G-code. Each cutter alone acts as a control. The second cutter also checks the accepted reference-speed fix at the overhang segment. After admission, require complete parity for the pair and both controls, and compare fresh broad belt suites on the combined base and tip in each lane.
