# Large project loading: one-pass model XML

Upstream boundary: `src/libslic3r/Format/bbs_3mf.cpp::ObjectImporter`
(`_extract_object_from_archive`, `bbs_3mf.cpp:6110-6147`,
`mz_zip_reader_extract_to_callback` feeding expat callbacks) and
`_extract_model_from_archive` for the root `3D/3dmodel.model` (`bbs_3mf.cpp:2652-2725`,
called at `:1646, :1893, :1948`), plus the `ModelVolume` mesh construction after
it (`bbs_3mf.cpp:5330-5580`). One streaming model reader serves both the root
model and every `3D/Objects/*.model`; `ModelDocument` retains only non-mesh
data (objects, components, build items, metadata), and the old validate +
deserialize path for model parts is deleted in this slice. The existing archive,
preset and mesh-cache paths stay.

## Measured baseline (OrcaSlicer v2.5.5, base `b21f1bcbd6`)

`big.3mf` is a 3MF whose component model XML is 116 MB uncompressed with
1,398,000 triangles; `ball.stl` is a 1,398,000-triangle binary STL; `painted.3mf`
has 252,000 painted triangles. Host load was ~98, so wall times are noisy; CPU
seconds and peak RSS are stable.

| input / path | wall | CPU | peak RSS | main phases |
|---|---:|---:|---:|---|
| big, Ares `--info` | 19.5 s | 18.2 s | 789 MiB | unzip 0.4, XML validate 2.9, XML deserialize 5.4, mesh 0.4, hull/checks 6.8, stats 2.2 |
| big, Native `--info` | 20.1 s | 19.5 s | 655 MiB | expat stream + mesh 6.3, hull checks 12.0, presets 1.7, stats 0.9 |
| ball, Ares `--info` | 9.24 s | 8.37 s | 836 MiB | parse/repair 2.1, hull 6.2, stats 0.5 |
| ball, Native `--info` | 8.75 s | 8.14 s | 454 MiB | parse/repair 2.2, hull 6.6, stats 0.9 |
| painted, Ares `--info` | 2.74 s | 2.31 s | 118 MiB | XML ~2.0, mesh 0.03, hull 0.03, settings 0.4, stats 0.2 |
| painted, Native `--info` | 3.01 s | 3.40 s | 320 MiB | expat/mesh 2.6, hull 0.03, stats 0.3 |
| big, browser direct import | 40.8 s | — | 913 MB wasm high-water | unzip ~4%, XML validate ~30%, XML deserialize ~53%, mesh ~3%, prep ~8%; scene 2.8 s; transfer 0.09 s; JS heap 42.8 MB |
| big-root, root `3D/3dmodel.model` with the same 1,398,000 triangles | pending slice-A measurement | — | — | all triangles in the root model, same one-pass reader |
| ball, browser direct `loadScene` | 9.93 s | — | 377 MB wasm high-water | parse/repair ~45%, model soup + scene expansion ~55%; positions 50.3 MB, indices 16.8 MB; JS heap 138.6 MB |
| painted, browser direct import | 5.93 s | — | 83 MB wasm high-water | import ~5.9 s, scene 0.44 s; transfer 0.04 s |

Phase shares for the big file come from the existing symbol profile; browser
wall times include host-load variation. Order proposed from this table:

1. **One-pass streaming model XML** (this slice): removes the full 116 MB XML
   buffer, the validation pass, the intermediate `ModelDocument` and the mesh
   copy; biggest gain on `big.3mf` in both CLI and browser.
2. **Hull**: the original computes it while loading too, so every consumer whose
   result is printed or stored (info output, warnings, repair counts, volume
   check) must keep the same computed hull; defer only on routes where nothing
   reads it (name them in the hull slice document). CLI big/ball spend 6-7 s
   and 789-836 MiB peak here.
3. **Indexed STL scene**: build the browser STL scene from the repaired indexed
   mesh instead of the triangle soup and per-corner expansion (ball 50.3 MB
   positions -> 8.4 MB; removes the throw-away `Model`).

## Decision

Write one streaming model reader for `3D/3dmodel.model` and every
`3D/Objects/*.model`: inflate each model entry incrementally, drive one
`quick_xml::NsReader` event loop using the existing expat-equivalent
well-formedness checks and refusals from `project/xml/expat*` in the same pass,
append vertices/triangles and the four facet annotation bitstreams directly, and
build the existing `ProjectMesh`/`MeshGeometry` once. The same element rules,
error text and line numbers (`Error (%s) while parsing '%s' at line %d`) apply to
both root and object model files, including files of other programs that keep
all triangles in the root model. `ModelDocument` keeps only what is not a mesh:
objects, components, build items and metadata. Delete the old validate +
deserialize path for model parts in this slice; no compatibility shell remains
for model XML.

Included: root and component model XML streaming into mesh and facet
annotations; exact triangle order, vertex order and raw-vertex/centering rules;
cancellation/error order; malformed XML and missing member diagnostics; damage
in the middle of triangles, after the last triangle, in facet strings and a
cut-off archive member.

Deferred: hull and indexed-STL items 2-3 above, and archive member ordering
changes. Mesh bytes, saved 3MF, G-code and browser scene content must stay
byte-identical.
