# Automatic brim masks from every object's first-layer island

A printable object's first-layer island occupies printable area even when its automatic brim width evaluates to zero. OrcaSlicer adds the gap-offset island for every object to both `no_brim_area` and `objectIslands` while it builds the per-instance brim maps. The shared `no_brim_area` is subtracted from every brim area before contact retention. `objectIslands` remains the separate collection that retains brim pieces which contact a model island. This applies to automatic brim, `no_brim`, and explicit outer-brim modes according to their existing mode-specific mask rules. [Brim.cpp:501–518](https://github.com/OrcaSlicer/OrcaSlicer/blob/40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19/src/libslic3r/Brim.cpp#L501-L518), [Brim.cpp:609–628](https://github.com/OrcaSlicer/OrcaSlicer/blob/40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19/src/libslic3r/Brim.cpp#L609-L628), and [Brim.cpp:715–721](https://github.com/OrcaSlicer/OrcaSlicer/blob/40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19/src/libslic3r/Brim.cpp#L715-L721).

Ares collects every available gap-offset island for contact retention in `crates/ares-core/src/project_slice/gcode_emit/brim.rs:129–139`. Automatic brim also relies on `outer::area` to contribute clipping masks. When the computed width is zero, `brim/auto.rs:205–226` skips that call. Collect the translated gap-offset first-layer island for clipping independently of width selection and brim emission, using the same geometry already collected for retention.

The [disabled-neighbor mask](disabled-neighbor-brim-mask.md) from `c0c0494b0` already supplies the gap-offset island and mode-specific contour and hole masks for `no_brim` and zero-width `outer_only`. Keep those mode-specific masks and reuse the shared `no_brim_area` that receives them. The gap-offset island requirement applies to the shared clip pass for both combined and uncombined brims. Contact retention, support masks, bed and per-tool exclusions, and uncombined claimed-area subtraction follow their existing rules.

## Witness and controls

Use three asymmetric tetrahedron STLs with the stock Ender-3 0.4 mm, 0.20 mm layer, and Generic PLA settings. Run direct `--slice 0 --arrange 1` with no `--orient` in both Official and Seeded lanes. Native runs first. Compare the complete ordered G-code after removing only the generator line, together with output inventory and normalized result JSON.

The automatic-brim witness uses all three STLs. The computed zero-width automatic-brim owners must contribute their gap-offset islands to clipping, preventing the remaining automatic brim from entering their first-layer footprints. The no-brim control uses the same three inputs with `brim_type=no_brim`. The explicit control uses the same three inputs with `brim_type=outer_only` and `brim_width=3 mm`. The no-brim and explicit controls currently match Native and protect the accepted W2 behavior and the ordinary emitting path.

At normalized line 191, Ares emits an `M73` update one move earlier than OrcaSlicer. The first motion difference is the travel into the brim at line 288. Progress export uses elapsed time from the motion cache and the total estimate for the complete print, so downstream brim changes can move an earlier progress threshold. Treat line 191 as an expected consequence of the changed brim paths and verify that prediction with the complete ordered comparison after correcting the mask. The existing progress estimator and comparison rules apply. [GCodeProcessor.cpp:1446–1472](https://github.com/OrcaSlicer/OrcaSlicer/blob/40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19/src/libslic3r/GCode/GCodeProcessor.cpp#L1446-L1472) and [Ares progress export](../../crates/ares-core/src/project_slice/gcode_emit/processor/export_stream.rs#L119).

## Invariants

- Add every object’s gap-offset first-layer island to `no_brim_area` for the clipping pass, including an automatic-brim owner whose computed width is zero.
- Keep the same translated per-instance mask geometry and the existing mode-specific contour and hole masks.
- Keep `objectIslands` as the independent contact-retention input.
- Run clipping before contact retention and uncombined claimed-area subtraction, matching the current orchestration.
- Preserve exact output inventory, normalized reports, and complete ordered G-code comparisons in both lanes.
- Do not change the orientation, arrangement, or direct STL dispatch paths.
- Do not relax comparison normalization for `M73` or any other output.

Source references use OrcaSlicer v2.5.0 at `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.
