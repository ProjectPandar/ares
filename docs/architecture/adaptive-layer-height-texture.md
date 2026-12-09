# Variable layer height texture

Port OrcaSlicer v2.5.0 `libslic3r/Slicing.cpp:916–1026` (`generate_layer_height_texture`) at
`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19` to `ares-core/src/project_slice/profile`. Use the open
Plater brush draft and its resolved slicing parameters. Generate object layer pairs with the
existing layer planner without precise-Z adjustment, as `GLCanvas3D.cpp:815–841` does. This
uses the uncompensated profile knots as input and applies shrinkage in the layer planner.

## Core and worker API

`PlaterSession::layer_height_brush_texture(object)` returns the current brush texture for the
selected object. Like a brush stamp, it requires a matching open draft. It does not change the
profile, history or slice state. Share the result through `ares-wasm` and transfer its RGBA bytes
with the worker API. The browser receives the cell count, dimensions and bytes for both levels.

- Use the upstream logical grid of 1024×1024 with a 512×512 second level. Cap the detailed
  cell count at `1023 * 1024` and otherwise use `ceil(16 * object_print_z_height / min_layer_height)`.
  The plain level has half the detailed cell count, capped at its own grid capacity. Omit unused
  trailing rows from the transferred grids. If a grid has too few samples for the upstream
  division, provide at least two cells in each level. Clear unwritten cells to transparent black.
- Map colors with the eight upstream palette entries and the nominal-centered height scale.
  Measure the interval thickness and center before clipping its upper edge to the object top.
  For each inclusive cell interval, interpolate and round RGB to the nearest byte. The detailed
  level applies the cosine intensity profile. The plain level uses the interpolated color without
  intensity modulation. Both levels duplicate the first cell of a new row into the final texel
  of the previous row for filtering across row boundaries.

## Canvas

Draw the generated texture behind the thickness curve and on the selected model parts while the
editor is open. Pass the hover Z and brush width through to the model material. Use Orca's
cosine yellow-band blend and derivative-based level blend for the model. Preserve the browser's
existing camera and editor controls. Restore the usual model material when closing the editor,
changing target, or switching to Preview. During a held stroke use the texture generated from
the draft, and restore it on cancellation. Refresh after accept, adaptive generation, smoothing,
reset, and undo. Source references are `GLCanvas3D.cpp:567–629,721–773,778–783,786–841` and
`resources/shaders/140/variable_layer_height.{vs,fs}`. The strip samples the detailed level and
the model material uses face normals for browser lighting.

## Verification

- Exercise public Plater reads on a synthetic project. Check colors and stripes by sampling
  layer edges and centers, compare texture before and during a draft stroke, and verify discard
  restores the original texture. Check packed-row boundaries with a taller synthetic object.
- Extend the browser brush test to sample the visible thickness strip before editing, during
  a stroke and after cancellation. Capture selected model renders with active texture and cursor
  feedback and check that leaving the editor restores the ordinary material.
