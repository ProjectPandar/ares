# Tree support and outer brim on belt placements

## Native behavior

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) generates support before the belt brim (`src/libslic3r/Print.cpp:3519–3537`). The belt brim is not the flat-bed brim: `src/libslic3r/Brim.cpp:936–945` returns without generating the ordinary plate brim for belt printers. `src/libslic3r/BeltBrim.cpp:403–435` instead computes each owner's belt-brim obstacles from model slices and that owner's installed support fills, using `support_fills.polygons_covered_by_spacing()`; foreign support is not added to another owner's obstacle set. `BeltBrim.cpp:561–595` uses half the band height to match model/support layers and applies the same lookup to the apron.

Native accepts by-layer two-placement overhang projects with one filament, build-plate-only automatic tree support, and a 4 mm outer-only brim. For both `default` and `tree_slim`, Native emits support and brim at X30 in the saved-project tests and at X45 in the runtime witness. On the accepted Ares tip `9e94c44ab`, these projects are rejected before emission as `belt_printer: support`. Both styles already match Native's complete ordered output with brim disabled.

## Scope

Admit exactly two placements of one source object, one configured and used logical filament, by-layer X-axis slicing, automatic tree support with `support_on_build_plate_only = 1`, and positive-width `outer_only` brim. Use the existing `enabled()` belt-brim rule for the inclusive absolute angle range of 1° to 85°. Angles other than the witnessed X30 and X45 rely on that rule. Support styles are limited to `default` and `tree_slim`. Keep raft layers, enforced support layers, painted support, support volumes, purge, additional filament slots, other tree styles, and other brim styles outside this slice. Preserve existing tree-support admission and all existing rejection behavior outside this combination.

Reuse the installed tree support layers and the owner-local belt-brim obstacle path. At each band, match the first installed owner support layer within the existing half-band-height tolerance and add that layer's spacing coverage with zero epsilon. Include both tree base and interface coverage when installed; do not use foreign support or merged support islands. Preserve the existing model-slice obstacles, owner shifts, band ordering, tool ordering, and emitted support paths. If the existing support coverage path already represents tree support correctly, change only the admission seam; if it does not, report the first complete ordered G-code difference before expanding the geometry change.

The bounded implementation may share a support-plus-brim admission helper with the accepted Grid case, but must retain the style and build-plate-only restrictions above. Do not generalize all tree support, all placements, or all brim styles.

## Restriction-test history

Three independent changes touch the historical Ares-only unsupported test:

1. W6 `8dabd1677` removes its `raft` subcase.
2. W8 `d2f10675d` removes its `brim` subcase and renames the remaining test to `keeps_tree_and_raft_with_belt_support_unsupported`.
3. This tree-plus-brim slice removes the remaining `tree` subcase because Native accepts tree support with brim.

When these changes are assembled, no subcase remains in that historical restriction test; the test should be removed rather than retaining an Ares-only rejection. Keep any independent Native-backed tree-support and raft validations elsewhere.

## Verification

Use public CLI cases for both `default` and `tree_slim`: tree support plus outer brim, tree support without brim, and the existing Grid support plus outer-brim control. In official and seeded lanes, require Native support and brim role output, compare complete ordered G-code with only generator/vendor timestamp normalization, and require owner-local clipping to alter the brim relative to the no-brim control. Do not assert raw move counts. Before the fix, only the two combined tree-plus-brim cases should reject in Ares with `belt_printer: support`; the no-brim tree controls and existing Grid controls must remain passing. Afterward, require the exact focused names, no Native skips, no belt broad pass-to-fail changes, raw control bytes unchanged, and all static checks.
