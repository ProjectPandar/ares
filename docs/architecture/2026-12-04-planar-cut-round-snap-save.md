# Planar Cut: save and reopen a complete round Snap family

Base: `27240ee692af90411e9b5bb3d229cfd87e659c41`. OrcaSlicer pin: `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

## Upstream boundary

- `src/libslic3r/Model.hpp:262–266` defines Snap connector type `2`. `src/libslic3r/CutUtils.cpp:100–136` marks the connector processed, copies its cut information to the toleranced upper negative cylinder, and copies the peg into the lower piece as a solid. `src/libslic3r/ObjectID.hpp:147–200` defines the cut identity fields; `src/slic3r/GUI/Gizmos/GLGizmoCut.cpp:3521–3539,3572–3576,3631–3637,4123` sets and synchronizes the identity for the retained results.
- `src/libslic3r/Format/bbs_3mf.cpp:7883–7944` writes `Metadata/cut_information.xml` by one-based model object ordinal and zero-based volume ordinal, not by 3MF resource, plate, instance, or identify ID. Both members carry the same nonzero cut ID, `check_sum=2` and `connectors_cnt=1`. Each has one connector record on volume ordinal `1`, with `type=2` and the authored radius and height tolerances. Part types are written separately (`:8340–8347`): `[normal_part, negative_part]` for the upper member and `[normal_part, normal_part]` for the lower. There is no separate pin, shape, or proportions field in the sidecar.
- `bbs_3mf.cpp:2718–2773` parses the records and `:2317–2334` restores the cut ID and processed connector data after volume creation. Import handles geometry separately (`:5320–5368,2337–2358`); neither Cut nor Save applies import-only mesh centering and component compensation.

## Ares scope

Persist one complete two-member family made by the existing horizontal manual round Snap with default space `0.3` and bulge `0.15`. The upper and lower objects each have one instance, the cut solid first and the connector second. Keep the existing plate membership, transforms, geometry, and public API. Save writes the complete family without mutating the live scene. Reopen restores the typed volumes, ordinal bindings, identity and tolerances. Resaving preserves the shared identity and records, including when the input is a Native-authored complete family with the same structure.

In `crates/ares-core/src/project/domain/cut/one_sided.rs`, attach the Snap connector record to the existing volumes. Reuse the identity assignment in `project/domain/cut.rs` and extend the typed sidecar reader/writer and complete-family check in `project/cut_information.rs` to admit type `2` with one hole and one peg. Keep the existing loader and edited-project writer (`project/export/scene.rs`) for transforms and part types. Store shape in the geometry, not a new archive flag or opaque copy of the sidecar. Do not broaden support to standalone negative volumes or change the existing Dowel and Plug rules.

Deferred: the live Ares versus Native-generated connector mesh-hash difference (the isolated G-code matches); other Snap profiles or proportions; auto-placement, connector edits and re-cut; damaged, partial, multiple, or mixed families; generic negative-volume export; whole-assembly slicing when the two pieces overlap. Save retains the existing placement and does not arrange the pieces.

## Public checks

Use the synthetic stock-preset `tests/parity/planar-cut/cut-frustum.3mf`, bed Z `5`, center `[136.75, 135]`, radius and one-sided depth `1.5` mm, radius and height tolerances `0.25` and `0.5` mm. Uncut and complete Frustum Plug saves are positive controls. On the base, live Cut succeeds but Save rejects the negative volume; opening the Native archive succeeds but resaving it rejects unsupported cut information. Exercise both Save paths independently.

Save the live family through `PlaterSession.saveProject()`. Assert the scene stays unchanged and inspect the raw archive for part order and kinds, cut ordinals and identity, tolerances, transforms, and ordered mesh data relative to the originating Ares scene. Open the **same Ares-written bytes** in public `PlaterSession` and both Native CLI lanes with arrange and orient off. Compare reopened geometry against Native readback of those bytes, not against independently generated live Native connector meshes. Resave in Ares and verify identity, bindings, and reopened geometry are retained. Independently open, resave and reopen the Native-authored family in Ares with the same preservation checks.

On a fresh Ares reopen for each member, delete the other object and slice plate 1. For the same saved bytes, Native isolates the corresponding member by the other object's loaded identify ID (`src/OrcaSlicer.cpp:6582–6618`, `--skip-objects`). Neither engine moves the retained piece. Compare exact ordered G-code in the official and seeded (seed `0`) lanes using only the existing `web/e2e/orcaGcode.ts` normalization. Both Native lanes also slice the Native-authored control exactly. Keep the existing live Snap, Dowel, and Plug cases unchanged.
