# Type1 nozzle-change depth after layer spacing

The Type1 planner in OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) scales the reserved nozzle-change depth along with the total required depth. Generation consumes both stored values in tower coordinates. On a tall rectangular tower, Ares applies the spacing factor again when consuming the nozzle-change depth. The resulting incoming block cursor can leave enough apparent space for an extra finish rectangle or grid.

## Depth calculation and consumers

All upstream references below are to `src/libslic3r/GCode/WipeTower.cpp` at the pinned revision. Ares paths are relative to `crates/ares-core/src/project_slice/gcode_emit/wipe_tower/type1/` on `20c74c95a`.

| Ares use | Upstream | Required behavior |
| --- | --- | --- |
| `plan.rs:157–165,188–195` initial reservation and replanning | 3107–3133, 3181–3194, 4763–4769, 4785–4795 | Compute the unscaled reservation from nozzle row count and gap. Add it to the incoming wipe depth to form the total. |
| `plan.rs:205–208,253–266` category depth inputs | 4703–4714 | Accumulate the unscaled reservation for the outgoing category and the remaining wipe depth for the incoming category. |
| `blocks.rs:23–24` category block budgets | 4563–4584 | Assign the unscaled reservation and wipe remainder to their respective category budgets before applying spacing to the plan. |
| `plan.rs:365–392` spacing pass | 4830–4857 | On layer zero, space both depths and derive the solid row lengths while leaving the layer spacing at one. On later layers, scale both stored depths once and retain the spacing for row pitch. |
| `tool_change.rs:27–29,45–50,103–105` incoming wipe | 3516–3533, 3603–3604 | Use total depth minus the stored nozzle-change depth for both the wipe box and the cursor advance. |
| `nozzle_change.rs:24,70–85,138–140` ramming | 3638–3644, 3673–3677, 3753–3755 | Use the stored reservation for the cleaning box and for the outgoing block advance when planned ramming rows are positive. |
| `wall_gaps.rs:12–17,26–41,53–57` skip-point simulation | 3419–3441, 3444–3457 | Add the stored nozzle-change depth to the outgoing category cursor and advance the incoming cursor by the stored wipe remainder. Keep layer spacing in the row-pitch term. |

The active `generate_new` loop calls `tool_change_new` at line 5042. The older nozzle-depth readers at 2301–2310, 2429, 2464–2466 and 3235 belong to the legacy generation path. In the active skip-point simulation, line 3425 independently gates the nozzle advance at the last printable layer. Lines 3459–3495 handle Contact skip-point placement and propagation. The depth calculation in this slice is the arithmetic shared by these readers.

## Public parity cases

Freeze four projects derived from `tests/parity/type1-cross-head-ramming-rate/h2c-control.3mf`. Use stock H2C 0.6 printer and Bambu PLA Basic filament presets, the saved manual cross-head mapping and a 60 mm rectangular Type1 tower. Scale both 10 mm synthetic cubes only along Z. Use separate 40 mm and 80 mm cases with their saved positive change lengths, a 10 mm control and an 80 mm control with both change-length vectors set to zero. All cases set `prime_tower_skip_points=0` and use the initialized approach in `GCode.cpp:1226,1513–1518`.

Check the Native stream for the expected ramming and for the departure from the incoming purge at Z0.6 in both taller positive-depth cases. Compare the complete Native, API and CLI streams with the common live parity comparison. On the committed tests-only tree, expect two passing controls and two G-code mismatches in each Native lane. In the measured streams the 40 mm case first differs at normalized byte 77 and the 80 mm case at byte 76, both in the model-time header. Their first motion differences follow the Z0.6 purge. Native goes to Y229.761 and Y236.108, respectively. The Ares stream goes to Y230.511 and Y236.858 before emitting extra interior paths. After the correction, all four cases must match in both lanes.
