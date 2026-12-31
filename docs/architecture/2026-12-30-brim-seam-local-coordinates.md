# Brim seam split and clip in local coordinates

## Upstream boundary

`GCode.cpp:8566-8632` (`GCode::extrude_loop`) operates on the loop's scaled
local coordinates: `loop.split_at(last_pos, false)` finds the nearest seam and
`loop.clip_end(clip_length, &paths)` trims the seam gap along the closing
segment. `Polyline.cpp:52-72` truncates the interpolated clip endpoint toward
zero. `GCode.cpp:11702-11705` (`point_to_gcode`) applies `m_origin -
extruder_offset` only when formatting output, so those integer projections and
the closing-segment interpolation see local coordinates.

## Ares destination

`crates/ares-core/src/project_slice/gcode_emit/motion/skirt_brim.rs`
(`emit_brim_loop`) previously added `state.offset / scale` to every loop point
and to the cursor target before calling `split_at_nearest` and `clip::clip_end`,
then subtracted the offset again for `path::emit` and the wipe path. With a
non-zero extruder/writer offset the shifted coordinates have a different
binary64 magnitude; at exact near-integer projection/clip fractions the
integer truncation can differ by one scaled unit, moving the seam or clipped
endpoint by 0.000001 mm. Downstream segments then differ by one unit in length
and print a different last E digit.

Included: brim loop seam projection, seam-gap clipping and wipe path selection
now use the loop's local coordinates and pass the split directly to
`path::emit`; the writer offset is applied only at output as upstream does.

Deferred: skirt loop clipping, brim geometry generation, polygon offsets and
the output coordinate formatter are unchanged.

## Witnesses

`mixed-filament-runtime/multi-owned-gap.3mf` and `multi-gap-control.3mf` with
`--orient 1 --slice 0` have a non-zero writer offset and large brim rings. The
old plate-frame split shifted a seam by one scaled unit and printed `E.04377`
where the reference prints `E.04376` at `G1 X122.271 Y130.898`; local-frame
split and clip match the reference byte-for-byte after generator normalization.
