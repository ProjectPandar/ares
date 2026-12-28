# 3MF relationship targets are literal package member paths

OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) stores 3MF relationship
`Target` values as literal package member paths. `_handle_start_relationship`
keeps the first 3dmodel target as `m_start_part_path` and later targets in
`m_sub_model_paths` (`Format/bbs_3mf.cpp:5153-5159`). Model relationship files
are found by inserting `_rels/` into that literal start path
(`:1866-1878`). Every model part is opened through `_extract_from_archive`
(`:2533-2545`), which strips one leading `/` and locates that exact literal
name (ASCII case-insensitively); it never joins a relative target to the
relationship owner's directory and never removes `.` or `..` segments. A target
such as `Objects/part.model`, `3dmodel.model`, `./3dmodel.model`, or
`../3D/x.model` therefore looks for that literal member, not the owner-relative
equivalent. A sub-model target that cannot be found makes the whole model load
fail (`:1900-1924`, `OrcaSlicer.cpp:1758-1762`), which the CLI reports as exit
250 (`CLI_DATA_FILE_ERROR -6`) with `Loading of a model file failed.`

Ares currently uses `PackagePath::resolve` for relationship targets in
`load/graph.rs` (`:151-161`, `:186-199`) and `load/previews.rs`. For a root
model at `3D/3dmodel.model`, a sub-model relationship target
`Objects/part.model` is joined to `3D/Objects/part.model` and accepted, while
Native looks only for literal `Objects/part.model` and refuses the package.
Dot-segment targets also pass through owner-relative resolution instead of the
literal lookup.

The Rust destination is `crates/ares-core/src/project/relationships.rs` and
`crates/ares-core/src/project/load/graph.rs`: resolve every relationship target
with `PackagePath::entry` (the leading-slash strip and validation used by the
package path type) rather than `PackagePath::resolve`, for both root package
relationships and relationships owned by a model part. Missing literal targets
propagate as model-load failures through the existing load error mapping.
Component and build-item part references use the same literal package-path
lookup (`bbs_3mf.cpp:4076-4094,4118-4133,4361-4378`), so a literal target that
names an existing package member remains addressable. `PackagePath::resolve` is
no longer used for part identity.

Included: literal relationship targets for package `.rels` and model `.rels`,
including relative targets and targets containing `./`/`../` or another start
folder, with the Native load failure that follows from a missing target.

Deferred: version-refusal ordering, component-cycle error mapping, repeated
build-item plate membership, build-item `p:path` plain export, layer members in
plain export, and empty-mesh STL export.

Tests mutate a valid package's root and sub-model relationship targets to
relative and dot-segment spellings (`3dmodel.model`, `./3dmodel.model`,
`../3D/x.model`, and owner-relative `Objects/...`) and compare `--info`,
`--export-stl`, `--export-3mf`, and `--slice` against live OrcaSlicer in both
lanes. They also keep a literal target that names an existing package member
accepted.
