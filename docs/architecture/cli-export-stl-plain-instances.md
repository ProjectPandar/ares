# CLI STL export plain 3MF volumes and instance flags

## Upstream

Plain 3MF loading retains every expanded `ModelVolume` and every build-item
instance (`bbs_3mf.cpp:4361-4430,4429,4448`). A build item's `printable`
attribute is stored on the created `ModelInstance` (`:4397`), and any
`auto_drop="0"` marks the object `auto_drop = false` (`:4120-4133`); the
object-level automatic bed drop runs only when `auto_drop` is true
(`Model.cpp:1896-1921`). A sole volume's offset is folded into the instance
before export (`bbs_3mf.cpp:2337-2358`), while multiple volumes keep their
own transforms.

`ModelObject::mesh()` (`Model.cpp:1675-1702`) starts from `raw_mesh()`,
which transforms each model-part volume by its volume matrix and merges the
volumes, then transforms a copy by every instance matrix and merges the
instances (`ModelInstance::transform_mesh`, `Model.cpp:3184`). Every
transform round-trips through binary32 per vertex (`its_transform`).
`printable` does not filter STL export: non-printable instances are written
like printable ones, while arrangement places them in the unprintable area
(`OrcaSlicer.cpp:5691-5711,6012`).

## Ares

`ares-core` `project::export_stl::geometry::plain` builds one export mesh
per plain object from all model-part volumes: a single volume keeps the
folded instance frame, and multiple volumes are merged after their volume
transforms with a binary32 cast per vertex. The object's instances are
carried with their transforms and `printable` / `auto_drop` flags through
`Mesh::plain`, the plain orientation model (`ImportedStl`), and the CLI
object builder. `Mesh::plain` grounds the object only when the loaded source
requires bed placement and the object-wide `auto_drop` flag is true.
Arrangement receives the same flags, so non-printable instances fall into
the unprintable arrangement region while raw and oriented export include
all instances.

## Scope

- Plain 3MF objects with multiple component volumes, across raw, default or
  forced arrangement, and oriented export.
- Plain 3MF instances with `printable="0"` or `auto_drop="0"`, across raw,
  arranged, and oriented export.
- Deferred: saved-project instances and cut metadata, covered by separate
  export routes.
