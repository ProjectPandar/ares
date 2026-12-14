# One cutter among two model parts on a belt

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) restores a `negative_part` as a negative volume in `src/libslic3r/Format/bbs_3mf.cpp` line 4529 and `Model.cpp` lines 2910–2916. The remaining source references are under `src/libslic3r`.

- `PrintApply.cpp` lines 1956–1959 create a print object for each belt instance. In `generate_print_object_regions`, lines 1156–1173 preserve volume order. Each model part gets a print region. A negative volume enters the same list with no region or parent.
- `PrintObjectSlice.cpp` lines 170–206 and 226–246 slice the parts and cutter in a shared frame. `BeltSliceStrategy::apply_preslice_transforms` in `BeltSliceStrategy.cpp` lines 12–77 derives the floor shift from the model parts. In `slices_to_regions`, `PrintObjectSlice.cpp` lines 497–505 subtract a negative slice from each overlapping nonnegative predecessor. A later model part stays in the volume sequence.
- `Print::object_extruders` in `Print.cpp` lines 689–714 collects assignments from regions and volumes. `ModelVolume::get_extruders` in `Model.cpp` lines 2713–2720 gives the negative volume no extruders.

## Rust boundary

Narrow the temporary single-placement restriction in the negative-volume arm of `crates/ares-core/src/project_slice/belt/volume_admission.rs`. Admit exactly two nonempty model parts and one cutter. Preserve the independent unused-slot, placement, nozzle, support and material checks. The existing `project/region_graph.rs` records the ordered regions and `project_slice/region_slices/complex.rs` subtracts overlapping predecessors. Reuse both unchanged. Larger compositions, changes to modifiers, copies, wall overrides, seam placement and floating-region diagnostics are deferred.

## Live comparisons

Use two saved IdeaFormer IR3 V2 projects. One has a single slot. The other uses only the second of two slots. Their cutter intersects the first model part and misses the spatially separate second part. Test the cutter between the parts and after both parts. Preserve the input order in each case.

In each slot configuration, also compare three ordinary parts, the two parts without the cutter, one part with one cutter, one part with two cutters and two placements of the original object. Compare the complete ordered CLI and public API G-code with Native, normalizing only the generator line. Compare the CLI reports with elapsed times normalized and the known floating-region notice for this cube isolated. Keep all other warnings and report fields in the comparison.
