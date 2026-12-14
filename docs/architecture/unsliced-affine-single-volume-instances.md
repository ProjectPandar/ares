# Unsliced saved export of affine single-volume instances

## Upstream contract

This slice ports the single-volume offset fold of the BBS 3MF importer from
OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) so that saved
projects whose instances carry rotation or scale export unsliced. The CLI
loads the first 3MF with model and configuration (`src/OrcaSlicer.cpp:1749`);
the importer creates instances from build items (`printable` and the
transform string, `src/libslic3r/Format/bbs_3mf.cpp:4130-4133,4361-4448`),
validates each matrix before applying it (`:4464-4472`, finite and
`fullPivLu().isInvertible()`), and sets each volume's transformation from its
component transform (`:5367-5370` region) with the `matrix` metadata kept
separately as `source.transform` (`:5245-5255,5360-5362`), matching the
centred mesh representation Ares already loads.

After objects and volumes exist, `_load_model_from_file` folds the volume
offset into the instances for single-volume objects only
(`bbs_3mf.cpp:2337-2358`): when `(first_instance * volume).offset` differs
from the first instance offset, every instance offset becomes
`(instance * volume).offset` and the volume offset is zeroed. Instance
linear parts and the volume linear part are untouched; multi-volume objects
are never folded.

The exporter then writes the folded decomposition verbatim:
build items carry the instance matrix and `printable`
(`bbs_3mf.cpp:7420-7426`, `:7854-7885`), component transforms carry the
volume matrix (`:7527-7592` region, `:7555`), and `model_settings.config`
writes `matrix` as `volume.get_matrix() * source.transform`
(`:8362-8375`) — so a non-identity source matrix is ordinary round-trip
data, not a reason to refuse.

## Rust destination

The saved unsliced writer in `ares-core` (`project/export/saved.rs`) builds
instances through `saved_instance` (`project/export/saved/instances.rs`) and
parts through `saved_part` (`project/export/geometry/saved_part.rs`), whose
`Part.transform`/`Part.matrix` already mirror the upstream component/matrix
pair (`volume.transform()`, then `source_transform()`). The admission helper
`supports_build_transform` (`project/export/saved/transform.rs`) currently
demands exact identity of both transforms for single-volume objects, which
is precisely the pre-fold state the upstream importer never writes.

Included, on the unsliced route only: for single-volume objects, apply the
`bbs_3mf.cpp:2337-2358` fold in the saved writer loop — when the first
instance's composed offset differs, fold every instance offset and zero the
part's component offset (recomputing `Part.matrix` from the folded
transform) — and drop the transform/source identity demands for that case.
All other admission checks stay: printable instances, safe names, object
`auto_drop`, empty `module`, part identity and provenance, and invertible
affine matrices (`project/export/saved/transform.rs`). The sliced route
keeps its current admission unchanged.

Deferred: multi-volume affine instances keep the linear-identity demand
(upstream never folds them, `bbs_3mf.cpp:2341`, and the centred-vertex
decomposition makes their linear parts load-bearing); non-printable
instances keep their refusal (`saved_instance` runs before any transform
handling, and `Instance::at` cannot represent them,
`project/export/geometry.rs:43-56`); singular or non-finite build matrices
keep their refusal (upstream leaves such instances at identity on load,
`bbs_3mf.cpp:4464-4472`, while the saved load parses the string verbatim).

The plain-decomposition fold used for imported STL models
(`project/domain/stl_units.rs`, `with_plain_instance_offset` and the
`from_plain_model` helper) is a construction-side equivalent for freshly
built objects, not a load-time transform over `ProjectObject` instances, so
the saved route cannot reuse it directly; the fold here is the writer-side
projection of the same upstream lines onto the loaded saved model.

## Public regression

Parity tests beside the existing affine saved cases
(`crates/ares-cli/tests/orca_parity/export_3mf/`) cover the transform
variation in the census subgroup: a 90-degree rotation, a 31-degree
rotation, a 45-degree rotation in a two-object project with large offsets,
a three-object project mixing translated and rotated instances, and a
non-uniform scale (`det 0.05`) over two objects sharing one mesh. Each case
resaves the tracked seed with live Native at test time or exports the seed
directly, then compares the Ares and Native unsliced exports member by
member in archive order with the shared ordered comparator. No corpus input
in the subgroup carries a mirrored (negative-determinant) instance, so no
mirror witness exists to add.
