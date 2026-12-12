# Saved sliced export with painted support facets

## Boundary

OrcaSlicer v2.5.0 slices a saved BBL 3MF whose model part carries
support-painting facet states (`paint_supports` on the part mesh
triangles) on a support-enabled non-belt printer and writes the sliced
package with the attribute preserved; painted enforcer facets add
support contacts and painted blocker facets remove them, changing the
printed result. `Model.hpp:907` declares
`ModelVolume::supported_facets`; `TriangleSelector.hpp` declares
`EnforcerBlockerType` (`NONE = 0`, `ENFORCER = 1`, `BLOCKER = 2`).
`bbs_3mf.cpp:355` names the `paint_supports` attribute
(`CUSTOM_SUPPORTS_ATTR`); the loader collects it per triangle at
`:4040` and stores it into `volume->supported_facets` at `:5383-5388`
(component path) and `:5581-5585`; the writer emits it at `:7763-7770`
whenever `get_triangle_as_string` is non-empty. The printed effect
comes from `PrintObject::project_and_append_custom_facets`
(`PrintObject.cpp:5494`), consumed by SupportMaterial
(`Support/SupportMaterial.cpp:1412-1413`), TreeSupport
(`Support/TreeSupport.cpp:1177-1178`), and TreeSupport3D
(`Support/TreeSupport3D.cpp:242-243`). Nothing upstream on the saved
sliced route refuses facet paint (measured below, both output modes).

Included route:

```text
--slice 1 --arrange 0 --export-3mf export.3mf saved.3mf
```

on a one-plate support-enabled saved project whose model parts carry
`paint_supports` states. Other paint attributes (`paint_color`,
`paint_fuzzy_skin`, `paint_seam`, texture paint) stay refused on this
route. Ares currently refuses every painted saved mesh at one site:
`crates/ares-core/src/project/export/saved.rs:116-118`
(`has_painted_triangles`, `:17-39`, returns `painted saved mesh` for
any non-empty `paint_*` attribute on any part mesh).

`crates/ares-core/src/project/export/scene.rs:101-112` also refuses
painted facets on the unsliced scene route. The accepted volume-type
slices reached the sliced route without lifting their scene refusals;
whether this route reaches `scene.rs` is part of the audit below, and
the refusal is lifted there only if the route reaches it.

## Why the seeded test codes are the GUI triangle-tool codes

The tests seed whole unsplit triangles with codes `4` and `8`. That is
exactly what the GUI support painter writes for a whole triangle
painted as enforcer or blocker:

- The painter's pointer tool selects one unsplit triangle:
  `GLGizmoPainterBase.cpp:910-924` dispatches the brush+pointer path
  to `bucket_fill_select_triangles`; `TriangleSelector.cpp:547-566`
  resolves the hit via `select_unsplit_triangle` and, with
  `propagate = false`, selects only that facet (`select_by_seed_fill`
  at `:557-560` region). No splitting occurs on this path.
- The paint state comes from the mouse button:
  `GLGizmoPainterBase.hpp:256-257` defaults left button to
  `EnforcerBlockerType::ENFORCER` and right button to `BLOCKER`;
  `GLGizmoPainterBase.cpp:805-807` turns the button into `new_state`,
  and `seed_fill_apply_on_triangles` (`TriangleSelector.cpp:2076`)
  sets that state on each selected unsplit triangle.
- On save, `GLGizmoFdmSupports.cpp:608` stores the selector through
  `supported_facets.set`, which serializes it
  (`Model.cpp:4098` → `TriangleSelector::serialize`,
  `TriangleSelector.cpp:1717`): for an unsplit leaf the bitstream is
  `[0, 0, state&1, state&2]` (split sides `00`, then the two state
  bits; `:1767-1782`).
- `FacetsAnnotation::get_triangle_as_string` (`Model.cpp:4112-4133`)
  packs each four bits into one hex digit, most significant bit
  first. State 1 (enforcer) therefore packs to `0100` = `4` and state
  2 (blocker) to `1000` = `8` — the single digits the tests seed. A
  GUI brush stroke that splits a triangle writes longer strings; the
  writer change below encodes the loaded codes back with the same
  packing, so split-triangle strings round-trip as well.

## Measured witness (Native first, both modes)

