# Boost Voronoi Zero-Length Segment Site-Event Parity

## Upstream Source Boundary

- `boost/polygon/voronoi_builder.hpp:70-95` (`voronoi_builder::insert_segment`):
  - Unconditionally inserts **three** `site_event` entries for every input segment `(p1, p2)`, even when `p1 == p2`:
    1. `site_event(p1)` tagged with `SOURCE_CATEGORY_SEGMENT_START_POINT`
    2. `site_event(p2)` tagged with `SOURCE_CATEGORY_SEGMENT_END_POINT`
    3. `site_event(p1, p2)` (`SOURCE_CATEGORY_INITIAL_SEGMENT`) when `point_comparison_(p1, p2)`, else `site_event(p2, p1)` (`SOURCE_CATEGORY_REVERSE_SEGMENT`)
- `boost/polygon/detail/voronoi_structures.hpp:123-126, 206-208` (`site_event::operator==`, `site_event::is_segment`):
  - `is_segment()` returns `(point0_.x() != point1_.x()) || (point0_.y() != point1_.y())`. When `p1 == p2`, all three events have `is_segment() == false` and compare equal to `site_event(p1)`, so `init_sites_queue()` runs libstdc++ `std::sort` over all `3 * N` site events before `std::unique` deduplicates coincident point events.
- `OrcaSlicer/src/libslic3r/MultiMaterialSegmentation.cpp:785-851, 1666, 1763-1799` (`colorize_line`, `build_graph`):
  - `colorize_line` can emit a zero-length `ColoredLine` on a painted contour when two zero-length `PaintedLine`s precede a non-zero segment. Passing that contour to `vd.construct_voronoi` depends on both the exact `3 * N` introsort equal-key survivor (`source_index` / `source_category`) and on segment insertion never tagging a cell with `SINGLE_POINT`.
- `OrcaSlicer/src/libslic3r/Geometry/Voronoi.cpp:199-247` (`detect_known_voronoi_cell_issues`, `detect_known_voronoi_edge_issues`):
  - `is_voronoi_diagram_planar_angle` assumes every point-cell focus produced from segment input has `SegmentStart` or `SegmentEnd` category; a surviving `REVERSE_SEGMENT` zero-length cell triggers cell/edge issue detection and rotation repair.

## Ares Destination Boundary

- `vendor/boostvoronoi/src/builder/mod.rs` (split from `vendor/boostvoronoi/src/builder.rs` into submodules under `vendor/boostvoronoi/src/builder/`):
  - `Builder::with_segments` removes its non-Boost `SINGLE_POINT__BIT` single-event shortcut for `line.start == line.end` and emits all three `Site::Point(line.start)` `SiteEvent`s (`SEGMENT_START_POINT__BIT`, `SEGMENT_END_POINT__BIT`, `REVERSE_SEGMENT`) with `self.index_`, matching `boost/polygon/voronoi_builder.hpp:70-95` and `voronoi_structures.hpp:206-208`.
- `crates/ares-core/src/geometry/voronoi/planarity.rs:29-36`:
  - Unchanged; removing `SINGLE_POINT__BIT` from `Builder::with_segments` restores the invariant that segment-only Voronoi diagrams never emit `SourceCategory::SinglePoint`.

## Failure Inventory

1. Equal-key `libstdcxx_sort` + `dedup` survivor shift: emitting 1 event instead of 3 for a zero-length contour segment changes `site_events_.len()` from `3 * N` to `3 * N - 2`, changing which coincident endpoint's `source_index` survives `dedup` and whether `painted/graph/attach.rs` attaches an interior Voronoi edge at a color boundary.
2. `SourceCategory::SinglePoint` panic in `planarity.rs:34`: if the single `SINGLE_POINT__BIT` event survives `dedup` and acts as a parabolic focus in `planarity::angular`, `unreachable!("segment-only source point")` panics.

## Included and Deferred Behavior

- **Included**: Matching Boost `voronoi_builder::insert_segment` 3-event emission for zero-length segments in `Builder::with_segments`, and splitting `vendor/boostvoronoi/src/builder.rs` into submodules (`<= 400` LOC each).
- **Deferred**: `Builder::with_vertices` (true point sites legitimately use `SINGLE_POINT__BIT`) and downstream `MultiMaterialSegmentation` contour filtering are unchanged.
