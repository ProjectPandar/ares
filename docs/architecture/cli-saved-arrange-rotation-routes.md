# Forward saved-project arrangement rotation through preset changes

OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) reads `--allow-rotations` once and assigns it to `ArrangeParams::allow_rotations` before packing (`OrcaSlicer.cpp:1597–1599,5964,6011–6033`). The ordinary branch does this whether the CLI retained, refreshed or replaced presets, and whether it selected one plate or all plates.

Reuse the parsed `DirectArrangeArgs::allow_rotations` and `SlicerContext` field in the existing top-level saved 3MF `--arrange 1` paths:

- Positive selection with `--load-settings` or `--load-filaments`: carry the bool in `ReplacementCliBytes` through `load_profile_slice` to the selected-plate arranger.
- Positive selection with `--uptodate`: carry the bool in the refresh branch's `SavedCliBytes` to the selected-plate arranger.
- `--slice 0 --uptodate` with a larger effective bed: carry the bool through `slice_project_plates_to_sink` and the existing bed-growth gate to the global CLI arranger.

Both packers already map `ArrangeSettings::enable_rotation` to `ArrangeParams`. Leave arrangement eligibility, preset precedence, defaults and error mapping unchanged. In Ares the embedded all-plate branch sets `force_arrange: false` regardless of this option; enabling arrangement there is a separate force-gate port. Forced sliced 3MF export is also deferred.

## Verification

In both official and seeded lanes, start from a saved 68 × 8 mm prism with a 52 × 92 mm CoreXY bed. Matching replacement presets retain the bed; refresh presets enlarge it to 56 × 96 mm. For each supported route, run Native before Ares with a positive plate selector or `--slice 0` as appropriate. Bare `--allow-rotations` must place the prism and slice successfully. A fitting prism with rotation omitted or explicitly off checks unchanged behavior. Use the full normalized G-code, inventory and report. The narrow-bed rotation-off error/status mismatch is not an assertion of this slice.
