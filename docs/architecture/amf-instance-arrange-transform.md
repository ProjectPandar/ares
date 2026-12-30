# Arrange polygons of rotated AMF instances

## Upstream boundary

- `AMFParserContext::endDocument` (`libslic3r/Format/AMF.cpp:861-893`) applies each
  constellation instance through `ModelInstance::set_offset`, `set_rotation`,
  `set_scaling_factor`, then `set_mirror`.
- `Geometry::Transformation::set_scaling_factor` and `set_mirror`
  (`libslic3r/Geometry.cpp:528-547,565-587`) reconstruct the matrix through
  `extract_rotation_scale` (`Geometry.cpp:431-458`, Eigen
  `computeRotationScaling`). They do not copy the quaternion matrix directly.
- `ModelInstance::get_arrange_polygon` (`libslic3r/Model.cpp:3920-3971`) copies
  the instance transformation, zeros the Z rotation, and asks
  `ModelObject::convex_hull_2d` (`Model.cpp:1819-1881`) for the scaled integer
  arrange contour. `ModelVolume::calculate_convex_hull_2d`
  (`Model.cpp:2818-2844`) multiplies the 3D hull vertices by the
  transformation's rotation/scale matrix, scales and truncates each coordinate
  to `coord_t`, then translates by the transformation offset.
- `Arrange::AutoArranger::sortfunc` (`libslic3r/Arrange.cpp:981-999`) orders
  printable items by priority, bed temperature, extruder ids, then polygon area.
  A one-step area difference between otherwise identical rotated and unrotated
  copies changes the emitted object order and plate layout.

## Root cause

`crates/ares-core/src/project/amf/instance.rs` built the AMF instance matrix
with a private quaternion helper and merged the mirror sign into the scale
directly. Native runs the matrix through `rotation_transform`, then the Eigen
rotation/scale extraction twice (scaling then mirror). The two matrices differ
in the last ulp after the arrange polygon rescales projected vertices to 1e-6 mm
integer coordinates. For AMF constellations with a rotated copy and an unrotated
copy, the resulting contour area can differ at the integer level, reversing the
arranger's object order and changing both `--export-3mf` layout and G-code.

## Rust destination

`crates/ares-core/src/project/amf/instance.rs` uses the shared plater
transformation primitives (`plater::transformation::{with_offset,
with_rotation, with_scaling_factor, with_mirror}`) in the same sequence and
operand order as `AMFParserContext::endDocument`. This replaces the local
`Quat` matrix construction and scale/mirror folding.

## Included behavior

- Plain AMF constellation instances produce the same transform bits as Native
  after the four setters.
- `--arrange` / auto-arrange polygons for rotated AMF instances use those bits,
  matching Native object ordering, 3MF build items, and sliced G-code.
- Existing non-AMF transform paths and saved-project arrange paths are
  unchanged.

## Deferred behavior

- No change to the polygon hull algorithm, scaling factor, or arrange sorting
  comparator itself.
