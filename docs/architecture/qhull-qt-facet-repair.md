# Qhull Qt duplicate-ridge repair and mirror-facet deletion

## Contract

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) pins Qhull 8.0.2 in `deps/Qhull/Qhull.cmake:2–7`. `TriangleMesh::convex_hull_3d` calls `its_convex_hull`, which passes the ordered mesh vertices to reentrant Qhull with dimension 3 and `Qt`. Orca walks the resulting facet list, packs vertices on first encounter, and uses the Qhull plane normal to choose triangle winding. This slice extends the existing Qt hull port to two repair paths that affect that output. See `src/libslic3r/TriangleMesh.cpp:515–520,1358–1379,1395–1434` and the [ordered Qt hull contract](qhull-qt-hull-order.md).

The public `ares_core::convex_hull_3d` result must preserve the reference's vertex bit patterns, facet order, complete triangle index sequences, and normal bit patterns for the same ordered `f32` input. The two repair witnesses currently return `None` at `c9b63675ee` despite a successful reference hull.

## Port boundary

All Qhull C references below are relative to `src/libqhull_r/` in the pinned 8.0.2 archive. Extend the existing pure Rust dimension-3 `Qt` backend in `crates/ares-core/src/geometry/quickhull/qt/`, replacing its incomplete duplicate-ridge matching and triangulation relinking paths in place.

- **Duplicate ridges and forced merges.** Match the cone ridges in upstream probe order. Preserve the orientation and distance comparisons used to select the retained pair and mark the sides that require a forced merge. Run duplicate-ridge marking, cycle merging, and forced merging in upstream premerge order. Reuse `matching.rs`, `queue.rs`, and `merge.rs`. Preserve neighbor slots, the facet list, and the order of points passed to repartition. See `poly_r.c:818,937` (`qh_matchneighbor`, `qh_matchnewfacets`), `poly2_r.c:2575` (`qh_matchdupridge`), and `merge_r.c:75,1542,2192,2903` (`qh_premerge`, `qh_forcedmerges`, `qh_mark_dupridges`, `qh_mergecycle_all`).
- **Qt mirror-facet deletion.** Advance through Qt creation, null-facet relinking, and mirror deletion in the upstream phase order. Queue a mirror pair when relinking encounters reciprocal neighbors under the upstream conditions. Visit the pair's exterior neighbors in slot order and preserve the checks for pairs already queued or removed. A relink can enqueue another pair. Finish deletion before packing vertices and preserve traversal order and inherited normals for the surviving children. Extend `triangulation_links.rs` and `output.rs`. See `io_r.c:1103–1110` (`qh_prepare_output`) and `poly2_r.c:3482,3745,3781,3816` (`qh_triangulate`, `qh_triangulate_link`, `qh_triangulate_mirror`, `qh_triangulate_null`).

The boundary is defined behavior for the two witnessed paths under 3D `Qt`. Other dimensions, options, releases, and the pinched-vertex rebuild in `libqhull_r.c:478` are deferred. If tracing identifies a rebuild as necessary for a witness, document that source boundary before extending the implementation.

## Witnesses and verification

Add behavior tests through `ares_core::convex_hull_3d`, the same public API used by `crates/ares-core/tests/auto_orientation_geometry.rs`. Keep each synthetic witness's original point order and `f32` bits. Verify that the baseline fails both success tests before changing the hull implementation. Labels in the table identify the input, while the event counts establish which upstream paths the inputs reach.

| Input | Duplicate-ridge matching calls | Forced merges | Mirror pair deletions | Native vertices / triangles |
| --- | ---: | ---: | ---: | --- |
| 27-point duplicate-ridge witness | 2 | 1 | 0 | 7 / 8 |
| 17-point mirror-facet witness | 1 | 0 | 1 | 10 / 14 |

Compare the public ordered hull output to a live 8.0.2 reference using identical input and output encoding. Include the fixed-seed controls `7549`, `11719`, `14413`, `15526`, `18730`, and `19578`. All six already match with the same encoding and must continue to match. Store the synthetic inputs and generate the reference output at verification time. STL import and placement can change the consumed point stream, so verify these two witnesses through the direct public hull API.

Run the focused public hull and lay-on-face tests and the existing mesh inspection and automatic orientation comparisons in the official and seeded parity lanes. Include the irregular tetrahedron, non-symmetric wedge, and unequal-end prism mesh inspection cases. Preserve their existing comparison rules. Run formatting, workspace Clippy with all targets, wasm32 Clippy, and the CLI MSVC Clippy check.

## Clippy follow-ups

In the code commit, flatten the direct command dispatch around `crates/ares-cli/src/main.rs:58`. Preserve the precedence of inspection, export, and direct STL slicing. In a separate tests-only commit, collapse the nested first-object triangle-count guard at `crates/ares-cli/tests/orca_parity/cli_inspect_mesh.rs:188` while preserving the assertion and its condition.
