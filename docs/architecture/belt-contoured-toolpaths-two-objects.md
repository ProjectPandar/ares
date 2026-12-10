# Belt Z contouring with two objects

## Decision

Remove the dedicated `belt/contour_admission.rs` module and its call from the belt admission sequence. Native schedules Z contouring per object, so the Ares one-object predicate blocks Native-admitted belt projects. The existing contour generator remains the implementation boundary for the two-object cases.

## Native source boundary

Pinned Native OrcaSlicer is commit `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

`Print.cpp:3498–3508` schedules the Z-contouring step for every `PrintObject` whose `need_z_contouring()` returns true. `PrintObject.cpp:860–868` scans the printing regions belonging to that object and returns true when a region has `zaa_enabled`. `PrintObject.cpp:870–905` contours the object's mesh using its first model instance and applies the operation to that object's layers. The Native dispatch does not require a single project object or require all objects to have contouring enabled.

The setting is exposed in the Quality page as `zaa_enabled` under the Z contouring option group at `slic3r/GUI/Tab.cpp:3083–3089`. A per-object setting is persisted as object metadata in `Metadata/model_settings.config`. `Format/bbs_3mf.cpp:2276–2281` deserializes object metadata into the object's config, and `:8321–8326` serializes object config entries back as object metadata.

## Ares boundary

`crates/ares-core/src/project_slice/belt/contour_admission.rs:8–27` currently scans all resolved objects. If any region enables `zaa_enabled`, it requires exactly one object and requires every object to contain an enabled region. `crates/ares-core/src/project_slice/belt.rs:223–224` calls this module after the other belt admission guards and before belt rotation and remap validation. This is the only production boundary in this slice.

Deleting the module and call allows the already existing contour scheduling and generation path to receive all objects selected for a belt print. The existing volume, material, support, brim, spiral, placement, rotation, remap, and validation guards remain in their current order and retain their current behavior.

## Witnesses

The witnesses use the GUI-created `tests/parity/belt-placement/by-object.3mf` project with two ordinary model objects and one placement per object. The rewritten project keeps the belt printer, X-axis, 45-degree belt transform, By Layer sequence, one model part per object, no support, no brim, no purge tower, no vase, and no sparse infill.

- Both-object contouring sets project `zaa_enabled=1`, enabling contouring for both objects.
- Single-object contouring sets project `zaa_enabled=0` and adds `<metadata key="zaa_enabled" value="1"/>` to object id `4` in `Metadata/model_settings.config`. Object id `2` remains inherited and disabled.

Each witness must compare the complete ordered Native, CLI, and public API G-code stream after removing only the generator banner. Tests run in Official and Seeded Native lanes through the existing parity runner. Native runs precede Ares runs in each lane.

## Deferred behavior

This slice does not alter contour geometry, layer scheduling, model-instance transforms, multipart volume admission, filament admission, support or brim admission, spiral validation, belt rotation, G-code remapping, or diagnostic text. It does not add a new placement, object, material, support, brim, or contouring mode.

## Verification

The required sequence is:

1. Commit this source-cited specification.
2. Add public API and CLI parity witnesses for both cases.
3. Run the new witnesses failing first in Official and Seeded lanes. The expected failure is `belt_printer: contoured_toolpaths` before the production deletion.
4. Delete `contour_admission.rs` and its call.
5. Re-run both lane witnesses and compare complete ordered Native, CLI, and public API streams.
6. Run the repository formatting, Clippy, WASM, MSVC, hygiene, frozen-root, line-limit, and normal pre-push checks required for the branch.
