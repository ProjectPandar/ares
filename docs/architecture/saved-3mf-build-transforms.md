# Saved 3MF build transforms

## Upstream Source Boundary
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:7422-7426`, `:7869-7874`: `_add_build_to_model_stream` writes each instance's full `get_matrix()` into the build item transform.
- `bbs_3mf.cpp:7736`: the left-handed triangle branch is disabled with `is_left_handed = false`; a mirrored instance matrix is written as it is without refusing the export.
- `bbs_3mf.cpp:4464-4472`: the importer accepts any finite invertible affine instance matrix, including mirrors and rotations.

## Rust Destination Boundary
- `crates/ares-core/src/project/export/saved/instances.rs::saved_instance` keeps the full instance transform verbatim for every saved export route; translation-only instances retain their compact placement record.
- `crates/ares-core/src/project/export/xml.rs` writes `instance.transform()` through the existing `transform_3mf` formatter.
- The earlier `saved/transform.rs::supports_build_transform` admission predicate and its `saved model metadata or transforms` refusal are removed; there is no replacement predicate.

## Included and Deferred Behavior
- **Included:** `--export-3mf` of saved projects with mirrored items (after/before identity, X/Y mirror, mirrored rotations 30/90 degrees) and tilted mirrored items, both unsliced and with `--slice 0`; the transform reaches the writer in every route and the sliced route proceeds to slicing (including its empty-first-layer refusal).
- **Deferred:** other saved-archive predicates outside the instance transform writer.

## Verification
Parity test exports `tests/parity/print-object-centering/transform-center-mirror-after-identity.3mf` alone and with `--slice 0`, comparing the Native and Ares archives; neighbours and the tilted fixture are probed through both routes.
