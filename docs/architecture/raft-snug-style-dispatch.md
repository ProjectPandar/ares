# Raft snug style dispatch

## Upstream boundary

Pin OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

`src/libslic3r/Support/SupportMaterial.cpp:701-702` fixes the snug closing
radius at 2.0 mm and `:728` stores it as `m_support_material_closing_radius`
alongside the support flow spacing as `m_extrusion_width`. The
`SupportGridPattern` constructor (`:715-738`) keeps the resolved support style
and only prepares grid rasterization for `smsGrid`; snug construction needs no
grid state.

`SupportGridPattern::extract_support` (`SupportMaterial.cpp:923-936`) handles
`smsSnug` independently of the grid extractor:

- `:926` scales the 2.0 mm closing radius with `scaled<float>`;
- `:936` returns `smooth_outward(closing(*m_support_polygons,
  closing_distance, SUPPORT_SURFACES_OFFSET_PARAMETERS), smoothing_distance)`;
- `SUPPORT_SURFACES_OFFSET_PARAMETERS` is `jtSquare, 0.` (`:100`);
- `smoothing_distance` is the scaled support extrusion width (`:927`).

The same style dispatch is used for the raft contact layer:
`SupportMaterial.cpp:1668-1671` expands the layer-0 overhangs by
`raft_expansion`, and `:1918-1955` constructs the `SupportGridPattern` from
the object's support style and the support flow before extracting the contact
polygons. `SupportCommon.cpp:449-456` then computes the fine raft inflation and
first-layer expansion, and `:474-516` builds the raft base/interface/first
layer polygons from the contact and column polygons. `Slicing.cpp:204-235`
defines the raft layer heights and the contact/interface/base split.

## Ares boundary

The ordinary support path resolves the style in
`crates/ares-core/src/project_slice/support_material/project.rs:358-366` and
passes `snug` into `SupportGridParams`; `support_material/pattern.rs:22-33`
implements the upstream snug branch as a square close followed by
`smooth_outward` at the support extrusion width.

The project raft path constructs `SupportGridParams` in
`crates/ares-core/src/project_slice/raft/bridge/project.rs:57-64` through
`SupportGridParams::new`, which always sets `snug: false`. Then
`raft/polygons.rs:90-93` extracts the raft contact polygons directly with
`SupportGridPattern`, so a snug support style still uses the grid rasterizer
for the raft contact layer and propagates the grid-snapped footprint into the
raft base and first layer. The result differs from Native in the raft
footprint, skirt bounding box (M555), and layer time.

The fix resolves the support style in the raft stream builder and sets
`SupportGridParams::snug`, then routes the raft contact extraction through the
same `SupportPattern` Grid/Snug dispatch used by ordinary support. The raft
expansion, fine inflation, base/interface/first-layer expansion and fill
generation remain unchanged.

## Scope

The change is limited to raft contact polygon extraction style. Non-snug
styles keep the existing `SupportGridPattern` path unchanged. Both the
multi-layer raft witness (`--raft-layers 50`) and the minimal raft control
(`--raft-layers 3`) on the CORE ONE fixture must match Native through the
public API and CLI, after normalising only the generator banner line.
