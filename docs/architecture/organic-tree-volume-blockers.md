# Organic Tree Support Volume Blocker Scope Parity

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/Support/TreeModelVolumes.cpp:111-134` (`TreeModelVolumes::TreeModelVolumes`):
  - Populates `m_anti_overhang = print_object.slice_support_blockers();` (`Print.hpp:526`: `slice_support_volumes(ModelVolumeType::SUPPORT_BLOCKER)`), shifting by `m_raft_layers.size()` when rafts are present.
  - Does **not** call `project_and_append_custom_facets(false, EnforcerBlockerType::BLOCKER, ...)` — painted support blocker facets are excluded from `TreeModelVolumes`'s 3D collision/avoidance `m_anti_overhang` geometry.
- `OrcaSlicer/src/libslic3r/Support/TreeSupport.cpp:1174-1178` (`TreeSupport::detect_overhangs`):
  - Separately slices `m_object->slice_support_blockers()` and appends `project_and_append_custom_facets(false, EnforcerBlockerType::BLOCKER, blockers)` so both blocker volumes and painted blocker facets suppress overhang detection.
- `OrcaSlicer/src/libslic3r/Support/TreeSupport3D.cpp:3518-3530` (`TreeSupport3D::generate_support_areas`):
  - Constructs `TreeModelVolumes` (volume blockers only) and calls `tree_support->detect_overhangs()` (volume blockers plus painted blocker facets).

## Ares Destination Boundary

- `crates/ares-core/src/project_slice/support_material/project.rs`:
  - Keep `volume_blockers` from `annotations::slice_volumes(..., ProjectVolumeType::SupportBlocker, ...)` separate from `blockers` (which additionally appends painted blocker facets via `facet_projection::append(&facets, 2, &mut blockers)`), and pass `volume_blockers` on `TreeInput`.
- `crates/ares-core/src/project_slice/support_material/tree/organic/generation.rs`:
  - Pass `input.volume_blockers.to_vec()` to `TreeModelVolumes::new(...)` while keeping `input.blockers` for `SmartOverhangs::finalize_layer` overhang detection.

## Included and Deferred Behavior

- **Included**: Separating support blocker volumes (`TreeModelVolumes::m_anti_overhang`) from combined volume + painted blocker facets (`TreeSupport::detect_overhangs`) for organic (`default`) tree support generation.
- **Deferred**: Non-organic tree support (`tree_slim`, `tree_strong`, `tree_hybrid`) and normal (`grid`/`snug`) support already match upstream blocker projection boundaries and are unchanged.
