# Tool filament selection: gap fill and inner-wall classification

## Upstream boundary

`GCode/ToolOrdering.cpp:143-164` (`region_filament`) selects the 1-based
filament of an extrusion collection:

- When `extrusions.has_infill()` (`ExtrusionEntityCollection.hpp:76-79`,
  `ExtrusionEntity.hpp:79-88`): without solid infill it selects
  `sparse_infill_filament_id`; otherwise it folds the roles of all entities
  except `erGapFill` into one role (`:149-153`) and selects top/ironing,
  bottom, or internal-solid filament. Gap fill therefore takes the filament of
  the surface it fills.
- Otherwise for walls, including gap fill between walls, it selects
  `inner_wall_filament_id` only when the collection is non-empty and every
  entity satisfies `is_inner_wall`, else `outer_wall_filament_id` (`:160-163`).

`ExtrusionEntity.hpp:166-170` defines
`is_inner_wall(entity) = entity.inset_idx >= 0 ? entity.inset_idx > 0 : entity.role() == erPerimeter`;
overhang paths share the overhang role across walls, so the inset index is what
separates inner from outer walls there.

`GCode.cpp:7233-7252` splits a mixed wall collection only when
`outer_wall_filament_id != inner_wall_filament_id` and some (not all) entities
are inner walls, routing each entity by `is_inner_wall`. Collections that are
not split are routed whole through `region_filament`.

## Rust destination

- `crates/ares-core/src/project_slice/extrusion_islands/tool_regions.rs`:
  provide the shared `is_inner_wall` predicate over classic entities using
  `inset_idx`, with the role fallback for unset indices.
- `crates/ares-core/src/project_slice/gcode_emit/layers/tool_buckets/object.rs`:
  classify wall collections and split by the same predicate; when not split,
  choose inner filament only when all walls are inner. For fill collections,
  exclude `GapFill` from the role fold while keeping the infill/solid booleans.

## Included / deferred

Included: fill-collection filament selection ignoring gap fill for the surface
role; wall collection routing and mixed splitting by `inset_idx` with role
fallback.

Deferred: filament map / mixed-slot resolution beyond the existing
`LayerTools::extruder` path.

## Verification

Both-lane parity tests
`crates/ares-cli/tests/orca_parity/runner/sweep_tool_filament.rs`:

- Two-color sphere OBJ with `internal_solid_filament_id=2` (gap fill shares
  the internal-solid surface filament).
- Hotend STL with `outer_wall_filament_id=2` (mixed wall collection split by
  `inset_idx`, including overhang roles).

Complete G-code (generator line normalized) and the result report are compared
against Native.
