# Voronoi circle-event order for Arachne width parity

## Upstream boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`)
passes Arachne's ordered outline segments to
`src/libslic3r/Arachne/SkeletalTrapezoidation.cpp:373–388` and builds the
Voronoi diagram through `src/libslic3r/Geometry/Voronoi.cpp:34–35`.
The Native build uses Boost.Polygon **1.86.0** with GCC **15.3.0** libstdc++.
The circle-event ordering contract comes from those implementations:

- Boost `boost/polygon/voronoi_builder.hpp:159–167,374–378` reverses the
  event predicate for the priority queue and takes its top event to update
  the beach line. `boost/polygon/detail/voronoi_predicates.hpp:174–179`
  compares ascending `lower_x`, then ascending center `y`. It does not
  compare center `x`, site identity, or insertion ID.
- Boost `boost/polygon/detail/voronoi_structures.hpp:303–348` defines
  `ordered_queue<T, Predicate>`: a `std::list` owns the events and a
  vector-backed `std::priority_queue` holds iterators to them. `push`
  inserts one iterator; `pop` removes the heap top and then erases its node.
- GCC 15.3.0 libstdc++ `libstdc++-v3/include/bits/stl_queue.h:836–850,884–891`
  inserts with `push_heap` and removes with `pop_heap`. The relevant
  implementation is `libstdc++-v3/include/bits/stl_heap.h:131–147,194–218,220–267`:
  on insertion, move the new tail up only past a strictly lower-priority
  parent. On removal, save the old tail, promote the better child into the
  hole until reaching the bottom, and sift the saved tail back up using the
  same strict parent comparison. With two equally ranked children, promote
  the **right** child; with only a left child, promote it. These mechanics,
  applied to the actual insertion and removal sequence, determine which of
  several equal-key events is processed next. C++ does not promise this tie
  order across standard-library implementations.

## Why it affects widths

The synthetic 5×5 lattice at 0.36 mm and 0.48 mm creates a vertex incident
on eight co-circular endpoint sites. Both engines receive the same ordered
segments. Circumcenters and sweep keys for the common ordered point-point-point
triples match bit for bit. The engines first select different triples on an
exact queue-key tie: the second local circle-event selection at 0.36 mm and the
third at 0.48 mm. Subsequent circle events and degenerate-edge removal leave a
different representative of the same mathematical center. The raw coordinates
land on different sides of a half-integer rounding boundary, changing the
skeletal rib radius and the first affected perimeter width. The 3×3 lattice
at 0.36 mm has matching ribs and output.

## Rust destination and ordering contract

Replace the `BTreeSet` backing `CircleEventQueue::ce_by_order_` in
`vendor/boostvoronoi/src/circle_event.rs` with a private vector-backed heap
that reproduces the libstdc++ operations above. The existing `CircleEvent`
comparison adds a reverse `CircleEventIndex` tie-break solely to keep equal-key
entries distinct in the set (`circle_event.rs:113–145`). The heap must retain
all entries with equal keys without that tie-break. Keep the event ID for
identity, lookup and invalidation, not priority. The heap takes the least
`(lower_x, center_y)` first; it reproduces the reference sequence under exact
ties, not just the same set of priorities. Do not substitute a generic Rust
heap, stable sort, FIFO/LIFO tie rule, or batch heap construction without
matching this sequence for the same individual pushes and pops.

Keep `CircleEventQueue` as the builder-facing boundary. In
`vendor/boostvoronoi/src/builder.rs`, preserve `Builder`'s event insertion
sites, circle-event consumption, and drain cadence. `CircleEventQueue::deactivate`
already records inactive IDs without removing them from the ordered storage;
`pop_inactive_at_top` discards them only when they reach the top, and
`pop_and_destroy` retires the ID lookup. That behavior must carry over:
marked entries still participate in heap comparisons and rearrangement until
popped, and each discarded entry must take the same heap pop path as a live
entry. Never process an inactive event or remove it early. This matches Boost's
`deactivate_circle_event` and post-step inactive-root drain in
`voronoi_builder.hpp:107–124,254–259`. Preserve identity and lookup for the
beach line and optional diagnostics; diagnostics must not treat heap-array
order as sorted iteration.

## Scope and acceptance

The only behavior change is circle-event queue ordering in the vendored Voronoi
builder. It applies to the shared queue, not a special case in Arachne. Do not
change the site-event queue, site/event predicates, circumcenter arithmetic,
diagram cleanup, repair or rounding, rib distance, beading, width conversion,
or G-code emission. No new platform dependency, FFI, or platform dispatch is
needed. This is a port of defined heap operations on valid sites, not an attempt
to reproduce undefined behavior or a guarantee about other C++ runtimes.

- Use the public slicing interface with both synthetic 5×5 Arachne lattice
  witnesses (0.36 mm and 0.48 mm), keeping their perimeter ordering and other
  settings fixed. Compare the affected wall output to the runtime pinned Native
  reference with the existing strict parity comparator. Both witnesses must
  exercise their defined routes and match Native without masking width, flow
  or coordinates. Check both official and seeded reference modes.
- Replay the 3×3 Arachne lattice at 0.36 mm with the matching settings; its
  previously identical output must remain identical. Keep existing Voronoi
  consumers' parity checks passing because the queue is shared.
- During diagnosis, compare the ordered live selections and inactive-root pops
  against the pinned Native queue for identical input. Confirm that the two
  witness vertices no longer differ before rounding. Treat internal traces as
  diagnostic, not as the committed test contract. Do not commit Native output
  snapshots or relax comparators.
