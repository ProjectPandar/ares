# Circular bed area in libnest2d arrangement

Status: upstream parity slice for circular bed arrangement.
Upstream truth: OrcaSlicer v2.5.0 (`deps_src/libnest2d/include/libnest2d/geometry_traits.hpp`,
`deps_src/libnest2d/include/libnest2d/common.hpp`, `src/libslic3r/Arrange.cpp`).

## Upstream Boundary

When `Slic3r::arrangement::call_with_bed` (`Arrange.cpp:1280-1298`) classifies
a shrunk bed polygon whose vertices are equidistant from its bounding-box
center (such as a 4-fold-symmetric octagon, diamond, or unshrunk circle) as a
`CircleBed`, `AutoArranger<Circle>` initializes `m_bin_area` and `m_norm` from
`sl::area(m_bin)` (`Arrange.cpp:484,884`):

- `deps_src/libnest2d/include/libnest2d/common.hpp:100` defines
  `const double Pi_2 = 2 * Pi;`.
- `deps_src/libnest2d/include/libnest2d/geometry_traits.hpp:246-248` defines
  `_Circle::area()` as `return Pi_2 * radius_ * radius_;` (dispatched through
  `shapelike::area(Circle, CircleTag)` at `:982-985`).

`AutoArranger<Circle>` uses `m_bin_area` for the `BIG_ITEM_TRESHOLD` (`0.02`)
predicate in `objfunc` (`Arrange.cpp:564`) and `AutoArranger<Circle>::get_objfn`
(`Arrange.cpp:1044`), and uses `m_norm = std::sqrt(std::abs(m_bin_area))` to
normalize distances against `overfit` penalties and extruder counts.

## Ares Destination

- `crates/ares-core/src/arrangement/nest/bin.rs`: `Bin::area` for `Bin::Circle`
  must return `std::f64::consts::TAU * radius * radius` (`2 * π * r²`),
  matching `_Circle::area()`.

## Scope

- Included: `Bin::Circle` area calculation in `crates/ares-core/src/arrangement/nest/bin.rs`.
- Deferred: `Box` and `Polygon` bin area formulas are already exact; circular
  beds whose `get_shrink_bedpts` points lose vertex equidistance already fall
  through to `Bed::Polygon` on both Native and Ares.
