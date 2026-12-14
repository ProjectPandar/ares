# Plain 3MF export with multiple volumes per component object

## Upstream behavior

OrcaSlicer v2.5.0 expands components in breadth-first order and creates
a volume for every mesh occurrence (`bbs_3mf.cpp:5171-5212,5344-5374`).
It centers each fresh mesh and translates a reused mesh by the stored
shift after applying the component transform. Unnamed volumes take the
parent name, then the parent name with `_2`, `_3` and so on (`:5479-5484`).

For non-BBL inputs the importer generates volumes for split copies before
those of their originals (`:2140-2185,2257-2317`). Only a single volume's
offset folds into the instance. Source object and volume ordinals follow
the final model and volume order (`:2337-2372`). The CLI grounds the whole
object (`OrcaSlicer.cpp:1978`, `Model.cpp:1644-1672,1896-1918`).

The writer defines one resource per fresh mesh. A shared mesh with matching
facet annotations reuses its owner's resource even within one object.
The parent follows its fresh resources. Every volume still contributes a
component transform and a settings part with its matrix, source indices
and local source offset (`bbs_3mf.cpp:7365-7400,8338-8386`).

## Rust destination

The plain route in `crates/ares-core/src/project/export/geometry/load.rs`
currently requires one volume per object and builds one mesh slot per
instance. Replace that restriction with the loaded volume sequence from
`load/assemble/volumes.rs` and `domain/shared_mesh.rs`. Reuse the loader's
single-volume fold, the existing instance split and the CLI arrangement.

Use the common part conversion for each volume. Track source offsets by
volume occurrence in `geometry/plain_labels.rs`, including split copies.
In `geometry/build_transform.rs` compute one ground adjustment from all
transformed parts and retain the component translations. Replace the
single-part sharing plan with the `mesh_resources.rs::slot_for` allocator
in export order, including root-model mesh keys on this route.

## Scope and verification

Compare complete unsliced archives against live Native in both lanes.
One fixture set covers distinct cube resources and a repeated resource,
each with default arrangement and `--arrange 0`, a rotated second part,
a second part with a different local center, and a repeated build of the
two-part object. External models, BBL multi-instance objects and sliced
exports remain separate.
