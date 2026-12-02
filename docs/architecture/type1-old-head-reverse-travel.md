# Time the Type1 reverse travel on the old head

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`)
loads the per-filament ramming travel time in
`src/libslic3r/GCode/WipeTower.cpp:2180–2182`. `is_need_reverse_travel`
(`3339–3344`) tests both the time and the filament change length for the
applicable change kind. `calc_block_infill_gap` uses that condition
(`4703–4710`) to plan the category's infill spacing.

After old-head ramming, the active branch in `WipeTower.cpp:3763–3797`
travels forward by half of the row pitch, then traverses the ramming box
in reverse. It uses the planned row count after the solid-row adjustment
(`3695–3707`), scales the doubled ramming feed if the available run cannot
fill the configured duration, and truncates the final traverse when it
reaches the requested distance. With no reverse travel, the ordinary
wipe path remains available.

Use the same cross-head configuration predicate in `type1/plan.rs` and
`type1/nozzle_change.rs` under
`crates/ares-core/src/project_slice/gcode_emit/wipe_tower/`. Replace the
TPU name check, the half count of emitted rows, and the fixed starting
offset in the Ares reverse branch. Leave same-head ramming admission,
new-head wipe, ramming extrusion, head mapping, and time export alone.

Compare the full Native, public API, and CLI G-code for the defined H2C
right-TPU synthetic input, with the stock cross-head travel time and with
only that filament's cross-head travel time changed from `20` to `0`.
Both inputs keep the tower and the same head assignments. Verify the
presence or absence of old-head reverse motion between the last ramming
extrusion and the nozzle change end. Use the existing ordered comparison
in both official and seeded modes.
