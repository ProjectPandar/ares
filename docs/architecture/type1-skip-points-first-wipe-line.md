# Type1 skip-point wall openings and first wipe line

Port two Type1 behaviors enabled by `prime_tower_skip_points` from OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`). Upstream references below are to `src/libslic3r/GCode/WipeTower.cpp`; Ares paths are relative to `crates/ares-core/src/project_slice/gcode_emit/wipe_tower/type1/`.

## Contact wall openings

`WipeTower` stores the setting as `m_use_gap_wall` (`:2001`). When enabled, it prepares all layer skip points in ascending layer order after depth planning (`:3405–3411,4861–4863`). After computing a tool-change entry point, it appends that point to the current layer (`:3444–3457`). With interface features enabled, a change into a `Contact` block also appends that point to the current layer and each of the preceding three available layers (`:3459–3466`). Preserve the upstream append order, including the current-layer append in both steps.

With interface features enabled, the same pass adds openings for `Contact` finish rasters when usable depth remains and the block cursor is still at its start (`:3468–3474`). Compute the entry side and raster Y from the layer index and the finish depth rounded to the perimeter pitch (`:3475–3487`). Append to the current layer, then to the current layer and up to three preceding layers (`:3488–3493`). These are stored tower-local coordinates; do not recalculate their direction for the receiving layer.

The wall writer supplies the receiving layer's points to `construct_gap_for_skip_points` before emitting its extrusion paths (`:5375–5382`). Ares `wall_gaps.rs:5–50` only collects tool-change points for the layer currently being emitted (`generate.rs:142`), so it cannot see the two sources of `Contact` openings above. Prepare per-layer points before emission and pass them to the existing splitter in `support_wall.rs:28–38`. Keep the skip-point-disabled wall path and existing wall shape and splitter.

## First wipe line of a solid tool change

`toolchange_wipe_new` enters the gap-wall branch when `i == 0 && m_use_gap_wall` (`:4356`). Line ironing is normally enabled, but `!m_contact_ironing && solid_tool_toolchange` clears both line and flat ironing (`:4256–4261`); `m_contact_ironing` defaults to `false` (`src/libslic3r/GCode/WipeTower.hpp:597`). Both directions test `should_line_ironing` before their short extrusion, retract, reverse travel, optional flat ironing and unretract (`:4357–4372,4375–4390`). Without line ironing the first line goes directly to the selected endpoint; the endpoint overlap constant is zero (`:44,4373–4374,4391–4399`).

Ares `wipe.rs:110–112,146–154` gates only the optional flat ironing, not the call to `entry`. Align the call with upstream: on the first gap-wall wipe line, run the line-ironing detour only for a non-solid tool change. Keep the non-solid detour, the endpoint extrusion, and subsequent wipe lines unchanged.

## Whole-stream parity

Use the skip-point-enabled `tests/parity/bbl-type1-tower/support-caps-equal-temp-skip-points.3mf`, derived from the original equal-temperature project by changing only `prime_tower_skip_points` to `1`. The two Native modes reproduce the same two observations:

- The first executable mismatch is at raw G-code line 1613, inside the Z0.2 support wall, before any `CP_TOOLCHANGE_WIPE` marker. Native extrudes to `X42.632 Y219.547`, retracts and travels to `X44.400 Y221.315` across a wall opening. Ares instead keeps extruding to `X43.016 Y219.931` and continues around the corner.
- At `CP_TOOLCHANGE_WIPE CT1 FL0`, Native extrudes directly to `X17.516 Y234.681`. Ares first extrudes to `X49.516 Y234.681` and emits the retract, reverse travel and unretract before reaching the full endpoint. The earlier `CT0` wipe entries retain the detour in both implementations.

Compare the entire Native, Ares API and Ares CLI streams in both modes, with the original `support-caps-equal-temp.3mf` and `support-short.3mf` as controls. Keep the same comparator for all three projects. Other wall geometry, Type2, preset refresh and the separately specified same-extruder return routing are outside this slice.
