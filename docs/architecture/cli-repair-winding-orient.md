# Spec — `--repair` reorients inconsistently wound shells on the sliced routes only

> The repair now follows the order in [cli-repair-soup-order.md](cli-repair-soup-order.md).
> Ares file and function names below describe the code before that change.

## Gap

After exact cleanup, the single-shell repair branch
(`crates/ares-core/src/project/export_stl/repair.rs`, `closed_shell`)
refuses every shell whose faces are not already consistently wound.
64 corpus inputs are refused for exactly this reason and no other:
every undirected edge is used exactly twice, but some edge pairs run in
the same direction (no boundary edges, no non-manifold edges). Native
repairs these by reorienting faces. Upstream's orientation step is the
local `orient_soup` (`MeshRepair.cpp:499-601`), reached from
`repair_unit` (`MeshRepair.cpp:1028-1075`) when the soup is not already
oriented-manifold; CGAL `PMP::orient_polygon_soup` (`MeshRepair.cpp:
255-263`) is only the fallback when `orient_soup` reports the result
still invalid, and `orient_to_bound_a_volume` is not on the repair path
at all (`MeshBoolean.cpp:183-191`).

## Why reorientation cannot be skipped or approximated on the slice route

Measurement at the base commit (premise): Ares slicing byte-matches
Native on both the unoriented mesh (no `--repair`) and Native's
repaired mesh in every cross-checked representative, so slice parity is
exactly "produce Native's oriented mesh". Reorienting is observable:
on the subdivided-cube representative, Native's repair-vs-control
G-code differs (12802 vs 12801 stripped lines; perimeter loops run in
the opposite direction), while on the inner representative it is
byte-identical. Admitting the unoriented mesh would emit the control
stream under `--repair`, which is wrong whenever face normals affect
loop direction.

The orientation result itself has no freedom: `orient_soup` assigns
each face a parity by DFS over twin edges, then keeps, per connected
part, the orientation most of the part's area had (area vote, strict
`< 0`). For a closed two-use soup the parity system has exactly two
solutions per part (global flip or not), and the vote picks one, so the
final directed face set is uniquely determined by the geometry —
independent of seed or DFS order (a vote tie keeps the seed parity;
that case is refused below rather than guessed). Exported meshes are
more demanding: they also carry face order and the starting vertex of
each face. On the measured single-component representatives Native's
exported sequence equals the cleaned input sequence with flips applied
and a uniform `rotate_right(1)` per face (CGAL's closing-halfedge
export, `MeshRepair.cpp:1175-1177` — the rule the existing weld path
already mirrors). This slice nevertheless wires orientation only into
the sliced repair path: the export-3MF route applies no repair
transform today, and multi-component renumbering (whole-shell reversal
in `resolve_shells`, `MeshRepair.cpp:898-972`) is not yet reproduced.

## Included behavior (sliced routes only)

Wired through `project/domain/repair.rs` (`repair_geometry`) via the
sliced-route entry point shared with the planar hole fill
(`exact_cleanup_indexed_sliced` / `exact_cleanup_sliced`):
exact cleanup runs first; only when it refuses with the closed-shell
reason is orientation attempted, on the cleaned faces. `exact_cleanup`
itself is untouched, so the STL export route
(`project/export_stl.rs:311`, direct call) and the export-3MF route
keep their current behavior exactly.

Orientation admission, all on the cleaned faces (exact weld by lowest
original index, degenerate faces dropped, same-parity duplicates
dropped — the existing `cleaned_faces` semantics):

- any number of vertex-connected components over the cleaned faces;
  each component is oriented by its own parity part and area vote
  below, and the per-component classification checks further down
  decide admission (multi-part volumes no longer keep the refusal
  outright);
- closed soup: no boundary edge (every undirected edge is used at
  least twice). Edges used more than twice are cut edges
  (`MeshRepair.cpp:505-514`): they get no twin, and the fan-splitting
  steps below separate pinched fans around them by duplicating
  vertices into the grown vertex array. Boundary edges keep today's
  refusal in this slice.
- the parity assignment (`orient_soup` steps below) records conflict
  corners instead of failing on them (`MeshRepair.cpp:545-546`);
  conflicts become cut edges for validation (for a two-use soup with
  no cut edges a conflict still refuses through validation), and the
  CGAL fallback is not ported in this slice;
- no part's area vote is zero (a tie would make the kept orientation
  seed-dependent; refuse instead);
- after swapping and fan splitting, every resulting shell is
  closed and unpinched (`closed_shell` accepts it; pinched vertices
  upstream's fan splitting would duplicate are separated by the
  duplication instead);
- every resulting shell, one or several, then takes the upstream
  classification (`resolve_shells`, `MeshRepair.cpp:946-971`) applied,
  not refused. Each shell independently passes the per-shell checks
  (closed and unpinched, enclosing volume under the absolute-volume
  flat test of `MeshRepair.cpp:1120`, self-intersection bail
  allowance); a single resulting shell has no enclosing shell and
  no crossing partner, so its target sign is positive and it is
  reversed exactly when the area vote left it at negative sign:
  crossing components are solids kept at positive sign, other
  components must separate zero from nonzero winding, components
  classified empty are removed and components whose target sign
  differs from their oriented sign are reversed whole. Removed
  components drop their faces and provenance groups with them;
  reversed or kept faces keep their cleaned-face provenance. A
  component whose winding sample lands on a surface keeps today's
  refusal, matching the multi-shell classification check. Export
  order follows upstream: components already closed and consistent
  in the cleaned soup come first (`take_closed_shells`,
  `MeshRepair.cpp:340-366`), repaired components follow in component
  order; a component the classification reverses exports without the
  closing-halfedge rotation, kept components with it.
