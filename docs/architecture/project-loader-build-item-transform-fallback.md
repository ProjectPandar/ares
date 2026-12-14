# Project loader: build-item transform fallback

## Decision

The shared 3MF build-item parse treats a build-item matrix as upstream
does. A matrix that is non-finite, or whose linear part is not invertible,
leaves the instance at identity. A finite, invertible matrix is applied as
before.

## Upstream boundary

Pinned Native OrcaSlicer is `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

`_BBS_3MF_Importer::_apply_transform`
(`src/libslic3r/Format/bbs_3mf.cpp:4464-4472`) checks every build item:

```cpp
if (!transform.matrix().allFinite() || !transform.linear().fullPivLu().isInvertible())
    return;
instance.set_transformation(Slic3r::Geometry::Transformation(transform));
```

The instance keeps its default identity transformation when either check
fails.

- **Non-finite.** The matrix string is parsed before the check, so a value
  such as `1e400` becomes infinity and the input still loads.
- **Invertible.** `isInvertible` is Eigen's `FullPivLU` rank test: the
  largest pivot times `3 * epsilon` is the threshold
  (`Eigen/src/LU/FullPivLU.h`).

The single-volume fold (`bbs_3mf.cpp:2337-2358`) runs afterwards on the
resulting instance.

## Ares boundary

- **Before.**
  - `BuildTransform for Transform3d`
    (`crates/ares-core/src/project/model_xml.rs`) parses through
    `Transform3d::parse_3mf`, which rejects non-finite values and keeps a
    singular matrix.
  - This parser serves the project loader (`project/load`) and the plain
    STL export loader (`project/export_stl/geometry.rs`). Through the
    project loader it reaches every route: slicing, the saved
    `--export-3mf`, and the saved and plain `--export-stl`.
  - Only the plain `--export-3mf` loader already ports the check, in its
    own `PlainBuildTransform`
    (`project/export/geometry/build_transform.rs`).
- **After.**
  - `BuildTransform for Transform3d` parses with
    `parse_3mf_allow_nonfinite` and returns identity unless the matrix is
    finite and its linear part has full `FullPivLU` rank.
  - The parse and the rank test move from
    `export/geometry/build_transform.rs` to
    `model_xml/build_transform.rs`. `<component>` transforms get their own
    deserializer, which keeps the strict parse.
  - `PlainBuildTransform::parse` delegates to the shared parse. Removing
    `PlainBuildTransform` entirely is part of the plain `--export-3mf`
    loader merge, a separate slice stacked on this one.

## Included

- The `_apply_transform` port in the shared build-item parse.
- No change for build items without a transform attribute, or with a
  finite invertible matrix.
- No change for `<component>` transforms. Upstream
  `_handle_start_component` (`bbs_3mf.cpp:4076-4097`) stores the parsed
  matrix without this check, so components keep their own parse.

## Deferred

- **The plain `--export-3mf` loader merge.** Geometry, name and source
  offset come from the project loader, with f32 vertex writing. It is
  stacked on this slice.
- **The saved writer's `native_invertible_affine` refusal**
  (`project/export/saved/transform.rs`). After this slice it no longer
  sees non-finite or singular parsed build matrices. Whether it is still
  reachable through post-load transforms is a separate question; it stays.
- **The plain `--export-stl` placement arithmetic.** That loader keeps the
  centre and the build offset apart, which is a separate premise.

- **Non-finite `<component>` transforms.** Upstream parses them without
  error; Ares refuses them. That is a separate gap, not part of this slice.

## Witnesses

Each witness compares Ares with live Native in both lanes. Each fails on
the base and passes after the change.

- **Slice route.** A plain 3MF cube whose build item is singular
  (`0 0 0 0 1 0 0 0 1 60 70 7`), and one with a non-finite build item
  (`1e400 0 0 0 1 0 0 0 1 60 70 7`), sliced with default arrangement.
  - Base, singular: no layers ("No layers were detected").
  - Base, non-finite: the input fails to parse.
  - Native: an identity instance, sliced normally.
- **`--export-stl`.** The plain single-cube STL export case with the same
  two build items.
  - Base: refused. Singular is treated as non-translation; non-finite
    fails to parse.
  - Native: exports the identity-instance mesh.

The existing `export_3mf::plain_build_transform` suite, whose singular
case runs through `PlainBuildTransform`, keeps passing.
