# Unsliced saved export of affine multi-volume instances

## Upstream contract

This slice drops the saved unsliced writer's remaining transform refusal
for multi-volume objects, porting the corresponding writer behaviour from
OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`). The single
-volume offset fold used for one-volume objects (`bbs_3mf.cpp:2337-2358`)
explicitly does not apply here: its condition is `volumes.size() == 1`
(`:2341`). A multi-volume object keeps each volume's component transform
exactly as loaded (`volume->set_transformation(comp * current)`,
`bbs_3mf.cpp:5367-5370` region) and its `matrix` metadata as the separate
`source.transform` (`:5245-5255`, `:5360-5362`).

The exporter writes that decomposition verbatim: component transforms are
`volume->get_matrix()` (`bbs_3mf.cpp:7527-7592`, transform streamed at
`:7555`), the `matrix` metadata is `get_matrix() * source.transform`
(`:8362-8375`), and build items carry the instance matrix
(`:7420-7426`, `:7874-7875`). A component scale or a scaled source matrix
is therefore ordinary round-trip data on this route.

## Rust destination

The saved unsliced writer already emits both matrices verbatim:
`model_part` sets `Part.transform` from the volume transform and
`Part.matrix` from `transform.then(source_transform)`
(`project/export/geometry/saved_part.rs`), and the model writer streams
them as component and `matrix` metadata
(`project/export/xml.rs`). The only obstacle is the admission helper
`supports_build_transform` (`project/export/saved/transform.rs`), which for
several volumes demands that both transforms be translations (linear parts
identity). That demand protected the centred-vertex decomposition when the
loader's transforms were not yet known to mirror the upstream ones; for
fresh volumes `volume.transform()` is the component composed with the
centre shift exactly as upstream composes it, and for shared volumes the
materialised transform already matches the shared-mesh path the admitted
cases exercise.

Included, on the unsliced route only: drop the multi-volume
linear-identity demands for both the volume transform and the source
matrix, mirroring the single-volume admission from the previous slice.
The sliced route keeps refusing multi-volume affine instances through its
existing one-part admission. Deferred: the sliced route, and singular or
non-finite build matrices (upstream leaves such instances at identity on
load, `bbs_3mf.cpp:4464-4472`; the saved load parses the string verbatim,
so the invertible-affine demand stays).

## Public regression

Parity tests beside the affine saved cases
(`crates/ares-cli/tests/orca_parity/export_3mf/`) cover the subgroup shape:
one object with two parts over one shared mesh, the second part scaled by
its component transform, under a non-uniformly scaled instance
(`det 0.04`), with scaled source matrices on the parts. Each test resaves
the tracked seed with live Native at test time, then compares the Ares and
Native unsliced exports member by member in archive order with the shared
ordered comparator.
