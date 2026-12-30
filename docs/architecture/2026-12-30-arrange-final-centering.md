# Arrange final centering midpoint rounding

## Upstream boundary

`Arrange.hpp:116-123` (`ArrangePolygon::transformed_poly`), `Model.hpp:1536-1543`
(`ModelInstance::apply_arrange_result`) and `Geometry.cpp:491-510`
(`Transformation::set_rotation`/`set_offset`) apply the packed rotation and
integer `translation` to the instance as the exact unscaled millimetres.
The CLI `--arrange 1` path packs the item in `libnest2d` and calls
`finalAlign` (`nfpplacer.hpp:1080-1181`), which centers the packed bounding
box on the bed.

## Ares destination

`crates/ares-core/src/arrangement/nest/geometry.rs` (`NBox::center`) computed
the box midpoint by dividing each corner before adding (`min / 2 + max / 2`).
When the packer's intermediate translation is odd, both `min` and `max` of an
even-sized inflated item box are odd, and each truncated half loses one unit:
the final translation lands on `128.000001 mm` instead of the bed center
`128.000000 mm`. Summing the corners before the single truncating division
gives the integer midpoint and matches the reference translation.

Included: the final alignment midpoint used by `NBox::center` in
`Placer::final_align`; the applied rotation and offset conversion are already
identical to `apply_arrange_result`.

Deferred: `libnest2d` packing order, NFP geometry, rotations and wipe-tower
placement are unchanged.

## Witness

`tests/parity/spiral-vase-tower-entry/a1-smooth-timelapse-tower.3mf` with
`--arrange 1 --slice 0` packs the `cube_with_hole.obj` item to an odd
translation and final alignment previously placed it at x/y offset
`128.000001`; one bottom-surface move then printed `Y134.873` instead of the
reference `Y134.872`. The integer midpoint matches the reference
byte-for-byte after generator normalization.
