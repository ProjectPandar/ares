# Planar Cut Slice B placement

Slice B extends horizontal Cut at `4f4e5d51a` with the three placement choices in Orca's After Cut section. Each kept half has its own choice. The input remains one full instance with one solid volume and a horizontal plane in bed millimetres. Angled planes, the Web Cut gizmo and controls, multi-instance selection, connectors, contour selection, and Cut to parts belong to later slices.

## Upstream behavior

The upstream pin is `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`. `OrcaSlicer/src/slic3r/GUI/Gizmos/GLGizmoCut.cpp:2983–3013` makes Place on cut and Flip mutually exclusive for each kept half. When both boxes are clear the part keeps its orientation. At `:3620–3637` the GUI passes the selected flags to `Cut::perform_with_plane`.

`OrcaSlicer/src/libslic3r/CutUtils.cpp:217–289` applies placement after splitting the mesh and constructing the result volumes. For the selected instance, Keep orientation adds no rotation. Place on cut uses the inverse cut rotation, with an additional X half-turn for the lower half. Flip uses an X half-turn. For the identity rotation of a horizontal cut, this gives the following instance rotations.

| Choice | Upper | Lower |
|---|---|---|
| Keep orientation | Identity | Identity |
| Place on cut | Identity | 180° about X |
| Flip | 180° about X | 180° about X |

`OrcaSlicer/src/slic3r/GUI/Plater.cpp:19480–19508` installs the pieces through `load_model_objects`, which calls `ensure_on_bed(false)` at `:10390` with `allow_negative_z` set to false. Compute the bed translation from the minimum Z of the rotated mesh, including the volume transform. The instance translation along Z can be negative even when the mesh rests on the bed. Preserve the instance XY offset and plate membership of each result. The GUI installation leaves the pieces at their original XY positions even if they overlap.

The pinned Native export probe witnessed all six single-half choices on the Slice A rectangular prism. Within each half, the volume transform and ordered mesh digest stayed identical across the choices. The upper cut face rested on the bed for Keep orientation and Place on cut, and ended at the top for Flip. The lower cut face rested on the bed for Place on cut and Flip, and ended at the top for Keep orientation. The two CLI lanes produced equal ordered G-code for each export. The prism's symmetry also made G-code equal across each half's three placement choices.

## Ares boundary

In `crates/ares-core/src/project/domain/cut.rs`, apply the choice for each half at the instance placement step. Keep the mesh split and volume centering from Slice A. Associate placement with Upper and Lower before filtering the results, so a lower-only cut still reads the lower choice. `crates/ares-core/src/plater/cut.rs` installs the final instances through the existing session operation. When the edit is replayed for slicing, use the stored instance transform.

Extend the existing `PlaterSession.cut(object, instance, z, keepUpper, keepLower)` with an optional final placement argument that carries one choice per half. Represent each choice as a single value to encode the GUI's mutually exclusive actions. A call without an override for a half uses the Slice A defaults of upper Place on cut and lower Keep orientation. Carry the choices through the existing worker edit and WASM cut binding. Validate invalid placement values at the public boundary before changing the session, using the existing error transport.

## Public API verification

Use a stock-preset 3MF containing one closed synthetic solid with different cross-sections at different Z heights in **both** retained halves. A rectangular frustum with unequal top and bottom footprints and an interior horizontal cut is one candidate. Choose an interior cut height with every input vertex strictly off the plane. Before using the fixture in the browser test, run the pinned export probe for all six choices. Slice the six exported archives on plate 1 through `official` (`scripts/orca-parity.sh`) and `seeded` (`scripts/orca-seeded-parity.sh`, seed 0). In each lane, check that Upper Flip differs from Upper Keep orientation and Lower Flip differs from Lower Keep orientation in a model extrusion move. A timestamp, settings line, or other metadata difference does not establish that the geometry made the orientation visible. Check that Ares on the Slice A base matches the Native default cuts for the selected fixture to isolate placement from any pre-existing slicing difference.

For each kept half and choice, open the same input through the browser's public session API, call `cut`, and slice plate 1. Compare that G-code in order to both Native CLI outputs for the same choice using only `web/e2e/orcaGcode.ts` normalization. Retain the Native archive, receipt, both CLI streams, Ares stream, and first differing line when the comparison fails. Check the public scene against the Native archive's mesh, component and build transforms. Confirm that the replacement geometry touches the bed and that the cut preserves the instance XY offset. For a call that keeps both halves with independent choices, compare the two placements to the Native export and exercise successful Web export with the overlapping pieces, as in Slice A.

### Failing-first

Run the tests-only commit against the implementation at `4f4e5d51a`. The harness forwards the optional placement argument to the **existing** JavaScript `PlaterSession.cut` method, using a test-only type for the proposed signature. On this base the method accepts the call and forwards only its original five parameters. Slice A therefore cuts and slices normally with its fixed placement. Use an explicit Upper Flip and Lower Flip on fresh copies of the asymmetric fixture to observe that the completed Ares slices disagree with the Native Flip streams in actual model extrusion. The equality test must reach that G-code comparison before checking the instance matrix for those cases. A missing method, type error, exception, or missing G-code file is a setup problem for this failing-first run. Record the first differing ordered line for each Native lane, including when one comparison already failed.

After implementation, rerun the same public assertions, including the default controls and Slice A cases, with the existing time budgets and zero retries. Check byte identity on the five existing slice paths that do not use these placement options.
