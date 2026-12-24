# B2: pre-slice tower fit with direct geometry arrangement disabled

Upstream: `OrcaSlicer.cpp:6480-6512` (`estimate_wipe_tower_polygon` at `:6497`), `PartPlate.cpp:3974-4155` (`get_extruders`/footprint/polygon), `Print.cpp:1587-1741` printable-area tower refusal called at `:2259` before bed checks `:2779-2806`.

Measured on S186 (`--arrange 0`, direct STL): Native's fit calls `estimate_wipe_tower_polygon`, whose plate has no contained instance (`PartPlate::get_extruders` skips it), so the footprint is empty (`wp_brim_width 0`, width=depth=0) and the stored position stays `{15, 220}`; validation then rejects the tower outside the printable area (rc 192). Ares fitted with footprint width=depth=20.503, brim=3 and moved the stored position to `{15, 181.497}`, then sliced successfully. The difference is the fit footprint/position: Native applies the fit only when direct geometry has been placed onto the plate (not with `Placement::None`/`--arrange 0`), while saved projects keep the fit.

Included: `fit_tower` follows the placement mode on direct geometry; `validate_applied_project` runs the existing tower printable check at the upstream clearance position before bed compatibility. Deferred: the Type1 rib footprint difference recorded in `slice-wipe-tower-fit-spec.md` remains unchanged unless a B2 row needs it.
