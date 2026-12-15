# Sliced affine builds with translated part sources

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`)
keeps three transforms separate in `src/libslic3r/Format/bbs_3mf.cpp`.
`_BBS_3MF_Importer::_apply_transform` accepts a finite, invertible build
matrix (4464-4472). `_generate_volumes_new` reads the part matrix into
`volume->source.transform` and applies the component placement to the
volume (5247-5256,5360-5374). For one volume, the importer folds its
component offset into each instance and clears the volume offset
(2337-2358). The source translation remains part metadata.

`_BBS_3MF_Exporter` writes the component matrix (7555-7564), each build
matrix (7419-7426,7867-7875) and the product of the volume and source
matrices in the settings part (8362-8372). Source mesh offsets have
separate fields (8374-8386).

## Rust boundary and verification

`crates/ares-core/src/project/domain/volume_offsets.rs` already implements
the offset fold. `export/geometry/saved_part.rs` already emits both the
component and the product. In `export/saved/transform.rs`, replace the
sliced source identity requirement with an identity linear part. Keep the
identity component requirement, the single-volume restriction and the
existing build, auto-drop, name and provenance checks. This leaves the
unsliced route unchanged. Sliced multipart affine builds, nonidentity
components and source rotations or scaling remain outside this change.

Resave the tracked exclude-outline, bridge-over-infill and SEMM M104
projects with live Native. Each saved file has one quarter-turned item
at (213, 210, 7.5), an identity component and a part source translated by
7.5 along Z. Run `--slice 1 --export-3mf` on both CLIs. Compare the stable
report and all archive members, including the part matrix, source offsets
and build placement. Use the existing G-code banner and MD5 comparison.
