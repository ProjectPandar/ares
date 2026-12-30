# Large-project loading: cached mesh facts, flat topology, and the streaming XML follow-up

Source boundary: `OrcaSlicer/src/libslic3r/Model.hpp`, `Model.cpp`,
`MeshSplitImpl.hpp`, `TriangleMesh.hpp`, `TriangleMesh.cpp` and
`Format/bbs_3mf.cpp`, plus `OrcaSlicer.cpp` CLI admission/action order.

This specification covers four independent loading changes (A–D) and records the
design for the deferred single-pass model-XML reader. Each change is a source-cited
rewrite slice of the upstream behavior named below, not a new Ares pipeline.

## Slice A — cache `is_splittable` per mesh and build the flat vertex-face index

Upstream: `ModelVolume::is_splittable` (`Model.cpp:2703-2710`) caches
`m_is_splittable` in the volume; `its_is_splittable` (`MeshSplitImpl.hpp:203-215`)
walks patches over `create_face_neighbors_index` (`MeshSplitImpl.hpp:233-272`),
whose incidence is `VertexFaceIndex` (`TriangleMesh.hpp:172-195`,
`TriangleMesh.cpp:1590-1623`): a prefix-sum vertex-to-face CSR array built by
scatter and scanned in ascending face order. Ares currently recomputes
`mesh_slicer::has_second_patch` (`topology.rs:174-206`) on every call using a
`HashMap` of edges and a `Vec<Vec<usize>>` per triangle; `ares-wasm/scene.rs`
calls it for every volume on every `scene()`.

Destination boundary: `mesh_slicer` gets a shared flat `VertexFaceIndex` and a
single opposite-direction face-neighbour builder ported line-for-line from
`create_face_neighbors_index` (`edge_index` order `(v0,v1)`, `(v1,v2)`, `(v2,v0)`,
ascending `other_face > face_idx`, opposite-edge check, skip when the other side
is already paired). `has_second_patch` keeps the upstream first-patch/second-patch
visit semantics (`its_is_splittable`) but uses that builder. `MeshGeometry`
(`project/domain/mesh/geometry.rs`) owns an `OnceLock<bool>` cache and
`ProjectVolume::is_splittable` (`project/domain/split.rs:359`) returns it. No
threads are used, so the same code runs on native and wasm32 without `rayon`.
`Model::is_splittable` (the STL soup proxy) keeps its welded-index step and calls
the same flat builder; the STL reader itself is not changed here (deferred slice 4).

Cache invalidation (upstream drops `m_is_splittable` in `set_mesh`/`reset_mesh`,
`Model.hpp:894-900`, `repair` `Model.cpp:3029-3048`, `split` `Model.cpp:3020`,
`transform_this_mesh` `Model.cpp:3131/3143` and the column-merge `reset_mesh`
`Model.cpp:2395`). Ares mutation sites and their treatment:

- Fresh geometry (`MeshGeometry::new` from `load/mesh_prepare.rs`, multipart
  import, OBJ/AMF/DRC load, `MeshGeometry::with_triangles`): cache starts empty.
  This covers `repair` (`project/domain/repair.rs:119`), split components
  (`project/domain/split/components.rs`), planar/connector cuts
  (`project/domain/cut.rs:343`, `cut/one_sided.rs:207`, `cut/dowel.rs:96`),
  `auto_orient/project.rs:122`, and `ProjectMesh::new` in multipart/unit paths.
- In-place vertex changes: `MeshGeometry::vertices_mut` (STL unit conversion,
  `domain/stl_units.rs:300`) and `MeshGeometry::scale` (CLI unit conversion,
  `domain/cli_transform/convert_unit.rs:164`, `stl_units.rs` conversion) reset
  both the hull and the splittable cache, matching the upstream
  set_mesh/recompute boundary and keeping no stale flag after any conversion.
- Geometry replacement through `ProjectMesh::with_triangles` (repair) already
  creates a new geometry; `ProjectObject::split` / `cut` replace volumes with
  freshly constructed meshes; `ProjectMesh::clone` shares `Arc<MeshGeometry>` and
  therefore shares the derived value while the mesh is identical.
- `ModelObject::split` assigning split pieces (`Model.cpp:3020` sets
  `m_is_splittable = 0`) is represented by new volumes whose caches compute on
  first use (their meshes are single-piece). No stale copy is possible because
  split results are fresh `ProjectMesh` values.
- Removed/reset volume paths (`reset_mesh` in upstream column merge and
  `remove_object`/delete operations) drop the volume, so no cache remains.

