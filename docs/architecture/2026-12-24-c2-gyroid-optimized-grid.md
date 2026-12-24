# C2: `gyroid_optimized` sampling grid bounds

## OrcaSlicer boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`src/libslic3r/Fill/FillGyroid.cpp:314-372`:

- Before the pattern branch, `bb` is the rotated contour bounding box and
  `bb.offset(scale_(this->spacing * params.multiline))` keeps the pattern ends
  and multiline copies outside the contour.
- The `params.gyroid_optimized` branch then takes `const coord_t cell =
  scaled(marchsq::GyroidField::gsizef)` (`gsizef = 0.40f`, `:53`), offsets `bb`
  by `cell`, and merges `align_to_grid(bb.min, Point(cell, cell))` (`:367-369`),
  which rounds the minimum down onto a fixed `cell` grid
  (`Point.hpp:718-732`). `GyroidField` is constructed from that box and
  sampled at the fixed `rsizef` raster (`:370-371`).
- The non-optimized parametric branch continues to use `bb` with only the
  multiline offset (`:372-374`).

Included: the optimized branch's margin, cell inflation, grid-aligned minimum
and field box. Deferred: adaptive TPMS branch and the marching-squares field
itself, unchanged.

## Rust boundary

- `crates/ares-core/src/fill/gyroid.rs:88-125` built the optimized field box
  from `origin` (the shifted grid-aligned wave origin) and a `maximum` that had
  `shift` added, squared to the point where both endpoints were shifted. It
  also omitted the `spacing * multiline` inflation and the `cell` inflation /
  minimum alignment.
- Build the optimized box from the contour `minimum`/`maximum`, inflate by
  `spacing * multiline` and `cell = scaled(0.40f)`, then lower `min` to
  `align_to_grid(min, cell)`; pass that box to `GyroidField`. Keep the
  parametric branch's existing bounds unchanged.

## Verification

New Native-backed parity case in
`crates/ares-cli/tests/orca_parity/sweep_parity/c2_gyroid_grid.rs` slices the
tracked `tests/parity/cube10.stl` with the stock Prusa XL 5T 0.4 nozzle profile
and `sparse_infill_pattern=gyroid`, `gyroid_optimized=1` in both lanes and
compares complete G-code and reports against Native. Before this change the
optimized pattern is shifted and differs from Native.
