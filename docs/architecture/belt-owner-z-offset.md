# Belt owner Z offset and Grid support clearance

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) assigns a separate `PrintObject` to each belt placement. `print_objects_from_model_object` removes XY translation from each object transform and adds a small ordinal perturbation to its existing Z for grouping. `PrintObject::slice` then computes a global Z offset for each owner. [PrintApply.cpp:193–218](../../OrcaSlicer/src/libslic3r/PrintApply.cpp#L193) · [PrintObjectSlice.cpp:965–1041](../../OrcaSlicer/src/libslic3r/PrintObjectSlice.cpp#L965)

## Offset construction

Replace the folded placement correction in `project_slice::belt::BeltSlice::new` with the three terms from `PrintObject::slice`, evaluated and accumulated in the source order:

1. Start with `min(belt_min_z, 0)` (the negative of the applied pre-slice lift).
2. Add `(T_fwd.linear() * center_offset).z()`, using the owner's unscaled XY center and zero Z.
3. Recover the bed shift by subtracting the center from the instance shift in scaled XY before unscaling. Form `d` with zero Z and add `(T_fwd.linear() * d - d).z()`. Preserve the vector subtraction before selecting Z.

Keep the upstream threshold for applying the offset to layer and belt-floor Z. Do not combine the two transformed terms or reassociate their additions: one bit of rounding in the offset can change the local print Z after the add/subtract round trip. [Ares offset construction](../../crates/ares-core/src/project_slice/belt.rs#L343) · [Native offset accumulation](../../OrcaSlicer/src/libslic3r/PrintObjectSlice.cpp#L995)

## Support frame and scope

Normal support generation removes the owner's offset before building contacts and restoring the installed layers to global Z. Keep this round trip and the strict layer-overlap comparison unchanged. For the stock IR3 V2 two-placement cantilever, the folded offset on the second owner changes whether the top contact is above the adjacent object-layer bottom. The overlap branch uses the configured 0.35 mm XY clearance instead of the 0.20 mm non-overlap clearance, changing support-interface motion. [PrintObject.cpp:5095–5127](../../OrcaSlicer/src/libslic3r/PrintObject.cpp#L5095) · [SupportMaterial.cpp:3354–3390](../../OrcaSlicer/src/libslic3r/Support/SupportMaterial.cpp#L3354) · [Ares support frame](../../crates/ares-core/src/project_slice/support_material/project/frame.rs#L22)

This changes output for already-admitted projects. Do not change admission, the support layer grid, or the trim comparison. Two enforcers on two placements are outside this slice.

## CLI parity

Use a synthetic cantilever with two lateral placements on the stock IdeaFormer IR3 V2 0.4 mm profile, one configured filament slot, and manual Grid support. Keep the stock 0.20 mm top gap and 0.35 mm XY gap. Compare one side enforcer and one full-width enforcer in separate projects. Each Native result must show outer-wall, support, and support-interface extrusion on both placements. Compare the complete ordered G-code against Native in Official and Seeded modes, normalizing only the generator line. Retain the existing shared-layer and staggered-layer Ender manual-enforcer cases as controls.
