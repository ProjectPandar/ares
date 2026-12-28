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
- `groups/overhangs.rs`: computes `neighbours_along_overhangs` per compatible
  group together with the raw-slice difference strips; `groups.rs` adds those
  clipped surfaces to the merged group surfaces.
- `external_surfaces`: other regions' supported slices on the layer anchor
  the bridge direction (`other_regions_anchors`).
- `groups/clip.rs`: removes perimeter and thin-fill runs over the clipped
  wall areas, using the per-segment outside clipping of `runs_outside`;
  `groups/redistribute.rs` clears and redistributes fill surfaces for every
  general-path group, including clipped single-region groups.

## Witness

`tests/parity/bridge-neighbour-anchor/witness.3mf`: two 10x20x6 pillars in
filament 1 bridged at z=5..6 by a 10x20 deck in filament 2. Official 2.5.0
emits 64 inner/64 outer wall markers and 1 overhang-wall marker; 2.5.5 emits
67/67 and 4. Ares after the port matches 2.5.5's move coordinates and
extrusion-type sequence.