Included: opposite-direction neighbour relation, first-patch traversal, two-patch
answer, deterministic ascending face order, wasm32 single-thread path.
Deferred: any use of `TriangleMesh::its_split` topology indexing inside this
slice; STL reader/indexing rewrite.

## Slice B — one volume computation and the same flat index for `--info`

Upstream: `TriangleMesh::fill_initial_stats` (`TriangleMesh.cpp:61-70`) computes
`its_volume` once into `TriangleMeshStats::volume` and builds face neighbours via
`its_face_neighbors`/`create_face_neighbors_index`; `TriangleMesh::volume()` reads
the cached statistic. Ares `project/domain/print_info.rs` computes volume twice:
`stats_volume()` (raw mesh copy + `its_volume`) and again inside `mesh_stats` on
the transformed mesh, whose result is immediately overwritten by the caller with
`transformed_volume`; face neighbours use `HashMap<u32, Vec<usize>>` and one
`Vec` per vertex.

Destination boundary: `print_info.rs` deletes the discarded `its_volume` call
and uses the shared flat `VertexFaceIndex`/opposite-neighbour builder from slice
A; `open_edges` and `patches` keep the same neighbor-slot order and traversal.
The printed volume stays the existing transformed raw volume (same f64 multiply
and f32 cast), so `--info` stdout is byte-identical. Native and wasm use the
same sequential builder; no threads are introduced.

## Slice C — `--export-stl` uses the version read while loading

Upstream: `_BBS_3MF_Importer::_load_model_from_file` checks the root model's
application version while reading it (`bbs_3mf.cpp:1537-1551,1944-1947`), and the
CLI reports `CLI_CONFIG_FILE_ERROR`/`FileVersionNotSupported` before actions run
(`OrcaSlicer.cpp:1758-1779, 4254-4262`). Ares `CliPresetProject::open_3mf` ->
`LoadedProfileProject::open` already performs `prefetch_and_check_version`
(`project/load/profile_project.rs:23-50`) and stores the loaded project. The
export STL route still calls `export_stl/validate.rs::reject_newer_project` ->
`validate_project_version`, reopening the archive and running `ModelIdentity`
(deserialize/validate root XML) a second time. This is observable on projects
whose root model carries the mesh (the painted fixture: `--export-stl` 4.37 s vs
`--info` 2.73 s).

Destination boundary: `export_stl::export` keeps `reject_newer_project` at the
same point in the error order (after input reads and the technology check,
before saved/plain dispatch) but passes the admission state: a first saved 3MF
was already version-checked during load, so no archive/XML reread occurs; when
`--allow-newer-file` is set the check is skipped as before; if the first input is
not 3MF or admission has no project, the old validation path is retained so
non-3MF/direct callers keep their exact errors. Included: newer-version rejection
order, empty-project fallback, allow-newer-file semantics. Deferred: changing the
version parser or archive reader.

## Slice D — instance bounding boxes from cached mesh bounds

Upstream: `ModelObject::instance_bounding_box(const ModelInstance&, bool)`
(`Model.cpp:1778-1796`) transforms every model-part vertex through
`inst_matrix * v->get_matrix()` in `double` and merges the bounds; `TriangleMesh::
transformed_bounding_box` (`TriangleMesh.cpp:456-462`) is the per-vertex f64
formula. Partplate membership calls this box for every instance
(`PartPlate::intersect_instance`, `PartPlateList::reload_all_objects`,
`notify_instance_update`). For 100 copies of a 1.4 M-triangle object Ares
rescans 140 M vertices in `plater/selection.rs::instance_bounding_box`.

Destination boundary: `MeshGeometry` caches its local f64 vertex bounds
(`OnceLock<Option<(min,max)>>`), reset on `new`, `with_triangles`, `vertices_mut`
and `scale`. `instance_bounding_box` uses the cached bounds only when the
combined linear part of `instance_transform * volume.transform` has at most one
non-zero coefficient per output row (translations, scales, mirrors and signed
axis permutations): in that case each output axis is monotonic in one input axis,
and transforming the eight cached-box corners through the same
`Transform3d::transform_point` f64 expression yields the exact same f64 min/max
as transforming every vertex. For every other matrix (any rotation with two or
more non-zero coefficients in a row) it falls back to the original vertex loop,
so results are exact f64 equal to `ModelObject::instance_bounding_box` for all
inputs. Empty volumes contribute nothing exactly as before. Included: exact
programme formula and error/no-volume sentinel behavior; deferred: caching
per-instance boxes or changing convex-hull-2D/plate checks.

## Deferred design (one page): read and check the model XML in one streaming pass

