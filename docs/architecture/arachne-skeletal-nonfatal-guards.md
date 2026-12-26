# Arachne `SkeletalTrapezoidation` Non-Fatal Warning Paths and `isCentral` Guard

## Upstream Source Boundary

- Upstream file: `OrcaSlicer/src/libslic3r/Arachne/SkeletalTrapezoidation.cpp`
- Upstream functions:
  - `SkeletalTrapezoidation::generateTransitionEnd` (`SkeletalTrapezoidation.cpp:1105-1133`)
  - `SkeletalTrapezoidation::isGoingDown` (`SkeletalTrapezoidation.cpp:1215-1229`)
  - `SkeletalTrapezoidation::generateSegments` (`SkeletalTrapezoidation.cpp:1485-1508`)
  - `SkeletalTrapezoidation::propagateBeadingsUpward` (`SkeletalTrapezoidation.cpp:1570-1597`)
  - `SkeletalTrapezoidation::propagateBeadingsDownward` (`SkeletalTrapezoidation.cpp:1622-1668`)
  - `SkeletalTrapezoidation::interpolate` (`SkeletalTrapezoidation.cpp:1671-1675, 1720-1723`)
  - `SkeletalTrapezoidation::generateJunctions` (`SkeletalTrapezoidation.cpp:1765-1770`)
  - `SkeletalTrapezoidation::connectJunctions` (`SkeletalTrapezoidation.cpp:2005-2041`)

## Rust Destination Boundary

- `crates/ares-core/src/arachne/trapezoidation/transitions/segments/junctions.rs`
  - `SkeletalTrapezoidation::connect_quad_junctions_with_passed`
  - `SkeletalTrapezoidation::quad_junction_sides`
  - `SkeletalTrapezoidation::junctions_for_edge`
- `crates/ares-core/src/arachne/trapezoidation/transitions/ends.rs`
  - `SkeletalTrapezoidation::generate_transition_end`
  - `SkeletalTrapezoidation::continue_transition_end`
  - `SkeletalTrapezoidation::is_going_down`
- `crates/ares-core/src/arachne/trapezoidation/transitions/segments.rs`
  - `SkeletalTrapezoidation::store_node_beadings`
  - `SkeletalTrapezoidation::propagate_beadings_upward`
  - `SkeletalTrapezoidation::propagate_beading_downward_to_empty_lower`
  - `SkeletalTrapezoidation::merge_beading_downward`
  - `interpolate_beading`

## Behavioral Gap

Upstream OrcaSlicer release builds compile `SkeletalTrapezoidation.cpp` with `-DNDEBUG`, which compiles out C `assert(...)` statements and executes the immediately following non-fatal warning-and-continue paths (or early `return false;` guard). In `ares-core`, these checks were ported as unconditional Rust `assert!` / `assert_eq!` calls, causing release CLI and WASM panics on sharp multi-tooth and labyrinth geometries with long Arachne transitions (`wall_transition_length`, `wall_transition_angle`, high `wall_loops` / `wall_distribution_count`).

In addition, `generate_transition_end` omitted the runtime `if (!edge.data.isCentral()) { return false; }` guard from `SkeletalTrapezoidation.cpp:1121-1125`.

## Included Upstream Behavior

1. **Junction connection and generation (`junctions.rs`)**:
   - Match `SkeletalTrapezoidation.cpp:2026-2030`: do not abort when `from` and `to` junction counts differ by more than 1; continue with `segment_count = sides.from.len().min(sides.to.len())`.
   - Match `SkeletalTrapezoidation.cpp:2037-2041`: do not abort when paired junctions have differing `perimeter_index`; continue connecting them.
   - Match `SkeletalTrapezoidation.cpp:2005-2009, 2020-2024`: do not abort when `previous.prev` or `next.next` is populated during quad-side concatenation.
   - Match `SkeletalTrapezoidation.cpp:1765-1769`: do not abort when `beading.total_thickness < start_radius * 2`.
2. **Transition-end traversal (`ends.rs`)**:
   - Match `SkeletalTrapezoidation.cpp:1120-1125`: return `false` when `!self.graph.edge(edge).data.is_central()` instead of panicking.
   - Match `SkeletalTrapezoidation.cpp:1112-1116, 1129-1132`: do not abort on `start_position > edge_length` or `f32`-rounded `rest` falling outside `[min(start_rest, end_rest), max(start_rest, end_rest)]`.
   - Match `SkeletalTrapezoidation.cpp:1221-1229`: in `is_going_down`, when `to.bead_count > lower_bead_count + 1`, return `false` without panicking even if `upward_edge` has no recorded transitions.
3. **Node beading storage, propagation, and interpolation (`segments.rs`)**:
   - Match `SkeletalTrapezoidation.cpp:1489-1493, 1502-1506, 1595, 1626-1630, 1639-1643, 1661-1665, 1673, 1722`: remove unconditional release panics on `total_thickness` comparisons and `left_ratio` bounds checks where upstream release builds warn-and-continue or compile out `assert(...)`.

## Deferred Adjacent Behavior

- Emitting `BOOST_LOG_TRIVIAL(warning)` diagnostic log lines from `SkeletalTrapezoidation` is deferred (upstream CLI does not print `BOOST_LOG_TRIVIAL(warning)` to stdout/stderr at default log level).
- Structural invariants in `SkeletalTrapezoidation` that precede mandatory dereferences or pointer unwraps (such as `quad_start.prev.is_none()` and `selected.next.is_some()` in `get_quad_max_r_edge_to`, or `!from.has_beading()` / `!top.is_upward_propagated_only` in beading propagation) remain unchanged.
