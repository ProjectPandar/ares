# Rotate a direct STL from the CLI

Support `--rotate DEGREES` (Z), `--rotate-x DEGREES` (X), and
`--rotate-y DEGREES` (Y) on `ares --slice 0 --outputdir DIR` with one
positional STL and explicit `--load-settings` and `--load-filaments`.
Each axis is supported alone. Z rotation also accepts `--scale FACTOR`
in either argument order. Apply the explicit transforms before Auto Orient
and final placement. `--arrange 0` skips packing and still applies them.

## OrcaSlicer behavior

References are to v2.5.0 at `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.
The CLI grounds the imported STL instance before the transform loop.
Each explicit transform runs at its first argv position with its last
supplied scalar, using the parser described in the saved-project order
spec. Omission schedules no rotation. The same loop handles both scale
and rotation. See `src/OrcaSlicer.cpp:1969–1978,4909,5069–5083,5142–5152,8203–8227`
and [saved-project transform order](cli-saved-project-transform-order.md).

Rotation converts the angle to double-precision radians and adds the
axis-angle Euler delta to each volume's rotation. It then shifts the
volume offsets by the negative center of the transformed raw bounds
and invalidates the object bounds. This recentering also runs at zero
degrees. The imported instance translation survives the operation. Scale
preserves the volume offsets, so a subsequent scale keeps the offset
written by an earlier rotation. See `src/libslic3r/PrintConfig.cpp:12984–13000`,
`src/libslic3r/Geometry.hpp:312–316`, and
`src/libslic3r/Model.cpp:1883–1894,1938–1965,3054–3057,3087–3101`.

The `orient` branch records eligibility. Auto Orient acts on the model
produced by the whole transform loop regardless of `--orient`'s argv
position. Subsequent optional placement follows the direct route, and
`ensure_on_bed` controls explicit lifting. See
`src/OrcaSlicer.cpp:4973–5003,5267–5286,5619–5622,6011–6012,6275–6281`.

## Ares integration

Extend the route dispatch in `crates/ares-cli/src/args/saved_transform.rs`
to pass the admitted ordered sequence through the existing single-STL
scale path in `crates/ares-cli/src/direct_stl.rs` and `crates/ares-cli/src/direct_stl/inputs.rs`.
Use the same parser and imported model for split and equals arguments.
Apply the sequence after `ImportedStl::read` and before loaded-preset
slicing. [Direct STL scale](cli-direct-stl-scale.md).

In `crates/ares-core/src/project/domain/stl_units.rs`, apply the existing
scale operation and share the saved route's angle conversion, Euler delta,
and raw-volume recentering from `project/domain/cli_transform.rs` and
`project/domain/placement.rs`. Carry the post-transform volume through the
existing orientation, placement, and output paths. Preserve the separation
between raw volume offsets and the imported instance translation through
the rotation. [Saved-project rotation](cli-saved-project-rotation.md).

## Parity cases

Slice a closed asymmetric STL on a centered bed with explicit presets,
`--arrange 0`, and `no_brim`. Compare exit status, output inventory,
complete normalized G-code, and `result.json` using the existing timing
normalization. Run with the official and seeded reference profiles.

| Arguments | Native behavior |
| --- | --- |
| Omitted transform | Keeps the imported pose |
| `--scale 1.5` | Scales the volume through the existing route |
| `--rotate 0` | Recenters the raw volume and differs from omission |
| `--rotate 45` | Changes the Z-axis pose and differs from zero rotation |
| `--rotate-x 90` | Changes the printed height |
| `--rotate-y 90` | Changes the printed height |
| `--scale 1.5 --rotate 45` and the reverse order | Produce different G-code because rotation recenters at its position in the sequence |

Deferred routes and combinations include multiple inputs, archive and
export actions, explicit grounding, unit conversion, multiple rotation
axes, and scale paired with X or Y rotation.