Upstream: `bbs_3mf.cpp::_extract_model_from_archive` / `ObjectImporter`
(`~6110-6147`) streams `mz_zip_reader_extract_to_callback` chunks into an expat
`XML_Parser`. Expat validates well-formedness and attributes while callbacks
append vertices/triangles directly to `indexed_triangle_set`; no uncompressed
model buffer and no document model exist. Ares currently inflates the model
entry into a `Vec<u8>`, runs `validate_xml` (`project/xml.rs`: `NsReader`, event
walk, `ignore::Rewrite`, strict character checks, ignored-subtree skip,
`backup_ids` capture), then runs a second `quick_xml::de` pass into
`ModelDocument`, then `mesh_prepare` copies into `ProjectMesh`. For the 116 MB
`big.3mf` model this is ~8 s of load and a 544 MB wasm heap peak; the browser
import wall is 8.6 s of which XML read/check is about 7 s.

Design:

1. Open the model entry as a streaming reader (`ZipFile`/inflate `Read` wrapped
   in a bounded `BufReader`) and drive one `quick_xml::NsReader` event loop.
   Reuse the existing validation helpers from `project/xml.rs` unchanged:
   `begin_root`, `element::validate`, `validate_attributes` (clean-ASCII fast
   path, slow decode/normalize/legal-character path), `is_clean_ascii_text`,
   `validate_literal_characters`, `Event::GeneralRef` (char ref only or one of
   the five predefined refs; no general entities), `DocType` rejection,
   declaration-once-before-root, depth <= 256, attributes <= 1024, namespace /
   `requiredextensions` checks, and the expat buffer limit for roles that use it.
2. Preserve `ignored`/`rewrite` semantics without materialising a rewritten
   document: keep the same `ignore::Ignored` state machine for start/empty/end
   events (ignored elements still have attributes validated with `backup_ids =
   None`; text/CDATA inside ignored subtrees still runs character validation;
   ignored elements are not passed to the builder). `backup_ids` are captured
   for model objects exactly where `validate_attributes` captures them today;
   no `Rewrite` buffer is needed because the builder simply skips ignored
   events. Non-model XML (`Relationships`, settings/preview XML) keeps the
   existing buffered path until the same reader migrates them.
3. While validating each event, feed a role-specific builder that produces the
   same values as the present serde model (`ModelDocument`/per-object geometry
   buffers, metadata, vertices, triangles, paint strings, components, build
   items). Build directly into the destination mesh buffers (or a compact
   per-model builder) rather than a second generic document; assemble order and
   ownership follow `graph::load`/`assemble` unchanged.
4. Error order: today's two passes report the **first XML validation error over
   the whole document** before any serde value/type error. In one pass, record
   the first builder/attribute-conversion error but continue validating events
   to EOF; if an XML validation error occurs later, return that XML error;
   otherwise return the recorded builder error, mapped through the same
   `invalid_xml(role, error)` formatting/wording as the serde path. Attribute
   numeric parse failures therefore cannot mask malformed XML later in the
   file. `validate_xml` and the serde deserializer remain the reference oracle
   in tests, with byte/error comparison over malformed, ignored-namespace,
   entity, character-reference and boundary-size fixtures.
5. Memory: remove the 116 MB uncompressed buffer (one streaming inflate),
   remove the second parse, and remove the full `ModelDocument` intermediate
   (`ModelDocument` currently holds ~174 MB of per-triangle `TriangleCodes(Vec<u8>)`
   and strings for big). Peak is then module stream buffers + final mesh +
   sparse annotations, approximately the Native 380-600 MB shape instead of
   Ares 544 MB wasm / 439 MB parse growth, and XML wall drops from ~7 s to the
   single validation+build pass (~3-4 s native estimate). The compressed zip
   entry is not retained after streaming. This is the follow-up after the
   four active slices and after the pending XML-reader branches settle.

## Verification gate for A–D

Every slice is committed as docs -> tests (RED where output/error behavior is
observable) -> implementation/perf, with no new `unsafe`/`#[allow]`/`#[expect]`,
all Rust files <= 400 LOC, fmt/Clippy four-target gate, web unit tests, and
old-build/new-build equality over `--info`, `--export-stl`, `--export-3mf` for
the parity projects plus split/assemble/cut suites. Benchmarks: `big.3mf`,
`ball.stl`, painted, many-objects, many-copies, a 100-copy 1.4M-triangle project
(CLI CPU seconds/peak RSS, browser `scene()`), with byte-identical stdout/STL/
3MF/G-code and identical warnings/error order.
