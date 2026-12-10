# Change-layer lift Z flag lifecycle

Source: OrcaSlicer v2.5.0 `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.
Source citations are relative to `src/libslic3r`. Rust paths are relative to
`crates/ares-core/src`.

## Decision

Port the live `GCode::m_need_change_layer_lift_z` register lifecycle into
Ares' existing `EmitState::layer_change_travel_pending` state. The flag is
set and cleared at the same points upstream sets and clears it; it is not
recomputed from local facts at restatement time. The existing restatement
signals (`travel_set_layer_z`, `restate_if_undefined`,
`combined_nominal_xyz`) stay in place end to end: every path that restates
on current Ares output still restates identically, and the flag adds only
the emissions upstream's condition at `GCode.cpp:9377-9378` produces:

```cpp
if (!slope_need_z_travel && (_last_pos_undefined || m_need_change_layer_lift_z)) {
    gcode += writer().travel_to_z(m_nominal_z, z_sync_comment, true);
}
m_need_change_layer_lift_z = false;
```

`_last_pos_undefined` is the snapshot `!m_last_pos_defined` taken at
`GCode.cpp:9363` before the first-point travel. The Z sync comment is
`"ensure Z matches planned layer height"` when that snapshot is true and
empty otherwise (`GCode.cpp:9379-9381`).

## Setters

| Upstream | Ares |
| --- | --- |
| `change_layer()` sets the flag with `m_nominal_z` (`GCode.cpp:8481`) | `motion/state/layer.rs` `change_layer()` sets `layer_change_travel_pending = true` |
| By-layer sublayer `emit_plan` entry sets `m_nominal_z = entry.sub_z` and the flag (`GCode.cpp:8052-8055`) | `layers/tool_entry.rs` sublayer bucket entry and `layers/object_entry.rs` mixed pass entry set `layer_z = sublayer.print_z` and the flag |
| Shared support in mixed sublayer groups sets `m_nominal_z = obj_sub_z` and the flag (`GCode.cpp:8090-8091`) | The sublayer bucket entry in `layers/tool_entry.rs` runs before support emission in the same bucket flow, so the same setter covers the support entry |
| Mixed sublayer groups exit resets `m_nominal_z = print_z` and the flag (`GCode.cpp:8123-8129`) | `layers/tool_entry.rs` `ends_mixed_block` exit sets the flag |

## Consumption clears

Upstream clears the flag inside `travel_to` only when the routed travel
polyline has at least two points (`GCode.cpp:10650-10651` direct leg,
`:10666-10668` exclusion-rerouted first leg, `:10678-10679` multi-point
first leg) and in `_extrude_piece` after the restatement check
(`GCode.cpp:9383`). A coincident start point does not grow the polyline:
`Polyline::append(const Point&)` skips appending the same point
(`Polyline.hpp:65-70`), so `travel {travel_start, point}` collapses below
size 2 when the generator position already equals the destination and the
flag survives the travel.

Ares mirrors this in the approach (`motion/path/start_travel/approach.rs`):
the approach reports whether its routed travel consumed the flag —
the final route has more than one point, or the scaled cursor differs
from the scaled destination. `start_travel::emit` snapshots the flag at
entry, clears the state flag after `restate` (the `:9383` point), and
passes the still-live value to `restate`. The tower travel clear in
`start_travel::tower_travel` and the belt spiral layer-start clear in
`motion.rs` already sit at their `travel_to_xyz` points and stay.

The wipe-tower entry decision reads the flag without clearing it
(`GCode.cpp:1724`); Ares' `wipe_tower/emit.rs` `travel_to_tower_now` reads
`layer_change_travel_pending` the same way.

## Undefined position after a tool change

`set_extruder` ends with `m_last_pos_defined = false` because a tool
changer may move Z (`GCode.cpp` `set_extruder` tail). Ares mirrors the
reset in `tool_transition.rs` after the filament start template. The
first `_extrude_piece` after a non-tower tool change therefore enters with
`_last_pos_undefined` true, and upstream restates nominal Z after its
first-point travel even when that travel already carried the nominal Z
in the combined move.

## Witnesses

The belt By-layer witness (`tests/parity/belt-placement/ir3-v2-single-part-two-slots.3mf`,
internal solid infill on slot 2, By-layer processing) reaches its first
internal-solid-infill point right after a filament change: Native emits
the combined travel, then the forced restatement of the same belt XYZ,
then the unretract. Current Ares emits only the combined travel because
its approach arm for a pending layer-change travel while retracted marks
the layer Z as set and leaves both undefined signals false, so the
existing undefined arm does not fire. The flag arm fires instead:
undefined-at-entry is true, the slope guard is false, and the restatement
matches upstream.

Controls: the same project with `belt_printer` set to `"0"`, and the
existing `change_layer_travel_restates_the_first_point_like_native` case,
must keep their current output. Sloped and spiral-vase paths keep current
Ares behavior; the new arm is guarded to those paths' existing handling.

## Deferred

Contoured-path and sloped-path restatement beyond preserving current
behavior, spiral-vase layer transitions, and unrelated config-block
serialization differences are out of scope.