Synthetic bridge project (two legs and a flat deck `z[8,10]`, deck
underside `z=8` receiving tree support in the control) and wedge
project (legs and a shallow-sloped slab whose underside receives no
support in the control), exported through Native with BBL X1C settings
and `enable_support=1` (`tree(auto)`). Witness inputs seed
`paint_supports` on exactly the underside triangles (`"8"` on both
bridge deck-underside triangles; `"4"` on both wedge slab-underside
triangles) and are then written again through the Native unsliced
export, so each measured input is Native-written and the attribute
round-trips (audit counts: bridge witness 2× `"8"`, wedge witness 2×
`"4"`, controls 0).

- Native: exit 0; 13 members; the sliced archive retains both
  `paint_supports` attributes verbatim.
- The paint changes the printed result in Native: bridge witness
  G-code is 7,044 lines vs 12,560 control (−5,516 lines, support under
  the painted underside removed); wedge witness is 17,024 lines vs
  15,488 control (+1,536 lines, support added under the painted slab).
  A mixed bridge input (one `"8"`, one `"4"`) exits 0 at 11,242 lines.
- Ares at base: exit 243; stderr `Project export to export.3mf failed`
  / `Failed exporting 3mf files. unsupported 3MF export: painted saved
  mesh`; no `export.3mf`. The unpainted controls exit 0 in Ares in
  both modes with G-code byte-equal to Native after banner
  normalization, isolating the paint scan as the single cause.

## Provenance audit (triangle attribute fields vs the writer)

The writer emits each gcode-facing mesh triangle at
`bbs_3mf.cpp:7748-7820`; the painted-support attribute is one of
several per-triangle annotations written there. Only the support
attribute is in scope.

| Field | Upstream writer | Ares destination | Resolution |
|---|---|---|---|
| `paint_supports` per triangle | `:7763-7770`: `supported_facets.get_triangle_as_string(i)` when non-empty | `xml.rs` triangle writer (`project/export/xml.rs:155-159`) currently emits bare triangles | Encode the loaded `FacetsAnnotation` codes per triangle (hex digits, bitstream order reversed, mirroring `Model.cpp:4112`) into the export mesh in `model_part` (`saved.rs:280`) and write the attribute when non-empty. Triangle order and indices are copied unchanged by `model_part`, so annotation indices stay aligned |

`saved.rs` scans the raw source archive bytes for paint attributes
before building the saved model. The writers above never see those
bytes; the admission change is confined to the scan: `paint_supports`
is admitted under `full_cli_slice`, every other `paint_*` attribute
stays refused, and unsliced saved exports keep refusing all paint.
`project/export/scene.rs:101-112` refuses painted facets before any
mesh is built there; the sliced route builds its model through
`from_saved_project_with_extras`, not the scene writer, so the scene
refusal stays unchanged unless the audit proves reachability.

## Ares changes

1. `crates/ares-core/src/project/export/saved.rs`: narrow
   `has_painted_triangles` so `paint_supports` passes when
   `full_cli_slice` is set; all other `paint_*` attributes refuse as
   today, and the unsliced route refuses all paint as today.
2. `crates/ares-core/src/project/facets_annotation.rs`: add the
   per-triangle string encoding (inverse of the existing hex decode),
   mirroring `Model.cpp:4112-4133`.
3. `crates/ares-core/src/project/export/geometry.rs`: carry the
   encoded per-triangle support strings on the export `Mesh`;
   `model_part` fills them from the volume `supported_facets`. Meshes
   built from STL/plain inputs carry none, so those archives stay
   byte-identical.
4. `crates/ares-core/src/project/export/xml.rs`: write
   `paint_supports="..."` after the vertex indices when a triangle's
   string is non-empty, in upstream attribute order.

The slicing engine needs no change: `mesh_prepare.rs:65-70` already
loads `paint_supports` into `supported_facets`, and
`project_slice/support_material/project.rs:104-111` already appends
painted enforcer (state 1) and blocker (state 2) facets through the
`PrintObject.cpp:5494` port on the non-belt path; the controls above
prove the surrounding support path matches Native byte-for-byte.
`mesh_resources.rs:61-72` already treats a painted part as
non-shareable, so painted parts take the per-part mesh path and their
codes ride with that part.

Deferred: `--arrange 1` with painted facets, painted facets combined
with volume enforcer/blocker parts, fuzzy/seam/color/texture paint on
this route, painted facets on the belt route through this export
path, `--min-save` with paint, multi-plate saved projects on this
route, and the unsliced scene route.
