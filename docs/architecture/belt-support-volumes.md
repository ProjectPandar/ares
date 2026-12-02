# Support volumes on belt placements

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) creates a separate `PrintObject` for each belt placement (`src/libslic3r/PrintApply.cpp:1945–1959`). `PrintObject::slice_support_volumes` uses that owner's layer planes and `trafo_sliced` for both annotation kinds (`Print.hpp:526–527`, `PrintObjectSlice.cpp:1738–1795`). `BeltSliceStrategy.cpp:12–30,54–75` applies the belt rotation and derives the floor-aware Z shift from printable parts, without including the annotation bounds.

`PrintObject::_generate_support_material` runs normal support in the local belt frame and restores the global layer offset afterwards (`PrintObject.cpp:998–1002,5088–5125`). The normal contact pass collects annotations, subtracts blockers from automatic overhangs, and adds contacts where enforcers intersect unsupported model slices (`Support/SupportMaterial.cpp:1404–1423,1592–1597,1741–1761,2196–2202`). A volume alone does not enable support (`Print.hpp:506–511`, `Print.cpp:2654–2665`).

## Rust scope

`crates/ares-core/src/project_slice/belt.rs` admits one nonempty model part and one support annotation volume with one configured logical slot, on the existing tilted belt path. With support enabled, this covers Grid NormalAuto with a blocker and Grid NormalManual with an enforcer. With support disabled and zero enforced layers, either annotation is inert and may accompany the model part. The active cases do not broaden manual support without an enforcer or support with multiple printable volumes. Mixed annotations, modifiers or cutters alongside annotations, support paint, other active support types or styles, enforced-layer combinations with annotations, and raft or brim combinations remain outside this slice. Preserve missing-model-part, multi-slot, single-placement negative-volume, and unrelated rejection rules.

`project_slice/support_material/project/annotations.rs::slice_volumes` reuses `plan.belt_slice.centered_transform` when present, as model intersections do. Non-belt annotation slicing keeps its current centered transform. Retain the existing volume transform, layer planes, slicing, contacts, support generation, and emission.

## Public CLI parity

Slice synthetic 3MF projects through both pinned Native lanes and Ares with resources installed. Check full ordered G-code after generator normalization. Witness positive extrusion on each printed copy: partial blockers reduce base and interface extrusion relative to the unmarked automatic control; a full blocker removes both without removing either model copy; manual enforcers add both where an unmarked manual project prints none. Use shared-layer and staggered copies, a single-placement enforcer, and disabled annotations with otherwise identical model output. Preserve independent rejection cases for unsupported combinations.
