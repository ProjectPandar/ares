# Count photo-head use independently on each layer

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`src/libslic3r/GCode/ToolOrdering.cpp:1286–1311`, chooses the most-used
extruder by counting the scheduled layers on which it appears. For each
layer, resolve its filament IDs through `filament_map` and count each mapped
extruder once, even if several filaments on that layer map to it. Start with
an empty presence set on every layer (`:1291–1302`). The highest extruder
index wins a true tie (`:1305–1311`).

`src/libslic3r/GCode.cpp:4793–4798,5175–5184` passes the winner to the layer
emitter. With traditional timelapse, two nozzles, and farthest-point mode
off, the emitter can take the snapshot before leaving that head. The tower
and no-tower paths use the same winner (`:7510–7531,7542–7560`); otherwise
the existing layer-end fallback applies (`:8208–8227`).

In Ares, `crates/ares-core/src/project_slice/gcode_emit/tool_ordering.rs`
reuses a scratch vector to collect a layer's mapped extruders. Do not carry
its contents into the next layer. Preserve the schedule, filament mapping,
per-layer deduplication, tie-break, and all consumers of the winner. Do not
change the snapshot insertion predicates, retracts, tower generation or
geometry, or progress estimation.

## Public behavior

With the J1 two slabs assigned to separate nozzles, both heads print at
Z0.20, and only head 0 prints at Z0.36. The votes are `(2,1)`, so the first
layer snapshot runs on T0 before the T0→T1 change, with or without the Type2
tower. Its marker is emitted with no position-picker placeholders. An
empty template retains existing output; if only head 1 prints on the second
layer, or both heads print only on the first layer, both slicers select T1.
Compare the complete ordered Native, public API, and CLI G-code, normalizing
only the generator banner.
