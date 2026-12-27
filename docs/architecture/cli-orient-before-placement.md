# CLI orientation runs before placement for every input kind

## Decision

Native runs `orientation::orient(o)` immediately after the ordered transform
loop and before arrangement/placement (`OrcaSlicer.cpp:5270-5288`). Its
orientation candidate mesh therefore uses the pre-placement instance
transform. For tiny meshes, placing first changes floating-point facet areas
enough to reorder equal-area orientation candidates in the diagnostic table.

Ares applied orientation before placement only for `ImportedStl` and
`ImportedObj`; `ProjectInput::Model` and saved/plain inputs oriented after
`load_and_place_with_preparation` had already placed the model, changing the
candidate order for the scaled open cube witness.

## Ares boundary

In `project_slice/profile_entry.rs::load_profile_slice`, orient whenever
`project.orient` is set inside `load_and_place_with_preparation` (before its
placement branch), for every input kind, and remove the later post-placement
orientation call.

## Verification

Parity tests compare Native and Ares stdout/stderr and files for
`--orient 1 --slice 0` on the scaled open-cube witness (whose first candidate
order is sensitive to placement rounding) and for `--orient 1 --info`.
