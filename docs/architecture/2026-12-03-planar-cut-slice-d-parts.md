# Planar Cut Slice D: Cut to parts

Port OrcaSlicer's planar Cut to parts (`KeepAsParts`) on `f1a292a36`. The input is one full FFF instance with one nonempty solid volume, crossed by a planar cut. The output is one replacement object with one instance and two ordered solid volumes. Unlike keeping both as objects, the parts retain their relative position and land on the bed together.

## Orca behavior and Ares interface

At pin `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`, `GLGizmoCut.cpp:2996–3025` disables the independent keep and placement controls in this mode. Specifically, `:3019–3023` checks Cut to parts, forces both halves kept, and clears Place on cut and Flip. `:3620–3637` forwards these attributes to `Cut::perform_with_plane`.

`CutUtils.cpp:192–215,330–334` creates one result object. `process_solid_part_cut` adds the upper `_A` and lower `_B` solid volumes in that order to the same object; it does not create a lower object. `:59–75` applies the inverse of the clipping-space conversion to each resulting mesh, centers it as a new volume, and copies the source volume's config and material. `:217–250,380–382` resets the selected instance transformation without either half's placement rotation. `Plater.cpp:19480–19492,10390` installs the replacement and drops it as a single object, preserving XY and placing its lowest geometry on the bed. The component transforms preserve where the two halves meet; no arrangement or volume fusion occurs.

The public browser call is `PlaterSession.cut(object, instance, plane, { keepAsParts: true })`. It takes the same scalar bed height or oriented bed-space frame as the separate-object call. This form does not accept independent keep, Place on cut, or Flip choices. The existing `cut(object, instance, plane, keepUpper, keepLower, placement?)` call and its defaults remain unchanged.

Carry this result mode through the existing Cut request in `web/packages/ares-wasm-js/src/{platerSession,protocol,platerEdit}.ts` and `crates/ares-wasm/src/plater/transform.rs`. The Rust cut entry in `crates/ares-core/src/plater/cut.rs` validates the target and plane, then hands the mode to `project/domain/cut.rs`. Reuse the planar mesh split and cut-space conversion from Slices A–C. Build both centered volumes before replacing the object, keep the replacement on the source plate, and set its shared instance Z using the minimum of both placed volumes. Install and replay the same grouped edit for scene, save, and slice. Do not fold the live volume offsets into the instance or apply separate per-half drops first.

Deferred: multiple input volumes or instances; modifier/negative volumes; connectors/dowels; contour selection; groove; paint and cut metadata; planes that do not cross the solid into two nonempty halves; interactive gizmo. This slice ports only the single-solid planar group result, not a general assembly operation.

## Native witness and public verification

Use the stock-preset `tests/parity/planar-cut/cut-frustum.3mf`. The pinned Native probe calls `Cut::perform_with_plane`, installs with `ensure_on_bed(false)`, exports an unsliced split-model 3MF, and records a separate receipt for the reopened model.

| Case | Geometry | Native plate 1 after archive reopen |
|---|---|---|
| Horizontal Cut to parts, bed Z=5 | One instance; upper Z `[5,12]`, lower Z `[0,5]` mm, caps coincide at 5 mm. | Official and seed-0 seeded agree on 6,861 normalized lines. |
| Tilted Cut to parts, center `(136.25,134.75,5.5)`, roll/pitch/yaw `(-18,12,0)` degrees | One instance; upper Z `[2.041508,12]`, lower Z `[0,7.913745]` mm, matching sloped caps. | Official and seeded agree on 6,864 normalized lines. |
| Horizontal separate Keep, bed Z=5 | Two objects, one volume and instance each. Upper Z `[0,7]`, lower Z `[0,5]` mm. | Both CLI lanes report `CLI_GCODE_PATH_CONFLICTS` (`-101`, exit 155), with no G-code. This is a topology/placement control only; do not compare its G-code. |

For both grouped cases, call the public method, check the replacement and plate membership, and compare the ordered `_A` and `_B` names/types, local meshes, component/build matrices, and placed bounds with Native. Each closed part has 12 vertices and 20 triangles. Inspect the raw project saved by `saveProject` for one build item with two ordered components whose mesh hashes equal the Native **saved** meshes. Reopen those same Ares bytes in a new public session and compare topology, bounds, transforms, and ordered mesh hashes to the Native **reopened** receipt. Native import re-centers a mesh after reading it (`bbs_3mf.cpp:5320–5368`); the tilted lower SHA-1 is `85a6d62d50f051022c0c9583dbf3de700264cf9e` live and saved, and `6b7eee86c7770fcfb5e765c1a8a108664a5e501a` reopened. The volume transform compensates for the shift. Do not use either hash at the other boundary. The multi-volume import keeps the component offsets; the sole-volume folding at `:2337–2358` is not the grouped placement path.

Slice public plate 1 in the reopened Ares session and in both Native CLI lanes using the exact same bytes from Ares `saveProject`. Require ordered equality against each lane with only `web/e2e/orcaGcode.ts` normalization, retaining `extruder_ams_count`. No live G-code comparison: the Native witness uses the archive importer. For the separate control, call the existing public cut with both halves in Keep orientation and verify its topology and placement against Native without invoking a G-code oracle.

Commit these public browser tests before production changes. Run them on the unmodified Slice C implementation and bindings; both grouped cases must fail on the missing public behavior at runtime, not setup or typecheck. The separate control and the 20 existing Cut cases must pass. Use the existing time budgets and zero retries.
