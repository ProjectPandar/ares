# Belt negative volume on one placement

## OrcaSlicer source

In OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`), `slice_volumes_inner` includes negative meshes in the volume slicing pass. It calls `BeltSliceStrategy::apply_preslice_transforms` on the owning placement before `slice_volume` composes that transform with the mesh's volume matrix. The belt strategy rotates the placement and derives the shared Z lift from printable model-part vertices and the belt floor. [PrintObjectSlice.cpp:109–125, 171–233](../../OrcaSlicer/src/libslic3r/PrintObjectSlice.cpp#L171) · [BeltSliceStrategy.cpp:12–75](../../OrcaSlicer/src/libslic3r/BeltSliceStrategy.cpp#L12)

`slices_to_regions` subtracts the negative slice from overlapping predecessor regions. `applyNegtiveVolumes` subtracts the combined negative slices from grouped printable islands. [PrintObjectSlice.cpp:488–510](../../OrcaSlicer/src/libslic3r/PrintObjectSlice.cpp#L488) · [PrintObjectSlice.cpp:676–690](../../OrcaSlicer/src/libslic3r/PrintObjectSlice.cpp#L676)

## Ares boundary

On `4cffa89ae`, `project_slice::belt::admit` rejects negative volumes at the volume type check. The accepted `740f02188` branch adds negative volumes for multiple placements but explicitly rejects `NegativeVolume` when `placements == 1`. Both branches enforce a single configured filament slot for multipart objects. [Requested base gate](../../crates/ares-core/src/project_slice/belt.rs#L60) · [Accepted branch gate](https://github.com/ProjectPandar/ares/blob/740f0218880be3b04ff679b660dd8f6c82c6181c/crates/ares-core/src/project_slice/belt.rs#L60)

Admit one printable model part and one negative volume on a plate with one printable placement and one configured filament slot, subject to the existing belt validation. Reuse `BeltSlice::centered_transform` in `raw_intersections::slice_projected_objects` and the existing predecessor subtraction in `region_slices::complex`. Scope is the witnessed pair of volumes. Other volume combinations, including multipart with multiple materials, require separate parity coverage.

## CLI parity

Slice the stock IdeaFormer IR3 V2 0.4 mm fixture via `ares --slice 1 --outputdir out input.3mf` and the same Native CLI command in Official and Seeded. The negative volume intersects a single cube. Native must emit 41 layers and Ares must match the complete ordered G-code after standard generator normalization. Run the single-part control from the same stock profile through the same comparison. On the base, the control succeeds and the negative fixture fails after Native produces G-code.
