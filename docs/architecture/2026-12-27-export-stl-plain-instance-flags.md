# Plain 3MF Instance Flags in STL Export

## Upstream Boundary

- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:4130-4133`: parses build-item `printable` and legacy `auto_drop` attributes (`m_items_auto_drop_off`).
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:4361-4397,4429,4448`: stores `printable` on each `ModelInstance`.
- `OrcaSlicer/src/libslic3r/Format/bbs_3mf.cpp:2263-2270,2288,4502`: resolves object-wide `auto_drop` from metadata, falling back to the legacy build-item carrier.
- `OrcaSlicer/src/libslic3r/Model.cpp:1896-1921` (`ModelObject::ensure_on_bed`): skips grounding when `auto_drop` is false.
- `OrcaSlicer/src/OrcaSlicer.cpp:6009-6013,6078-6088`: arranges non-printable instances and moves them onto the virtual bed (`PartPlate.cpp:7923-7945`).
- `OrcaSlicer/src/OrcaSlicer.cpp:6398-6411,8332-8370`: `--export-stl` / `--export-stls` write every model object from the loaded model.

## Rust Destination

- `crates/ares-core/src/project/export_stl/geometry/mesh.rs` (`Mesh::plain`): retains build-item flags in `plain_instances`, while `format.instances` carries only transforms.
- `crates/ares-core/src/project/export_stl/geometry.rs` (`orientation_model`): when `plain_instances` is non-empty, attach those instances through `ImportedStl::with_plain_instances` even when the mesh also has a single-volume `format`; OBJ/AMF/DRC meshes have no `plain_instances` and keep the transform-only path.
- `crates/ares-core/src/project/domain/multipart.rs` (`ImportedStl::from_format`, `with_plain_instances`) and `crates/ares-core/src/project/domain/multipart/cli_stl.rs` (`append_stl`): carry `printable` and `auto_drop` into `ProjectInstance`.
- `crates/ares-core/src/project/domain/auto_orient.rs` (`apply_object_orientation`) and `crates/ares-core/src/plater/arrange_job/{prepare.rs,finalize.rs}`: consume the preserved flags when orienting and arranging plain 3MF models.

## Included Behavior

- Single-volume plain 3MF `auto_drop="0"` with `--orient 1 --arrange 0 --export-stl` keeps its instance Z translation instead of grounding.
- Single-volume plain 3MF `printable="0"` with `--arrange 1 --export-stl` / `--export-stls` moves the instance to the arranged virtual bed like Native.

## Deferred Behavior

- Plain 3MF multi-volume objects keep using the existing `plain_cli_model` route in `arranged.rs`.
- Saved project multi-plate `--slice` selection and filename handling remain in the following slices.
