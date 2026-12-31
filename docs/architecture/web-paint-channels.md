# Web plater: typed paint channels, 32 colour states and painted multi-part cuts

## Problem

The engine already stores, slices and saves four facet-painting channels
(`paint_supports`, `paint_seam`, `paint_color`, `paint_fuzzy_skin`), but the
web plater's painting API, session edits, scene metadata and snapshots know
only Color Painting. Color states are also capped at 16 while the original
2.5.0 source defines `EnforcerBlockerType::ExtruderMax = 32`, so a painted
project with more than 16 filaments cannot paint state 17..32. Filament-slot
edits also remap every recorded paint edit as if it were a filament state, and
multi-volume/multi-instance cuts refuse painted objects even though the
original's default `keep_painting = false` drops the paint and cuts.

This slice establishes the channel foundation for TODO 666; it enables no new
toolbar tool.

## Upstream boundary

OrcaSlicer 2.5.5 (`3c88cf76`, the window source used for this slice; the
painter base and TriangleSelector are the same as 2.5.0
`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`):

- `src/slic3r/GUI/Gizmos/GLGizmoPainterBase.{hpp,cpp}`: one painter base for
  all four channels; per-channel annotations are `ModelVolume::supported_facets`,
  `seam_facets`, `mmu_segmentation_facets`, `fuzzy_skin_facets`
  (`Model.hpp:1153-1156`).
- `src/slic3r/GUI/Gizmos/GLGizmoMmuSegmentation.{hpp,cpp}`:
  `EXTRUDERS_LIMIT = EnforcerBlockerType::ExtruderMax` (32,
  `GLGizmoMmuSegmentation.hpp:90-94`; `TriangleSelector.hpp:24-60`);
  the Filaments row and remap popup list `min(ExtruderMax, filaments)`
  (`:440-466`, `:1006-1096`); opening notifies when
  `filaments_cnt() > EXTRUDERS_LIMIT` with
  `Filament count exceeds the maximum number that painting tool supports. Only the first 32 filaments will be available in painting tool.`
  (`:53-70`). `6adcdcb1` makes the open gizmo follow filament/mixed-slot
  list changes: the selected filament is kept when still in range and reset to
  the first when the list shrinks below it; color and gradient-ramp changes
  refresh the selector colors. `91ae6023` keeps realistic view on while
  painting seams, supports and fuzzy skin.
- `src/libslic3r/TriangleSelector.{hpp,cpp}`: states 1..32 encoded by the
  extended nibble (`:1717-1800`), and `deserialize(..., max_ebt)` resets states
  above the channel's maximum to `NONE` (`:1813-1950`); support/seam use
  `max_ebt = BLOCKER` (2), fuzzy uses `FUZZY_SKIN` (1), color uses the
  filament-limited state.
- `src/libslic3r/CutUtils.cpp:347-358`, `Model.cpp:2147-2205`: the default
  GUI preference `keep_painting` is false; `perform_with_plane` resets all
  four facet annotations on every volume before cutting, so multi-volume and
  multi-instance cuts succeed and their result carries no paint.
- `src/slic3r/GUI/Gizmos/GLGizmoPainterBase.cpp:1026-1036`,
  `GLGizmoMmuSegmentation.cpp:699-721`: edits update the channel's annotation,
  take a snapshot, and (for color) refresh used filaments.

## Destination

- **Core** (`crates/ares-core`):
  - New UI-free `PaintChannel { Color, Support, Seam, Fuzzy }` with serde
    names `color`, `support`, `seam`, `fuzzy`; `max_state()` is 32 for Color,
    2 for Support/Seam, 1 for Fuzzy; `FromStr` parses the same names.
  - `ProjectMesh`/`ProjectVolume` channel accessors: annotation reference,
    `is_painted(channel)`, `paint_timestamp(channel)`, `clear_painted_facets()`.
    `ProjectObject::is_painted(channel)` generalizes the existing per-object
    predicates; Color keeps its filament-count condition where the slicer
    already uses it.
  - `PlaterSession::paint_facets`, `erase_paint`, `painted_facets` and the
    internal `Project::paint_facets`/`erase_paint` take a `PaintChannel`.
    Existing Triangle/Fill behavior is unchanged; state validation uses
    `channel.max_state()` (Color now reaches 32). `PaintedFacets.counts` has
    one entry per state `0..=max_state`.
  - `FacetSelector::deserialize_limited(mesh, annotation, max_state)` used by
    painting/rendering clamps states above the channel maximum to NONE, as
    upstream `deserialize(..., max_ebt)` does. Existing slicing reads stay
    unchanged.
  - `PaintEdits` keys include the channel: `(object_id, volume_id, channel)`.
    Replaying edits writes each channel's own annotation; filament remap and
    filament-slot edits (`physical_slots.rs`) mutate only `PaintChannel::Color`
    entries, leaving Support/Seam/Fuzzy states untouched.
  - Painted multi-volume/multi-instance cuts no longer refuse; `cut_multi`
    drops all four facet annotations from modifier copies (cut solid meshes
    are fresh `ProjectMesh` values with no paint), matching the default
    `keep_painting = false` path.
