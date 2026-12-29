# Build-plate-only support trims normal support enforcers

## Upstream behavior

In v2.5.5 normal support enforcers obey `support_on_build_plate_only` like
automatic overhangs: `detect_contacts` subtracts the already-printed
`buildplate_covered` mask from `enforcer_polygons`
(`SupportMaterial.cpp:1742-1755`), and `fill_contact_layer` no longer projects
enforcers separately through the old `all_polygons` trim path
(`SupportMaterial.cpp:1998-2046`, `:1679-1692`, `:1432-1435`). Enforcer
contacts are projected only when support may rest on the model
(`SupportMaterial.cpp:2766-2770`).

## Ares correction

`SlicesMarginCache` drops `all_polygons`; `detect_contacts` trims enforcer
polygons by `buildplate_covered` and uses the single trimming polygon list;
`fill_grid_contact_layer` drops the separate enforcer projection block; and
bottom projection skips collecting enforcer polygons when build-plate-only is
active.

## Witness

`tests/parity/support-enforcer-buildplate-only/witness.3mf`: a 40 mm cap
over a base and stem with a support enforcer cube above the base,
`support_type=normal(manual)` and `support_on_build_plate_only=1`. Official
2.5.0 emits 22 support moves; 2.5.5 emits none.
