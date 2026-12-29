# Grid support block size uses truncated grid resolution

## Upstream behavior

`SupportGridPattern` aligns its bounding box and its fill grid to the lattice
resolution `coord_t(scale_(m_support_spacing))` (`SupportMaterial.cpp:748-752`
and `:789` in v2.5.5). The oversampled pixel size must use that same truncated
`grid_resolution`, `double(grid_resolution) / oversampling`
(`SupportMaterial.cpp:756-760`), otherwise a layer whose support extents move
shifts its grid cells by more than the end-cell margin and loses a fill line.

## Ares correction

`crates/ares-core/src/geometry/support_grid.rs` computes `pixel_size` from
the already truncated scaled `resolution` divided by `oversampling`, matching
the v2.5.5 expression instead of scaling the unrounded millimetre spacing.

## Witness

`tests/parity/support-grid-column-alignment/witness.3mf` contains two roofs on
poles; the grid column under the higher roof keeps its lowest fill line when
support for the lower roof disappears. `types/parity` fixture, settings grid
style, spacing 2.5 mm, 0.16 mm layers, 0.44 mm support line width.
