# Tree Support Machine Border Plate Origin Parity

## Upstream Source Boundary

- `OrcaSlicer/src/libslic3r/Support/TreeSupport.cpp:698-701` (`TreeSupport::TreeSupport`):
  - Initializes `m_machine_border.contour = get_bed_shape_with_excluded_area(*m_print_config);`.
  - Reads `Vec3d plate_offset = m_object->print()->get_plate_origin();`.
  - Translates `m_machine_border` by `Point(scale_(plate_offset(0)), scale_(plate_offset(1))) - m_object->instances().front().shift` so the bed polygon aligns with centered objects on plates beyond Plate 1.

## Ares Destination Boundary

- `crates/ares-core/src/project_slice/support_material/project/bed.rs` (`polygon`):
  - Accept `plate_origin: (f64, f64)` alongside `settings` and subtract the scaled plate origin from `shift` (matching `TreeSupport.cpp:699-701` and `exclusion_volumes.rs:66-93`).
- `crates/ares-core/src/project_slice/support_material/project.rs`:
  - Pass `(settings, traversal.project.plate_origin())` into `bed::polygon(...)` without exceeding the 400 LOC file limit.

## Included and Deferred Behavior

- **Included**: Translating the tree-support machine border polygon by `plate_origin` so Plate 2+ tree supports (organic, slim, strong, hybrid) see the same build plate boundary as Plate 1.
- **Deferred**: Normal support 3D exclusion-volume trimming already applies `plate_origin` in `exclusion_volumes.rs:66-93` and remains unchanged.
