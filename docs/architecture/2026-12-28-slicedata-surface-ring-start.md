# Slicedata surface ring start rotation

## Cause

`wall-generator-arachne/x1c-wall-generator-arachne.3mf` layer 54 region 0
` slices[19]` is a four-point `BottomBridge` surface produced by
`prepare_infill/surface_type_detection/stage.rs::classify_with_fill`: the
current slice is differenced against the lower layer with the safety offset
and then morphologically opened (`geometry.rs::safety_difference` and
`geometry.rs::opening`, mirroring `PrintObject.cpp:2039-2046`). Native and
Ares produce the same four vertices in the same orientation, but Ares starts
the ring at the next vertex:

Native: `(-10424793,-10341077) -> (-10522949,-10239708) -> ...`
Ares:   `(-10522949,-10239708) -> (-10716595,-10239710) -> ...`

All preceding inputs (`raw_slices`, `slices[3].holes[1]`) and all other
slicedata values match. The rotation is in the Clipper2 offset/boolean result
ring start selection of that bottom-bridge surface, not in geometry or in
the export conversion (`Print.cpp:6148-6152` writes the stored surface order
unchanged).

## Decision

No code change. Rewriting the producing Clipper2 output start walk would
change shared geometry output beyond this witness; the only local fix would
be rotating rings before export, which would hide rather than repair the
producer and is explicitly rejected by the task. The cyclic ring-start
difference on this one surface remains documented.
