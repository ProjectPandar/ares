# Command-line repair as an ordered transform

## Boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) parses every
`CLITransformConfigDef` key into one ordered `m_transforms` vector
(`src/OrcaSlicer.cpp:8216-8227`; `src/libslic3r/PrintConfig.cpp:12896-13044`).
`CLI::run` walks that vector once (`OrcaSlicer.cpp:4909-5265`). The `repair`
entry (`:5246-5260`) repairs every `ModelVolume` of every model in place at its
argv position, using `MeshRepair.cpp::repair_its` through
`ModelVolume::repair` (`Model.cpp:3029-3048`), and invalidates object bounds.
It therefore shares ordering with `convert_unit` (`:4961-4972`), `orient`
(`:4973-5003`), `rotate*` (`:5069-5083`), `ground_*` (`:5084-5141`), `scale`
(`:5142-5152`), and `assemble` (`:4911-4936`).

Ares previously kept `repair` as a route option and applied it at a fixed point
in each route, after ordered transforms or even before them. On a metre-sized
mesh whose hole is filled by repair, `--repair --convert-unit --info` and
`--convert-unit --repair --info` differ in Native in the final float volume
(and in volume ids before export), while Ares always used its route's fixed
position.

## Destination

`CliSavedProjectTransform` gains `Repair`. `SavedTransformArgs::resolve_order`
inserts it at `matches.index_of("repair")` when `--repair` is enabled, in the
same ordered list as the other transforms. `apply_cli_transform` handles it on
`Project` (`repair_volumes`) and `ImportedStl` (`repair_volume`); multi-input
model transforms are applied to the loaded `Project` through the existing
ordered route. Each route applies that one list and drops its separate
`repair` option field, so repair happens once, at its command-line position,
before every action. The CLI flag remains only for action admission and parser
occurrence recording.

## Verification

Compare both Native lanes and Ares on the audit matrix's repair pairs, including
`--repair --convert-unit --info` and `--convert-unit --repair --info` on the
hole STL in metres, `--repair --assemble --export-3mf` on the hole STL, and the
saved-project broken-mesh cases across `--info`, `--export-stl`,
`--export-3mf`, and `--slice 0`. Existing repair and transform-order tests stay
covered.
