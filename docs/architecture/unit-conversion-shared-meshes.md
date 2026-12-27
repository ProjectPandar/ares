# Unit conversion of shared meshes

## Boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`). `--convert-unit`
(`src/OrcaSlicer.cpp:4961-4972`) chooses a unit per loaded model: metres when
`looks_like_saved_in_meters()` finds any object whose `get_object_stl_stats().volume < 0.008`,
otherwise inches when `looks_like_imperial_units()` finds a sub-threshold object or cut sibling
(`src/libslic3r/Model.cpp:976-1028`). `convert_from_meters(true)` / `convert_from_imperial_units(true)`
then iterate objects in model order and re-read `get_object_stl_stats().volume` at each check
(`Model.cpp:1003-1041`), so an earlier object's in-place scaling changes the shared mesh stats
seen by later objects.

Inside a converted object, `ModelObject::scale_mesh_after_creation` (`Model.cpp:1991-2000`) visits
volumes in order and `ModelVolume::scale_geometry_after_creation` (`Model.cpp:3117-3126`) mutates
the shared `TriangleMesh` behind `m_mesh` with `const_cast` (`TriangleMesh.cpp:258-285`): vertices
are multiplied in float and `m_stats.volume` is multiplied by `factor^3`. Every volume sharing that
`shared_ptr` therefore observes each scaling immediately, and a mesh used by two volumes of one
object is scaled twice. `ModelVolume::m_convex_hull` is a separate per-volume cache: the visited
volume scales its own cached hull once (or recomputes it from the current mesh when empty), so
each volume hull scales once regardless of how many volumes share `m_mesh`, and a skipped object
keeps its original hull. The volume's translation offset is scaled once per visited volume, and
`source.is_converted_from_meters` / `is_converted_from_inches` is marked for every volume of the
converted object. A skipped object keeps its offsets and converted-units mark untouched.

## Audit

Both Native lanes (`official` and `seeded`) agreed on every audited case: two parts sharing one
mesh, two objects sharing one mesh, a modifier sharing the part's mesh, one large and one small
object sharing a mesh (both object orders), instances-only copies, and differing facet paint,
with metre- and inch-sized meshes; through `--info`, `--export-stl`, `--export-3mf` and `--slice 0`,
and after `--repair`, `--scale` (before and after conversion), `--assemble` (before and after
conversion) and `--repetitions 2`. Before the fix Ares diverged wherever shared geometry was
involved: it precomputed all object volumes before converting, and `Arc::make_mut` gave each
volume a separate geometry copy, so shared meshes scaled once instead of per volume, later object
checks saw stale volumes, and exports wrote extra resources instead of reusing the shared pointer.
It also shared one convex hull per geometry, so the print-volume gate saw scaled hulls where Native
keeps a per-volume hull cache.

After the fix every audited row matches Native except two existing route semantics outside this
slice: multi-object saved `--assemble --export-3mf` without `--arrange 1` keeps Ares's documented
UB3 typed refusal where Native writes garbage ([assemble route](2026-12-25-assemble-route.md)),
and `--repair --convert-unit --info` on a modified inch mesh can differ by one f32 ULP in the
printed volume because the existing `--info` route applies ordered transforms before repair while
Native applies `repair` at its argv position; the exported STL/3MF and G-code match.

## Ares destination

`crates/ares-core/src/project/domain/cli_transform/convert_unit.rs` keeps the current unit
detection and then:

1. Iterates objects in order, computing `object_solid_volume` from the current shared mesh stats
   at each object check; skipped objects are not scaled or marked.
2. For each converted object, iterates its volumes in order. For each volume occurrence:
   - before the first mutation of a shared `MeshGeometry`, snapshot its cached hull once and give
     every sharer an `Arc` clone as `ProjectMesh::own_hull`; loading still computes one hull per
     shared mesh, not one per volume;
   - scale the cached stats of every volume sharing the same `MeshGeometry` pointer by `factor^3`;
   - clone the geometry once if shared, multiply its float vertices by the factor, and assign that
     one replacement `Arc` to every sharer (including `mesh_preparation` geometry);
   - scale the current volume's own hull snapshot by the factor, or when that volume had no hull,
     recompute it from the current scaled mesh (`Model.cpp:3120-3122`), then scale its translation
     offset and refresh its converted-unit provenance and `mesh_preparation` component/init shift.
3. `ProjectMesh::convex_hull_3d()` returns the volume's own hull when present, otherwise the
   shared geometry's cached hull. Skipped volumes keep the original hull snapshot, and repair
   drops the own hull when it replaces geometry. Geometry reassignment, materialization and STL
   unit conversion need no own-hull reset because the shared geometry cache already carries the
   current hull until conversion.
4. The print-volume gate uses the transformed convex-hull bounding box for the bed overlap
   precheck and rectangle containment (`Model.cpp:3973-4031`); only circle and convex beds
   transform mesh vertices after that overlap precheck.

Because every sharer keeps one `Arc<MeshGeometry>`, `MeshResources` sees the same pointer after
conversion and shares the exported resource again (`bbs_3mf.cpp:7371-7399`).

## Verification

Compare Native and Ares in both lanes for the audited shared-mesh cases across `--info`,
`--export-stl`, `--export-3mf`, `--slice 0`, `--repair`, `--scale`, `--assemble` and
`--repetitions 2`, including Native round-trip slicing. Existing convert-unit and shared-mesh
tests stay green.