- **WASM / package** (`crates/ares-wasm`, `web/packages/ares-wasm-js`):
  - `paintFacets(object, volume, channel, press)`,
    `erasePaint(object, channel)`, `paintedFacets(object, volume, channel)`;
    channel strings are parsed to `PaintChannel`.
  - Scene and layout volume metadata exposes `paintTimestamps` for all four
    channels; object metadata exposes `painted` booleans for all four
    channels (replacing `paintTimestamp`/`mmPainted`).
  - TypeScript types and worker protocol carry the typed channel; no painting
    rule lives in TypeScript.
- **Web** (`web/app`):
  - Color Painting remains the only enabled tool in this slice. The panel
    lists at most `EXTRUDERS_LIMIT = 32` filaments (row, remap list and "To:"
    targets) and shows the opening notice when the project has more than 32
    filaments. `PAINT_STATES` covers states 0..=32 (33 palette entries). The
    open panel is driven by the live filament/mixed-slot list from the scene:
    added/removed/edited slots refresh the swatches, and a selected filament
    that disappears resets the brush to filament 1 while an in-range selection
    is kept (`6adcdcb1`).
  - `PaintedVolumes`, `useColorPainting`, `models.ts`, `plates.ts`, probes and
    tests use the typed `paintTimestamps`/`painted` fields and colour channel.

## Included

- Typed channel API through core, WASM, package and the existing web Color
  Painting brush; save, reload/replay and undo/redo preserve all four channels.
- Color state ceiling 32 in core and the 33-state viewport palette; filament
  row/remap limited to 32 with the opening notice above 32.
- Filament remap and slot edits touch only Color painting; Support/Seam/Fuzzy
  annotations are preserved verbatim across slot changes.
- Painted multi-volume/multi-instance cuts succeed and drop paint like Native's
  default setting.

## Deferred

- Brush engine, Circle/Sphere cursors, smart fill, overhang filter and Support
  Painting panel (`b1`), Gap Fill (`b2`), Seam (`c`), Fuzzy (`d`), and remaining
  Color tools/Height Range/section view/hover preview (`e`).
- Auto support preview (not planned).
- Keep-painting preference (not planned).
- Clipping-plane parameters (added once section view is in scope).

## Verification

Failing first (red), then green:

1. Core/native: a painted project with 18 filaments paints a triangle with
   state 17, saves (`paint_color="EC"`), reports 33 state counts, and slices
   matching Native through the saved-project route.
2. Core: painting Color/Support/Seam/Fuzzy in a session records four channel
   edits, replays them into the saved project, survives snapshot restore, and a
   filament-slot delete (and filament remap) changes only Color paint states.
3. Core/native: painted multi-instance prism and painted multi-volume modifier
   cuts succeed, drop all `paint_*` attributes and slice like Native.
4. Browser e2e: adding filaments to >16, painting with filament 17, saving and
   slicing matches Native; >32 filaments shows the 32-filament notice and only
   32 filament buttons; an open panel follows filament list add/remove and
   clamps an out-of-range selected filament to 1. Existing Color Painting
   brush/remap tests stay green.

## Failure modes

1. State 17 rejected or encoded with the old 16 ceiling.
2. A painted multi-volume cut still returning the refusal error.
3. Slot edit/remap shifting support/seam/fuzzy states as filament numbers.
4. Replay overwriting only `mmu_segmentation_facets`, losing a channel edit on
   save/slice or undo.
5. Scene/layout still exposing only color timestamps/painted flags, leaving
   stale viewport or panel state.
6. Panel listing all >32 filaments or omitting the opening notice.
