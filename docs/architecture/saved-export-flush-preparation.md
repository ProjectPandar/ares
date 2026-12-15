# Flush preparation for saved unsliced 3MF export

When the CLI exports a saved FFF project, the number of nozzles alone
does not prevent export. The output includes the palette, flush matrix
and multipliers after CLI preparation. The preset-only STL writer still
requires one nozzle. Both paths retain their existing FFF requirement.

## Preparation order

OrcaSlicer records the original nozzle count and volume types while
loading the project (`OrcaSlicer.cpp:1824-1836`). It gets the new count
from the composed config and the new volume types from the command line,
defaulting to Standard per nozzle (`:3336-3341` and `:3415-3441`).
Keep the preparation context returned by `Project::from_3mf_with_profiles`
so the comparison still uses the original settings after preset selection.

At `:3849-3866` the CLI fills a short palette with white. Palette growth,
a supplied colour override, an absent matrix, a change in nozzle count or
a change in the volume type vector triggers recalculation. A palette that
already grew during load keeps its growth flag through composition.

Use the same flush preparation as slicing. It checks support slots, sizes
the matrix to one square per nozzle and extends multipliers with one
(`:3925-3949`). It then computes transitions for each nozzle (`:3951-4020`).
Write the resulting values back before `normalize_fdm` (`:4226`) and the
final JSON serialization (`bbs_3mf.cpp:8199-8205`). Preserve the stored
matrix when no trigger fires. Existing handling of malformed nozzle type
vectors stays unchanged. Cases that depend on an out-of-bounds upstream
read at `:3974-3977` are excluded.

## Verification

Run live Native and Ares on identical inputs in both parity lanes.

- Generate a two-filament project with Native. Replace its palette with
  one green entry while keeping the stored matrix. Check the entire
  archive, including the padded palette and recalculated matrix.
- Compare the entire `independent-heads-standard` archive with its missing
  matrix and short multiplier vector.
- Compare the complete project settings for `h2c-mixed-flow` (changed
  volume types), `h2c-0.6-two-heads` (unchanged matrix), and
  `ksr_fdmtest_v4.project` (missing preset columns). Plate mapping metadata
  is independent of flush preparation.
- Keep the colourless export and single-nozzle saved export cases passing.
