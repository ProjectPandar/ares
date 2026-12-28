# 3MF package member lookup follows miniz ASCII case-insensitivity

OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) treats package member
lookup as ASCII case-insensitive (`flags = 0` in
`deps_src/miniz/miniz.c:4248–4257,4316–4387`). The root start part is the first
3dmodel relationship `Target` (`Format/bbs_3mf.cpp:5153–5159`). The importer
strips one leading `/` and looks the path up through `_extract_from_archive`
(`:2533–2558`); it does not require the target to equal `3D/3dmodel.model`.
The sub-model relationships path is derived from that start part by inserting
`_rels/` and appending `.rels` (`:1866–1878`), then located with the same
case-insensitive lookup. Other package readers locate recognized members by
case-insensitive names as well (`:2015–2130`), including `.rels` and
`Metadata/*` inputs.

Ares currently has exact member comparisons in several places. `ProjectArchive`
indexes entries in a case-sensitive `BTreeMap` (`archive.rs:17–19`) and `read`
requires an exact key (`archive.rs:61–86`). `read_optional` and several callers
check `paths().contains` or compare fixed names exactly. The plain-export
preflight additionally requires the resolved root relationship target to equal
literal `3D/3dmodel.model` and reads that fixed member (`export/geometry/load.rs:145–172`),
while the saved export reads the fixed model member again
(`export/saved.rs:129`). A package whose start part uses another valid path or
whose root, sub-model relationship, or metadata member differs only by ASCII
case therefore fails Ares even where Native succeeds.

The Rust destination is `crates/ares-core/src/project/archive.rs`: add one
`ProjectArchive::locate` lookup that resolves a `PackagePath` by ASCII
case-insensitive comparison (with the exact key preferred when both spellings
are present), and route every archive member reader through it. `read` uses the
located entry, and existence checks use `locate` rather than `paths.contains`.
The start part is read from the resolved package relationship target instead of
the fixed literal; the plain and saved export preflights reuse that resolved
member. Apply the same lookup in the full project graph, plain import, plain
export, saved export, root and sub-model `.rels` reads, and `Metadata/*`
readers (`load`, `load/io.rs`, `load/graph.rs`, `load/profile_project.rs`,
`load/model_identity.rs`, `export/geometry/load.rs`, `export/saved.rs`, and the
metadata sidecar loaders). This replaces the exact-key scaffold in those
readers; no reader keeps a second exact-name comparison.

Included: ASCII case-insensitive package member lookup with leading-slash
stripping as in `_extract_from_archive`, arbitrary root start-part targets,
case-insensitive sub-model `.rels` resolution, and case-insensitive
`Metadata/*`/`.rels` reads across all CLI routes.

Deferred: literal resolution of relative relationship targets (a separate
slice), version-refusal ordering, component-cycle failure mapping, direct build
item `p:path` in plain export, layer members in plain export, and empty-mesh STL
export. Non-UTF-8 native/unicode-extra member fallback (`:2541–2556`) is not
introduced by this slice; Ares continues to validate UTF-8 package paths.

Verification uses synthetic valid 3MF packages with a nonstandard start-part
path and case-varied root model, sub-model `.rels`, root `.rels`, and metadata
members, compared against live OrcaSlicer on `--info`, `--export-stl`, and
`--export-3mf` in both lanes.
