# Bridge in another filament anchored on neighbours

## Upstream behavior

v2.5.5 moves a strip of the regions supported next to a bridge of another
region to the bridge so it anchors on them (`Layer.cpp:213-246`), includes
other regions' supported slices as bridge anchors when detecting the bridge
direction (`LayerRegion.cpp:579-590`, `detect_bridge_directions`), and clips
the walls generated along neighbours' overhangs and over the strips handed
over (`Layer.cpp:298-398, 429-523`). The anchors are repaired before walls and
again before the fill pass (`PrintObject.cpp:517-535, 544-557, 653-656`).

## Ares correction

- `perimeters/anchor_bridges.rs`: runs on the untyped region slices before
  the perimeter context is built, moving neighbour strips and closing narrow
  gaps as in `Layer::anchor_bridges_in_neighbours`.
- `perimeters/anchor_bridges.rs`: runs top-layer anchors in parallel, uses
  the original `float` widths and scaled epsilon, and treats a layer with no
  upper slices as entirely top with no anchors (`Layer.cpp:207-380`).
- `groups/overhangs.rs`: computes `neighbours_along_overhangs` in parallel
  with the original integer width arithmetic and `ExPolygon` clipper
  variants; a strip that consumes a thin rim leaves its region empty
  instead of panicking in `perimeters/context.rs`.
- `groups/clip.rs`: keeps the `1e-4` mm epsilon in double precision, keeps a
  clipped run with several pieces as one `ExtrusionMultiPath` (new
  `GapFillEntity::MultiPath`), preserves `inset_idx` on clipped paths, and
  removes the clipped wall areas per record in parallel.
- `external_surfaces`: only regions with a bottom bridge contribute other
  regions' supported slices, indexed by region and layer and computed in
  parallel.

## Witness

`tests/parity/bridge-neighbour-anchor/witness.3mf`: two 10x20x6 pillars in
filament 1 bridged at z=5..6 by a 10x20 deck in filament 2. Official 2.5.0
emits 64 inner/64 outer wall markers and 1 overhang-wall marker; 2.5.5 emits
67/67 and 4. Ares after the port matches 2.5.5's move coordinates and
extrusion-type sequence.

`tests/parity/bridge-anchor-rim-inside/witness.3mf`: a 0.3 mm rim inside
the pillars is consumed completely by the anchor strip. `tests/parity/
bridge-anchor-empty-above/witness.3mf`: the roof is separated by empty layers
and the upper slices are empty. `tests/parity/bridge-anchor-ring-gap/witness.3mf`:
the hanging ring half leaves a narrow gap fill that must keep one multi-path
entity and the original integer overhang width.
