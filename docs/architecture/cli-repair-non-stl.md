# Transform-phase `--repair` for all loaded CLI model formats

Status: upstream parity slice for `--repair` on direct non-STL CLI inputs.
Upstream truth: OrcaSlicer v2.5.0 (`src/OrcaSlicer.cpp`, `src/libslic3r/Model.cpp`).

## Upstream Boundary

During CLI pre-process commands, `OrcaSlicer.cpp:5246-5260` runs `repair` at
its argv position across every `Model`, `ModelObject`, and `ModelVolume`
loaded into `m_models`, regardless of whether the source file was STL, OBJ,
AMF, DRC, or 3MF:

- Each volume calls `volume->repair(true, &stats, &error)` (`Model.cpp:3029-3048`),
  which runs `MeshRepair.cpp::repair_its` and keeps the original mesh if no
  manifold volume survives.
- `object->invalidate_bounding_box()` refreshes object bounds after volume
  repair so grounding, arrangement, and slicing see the repaired geometry.

## Ares Destination

- `crates/ares-core/src/project/domain/repair.rs`: add
  `CliModel::repair_volumes(&mut self) -> Result<(), SliceError>` covering every
  `CliModel` variant (`Stl`, `Obj`, `Amf`, `Drc`, `Plain`, `Saved`, `Prepared`)
  via the existing `ProjectVolume::repair_mesh` and `Project::repair_volumes`
  helpers.
- `crates/ares-cli/src/direct_stl.rs`: the route now applies the ordered
  `CliSavedProjectTransform::Repair` through the shared transform list instead
  of a fixed `args.repair` branch.

## Scope

- Included: `--repair` on single- and multi-input CLI slicing for OBJ, AMF,
  DRC, plain/saved 3MF, and `--clone-objects`-prepared models alongside STL.
- Deferred: `--export-stl` repair routing is already handled by
  `project/export_stl`; `first_3mf` single-3MF repair already calls
  `Project::repair_volumes()`.