- an unmodified volume keeps its original faces exactly: when every
  component is already closed and consistent over the original
  indices (the `take_closed_shells` part criteria,
  `MeshRepair.cpp:340-366`), orientation flips nothing, and the
  classification removes and reverses nothing, upstream writes no
  rebuilt mesh: taking every shell empties the remaining soup
  (`MeshRepair.cpp:1082`), removed/reversed/self-intersection counts
  re-mark modification only when nonzero (`MeshRepair.cpp:1144`), and
  the rebuilt mesh is assigned only when modified
  (`MeshRepair.cpp:1165`, `MeshRepair.cpp:1210`). The sliced route
  likewise assigns no faces in that case (no rotation, no reorder).
  When the volume is modified, every rebuilt face passes through
  `Euler::add_face`, which sets the face halfedge to the last edge
  (`CGAL/boost/graph/Euler_operations.h:843`) — the rotation rule
  above. The unmodified predicate is only reached after the
  per-shell checks in classification, which refuse the
  self-intersecting shells upstream would remesh (and thereby mark
  modified, `MeshRepair.cpp:1144`); non-finite vertices refuse in
  `repair_geometry` before cleanup, so upstream's dropped-triangle
  modification (`MeshRepair.cpp:1158`) cannot arise here.

Ported steps, named after the upstream function so a later combined
"orient before hole fill" slice can reuse them (`repair/orient.rs`):

1. `sorted_edge_uses`: for each face corner in order, the undirected
   edge `(min, max)` with its corner index; sorted by
   `(a, b, corner)` (`MeshRepair.cpp:172-184`). The corner tiebreak
   makes the order total and deterministic.
2. `twin`: edges used exactly twice pair their corners; edges used
   more than twice are recorded as cut-edge groups and keep no twin
   (`MeshRepair.cpp:505-514`).
3. `assign_parity`: seeds in ascending face order get flip 0; a LIFO
   stack walks twins, requiring `flip[g] = flip[f]` when the two faces
   traverse their shared edge in opposite directions and
   `flip[g] != flip[f]` when they traverse it in the same direction
   (`MeshRepair.cpp:521-550`); disagreement with an assigned face marks
   a conflict.
4. `majority_vote`: per part, sum `+area` for flip 0 faces and `-area`
   for flip 1 faces, `area = sqrt(squared_area)` in f64
   (`MeshRepair.cpp:527-532`); the part is kept when the vote is
   positive, reversed when negative, refused when zero.
5. `apply_flips`: in ascending face order, swap corners `[1]` and `[2]`
   of every face whose flip disagrees with the part vote
   (`MeshRepair.cpp:551-558`).
6. `fan_split`: corners keep their post-flip vertex; fans are the
   union-find classes joining corners across non-conflict twins
   (`MeshRepair.cpp:560-570`); the first fan touching a vertex keeps
   it, later fans receive appended copies in corner order
   (`MeshRepair.cpp:571-585`), and output faces take their fan's
   vertex per corner. Cut groups (edges used more than twice, plus
   conflicted twin pairs) are then validated on the copied endpoints
   (`MeshRepair.cpp:586-600`): a group whose copies still share an
   edge in the same direction (or in the recorded three-copy pattern)
   refuses, keeping today's closed-shell error instead of upstream's
   CGAL fallback (`MeshRepair.cpp:1051-1055`).

The result then flows through the classification checks (flat-shell
refusal under the absolute-volume test, overly self-intersecting
refusal, weld detection with the export rotation of the classification
path — reversed shells without the closing-halfedge rotation, kept
shells with it — and the domain provenance paint
remap: a flip swaps two corners of one face and the rotation is
cyclic, so each output face keeps its cleaned-face provenance group
and facet paint transplants exactly as upstream's saved-painting
restore does; only split or conflicting provenance groups refuse).

## Deferred

- The CGAL `orient_polygon_soup` fallback (`MeshRepair.cpp:255-263`,
  `:1051-1057`): inputs whose cut validation fails keep today's
  refusal.
- Boundary soups needing fan splitting before hole filling
  (boundary-plus-inconsistent and boundary non-manifold inputs):
  pinched fans at the boundary stay refused until the combined
  orient-then-fill slice (upstream rejoins them at
  `MeshRepair.cpp:1064` before `fill_holes` at `:1065`).
- Export routes: STL export keeps refusing (shared `exact_cleanup`
  untouched); export-3MF keeps applying no transform (existing spec).
- Boundary-plus-inconsistent soups (16 files): orientation runs before
  hole filling in a later combined slice, reusing this module.

## Witnesses

Parity tests `cli_repair_winding_*` (child module
`cli_repair_sliced/winding.rs`) slice Native-resaved meshes with
`--repair --slice 1` and compare exit, streams, inventory and G-code
against Native in both lanes: the tracked subdivided-cube and
inner-only representatives whose undirected geometry is closed but
inconsistently wound, plus a synthetic cube with a flipped face patch.
Multi-part witnesses (`cli_repair_winding_multipart_*`) cover tracked
two-component inputs from distinct project configurations and
synthetic meshes of two and three disjoint boxes of different sizes
with flipped patches on some shells only, so each part's area majority
must be decided independently. The skirt-flush touching-stack input
witnesses the unmodified-volume rule: every component is already
closed and consistent, so Native slices the original faces; it fails
at the base commit with rotated taken shells (G-code differs) and
passes once the unmodified case assigns no faces. The earlier
witnesses fail at their base commits with the closed-shell refusal
on the Ares side. Fan-split witnesses (`cli_repair_winding_fansplit_*`)
cover tracked closed non-manifold inputs whose pinched fans Native
separates by vertex duplication (volumes unchanged in undirected
faces, plus a coincident-duplicate case the classification drops);
they fail at the base commit with the closed-shell refusal.
