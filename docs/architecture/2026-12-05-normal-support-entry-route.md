# Internal wall avoidance on normal-support-only layers

Ares base `a81b262778da8ff56e0d3d98412350d4f09510d3`. OrcaSlicer pin
`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19` (2.5.0).

## Upstream boundary

- `src/libslic3r/GCode.cpp:7673–7698` makes the `SupportLayer` active before `extrude_support`.
  `:10570–10579` gates the initial avoidance call on `reduce_crossing_wall`, a clear cursor, and
  the one-shot disable state. The witness passes the gate in both engines. Do not change it.
- `src/libslic3r/GCode/AvoidCrossingPerimeters.cpp:1255–1287` routes locally in the active object's
  coordinate frame when external mode is off. A `SupportLayer` enters the internal path even
  when the ordinary `lslices` safe zone is empty or would contain the travel. The same planner
  still builds the boundary lazily, rebuilds for endpoints outside its bounds, and fixes the
  path endpoints to the requested start and destination.
- `src/libslic3r/GCode/AvoidCrossingPerimeters.cpp:514–529` obtains perimeter spacing from the
  owning object's default when the active support layer has no regions with slices.
  `:1119–1136` separately insets the active layer's `lslices` and the selected object's
  `lslices` by 1.5 times the scaled spacing, then unions the results. The source does not
  compile in `INCLUDE_SUPPORTS_IN_BOUNDARY`; support islands are not boundary polygons.
- `src/libslic3r/PrintObject.cpp:5547–5552` selects the last object layer whose `print_z` is
  strictly less than `support_z + EPSILON`. It uses the active support layer's owning object,
  not a plate-wide layer index or the immediately preceding emitted layer. No matching object
  layer means no lower-layer contribution.

## Ares destination and scope

Paths below are relative to `crates/ares-core/src/project_slice/gcode_emit/`.

| Destination at the base | Rewrite boundary |
| --- | --- |
| `layers/support_entry.rs:36–62,82–100` and `layers/entry.rs:24–48` | The `object_layer=None` branch uses `view_raft` for an ordinary support-only layer. This is a temporary compatibility shell. Preserve the actual support Z and owning object's identity and supply the last eligible object-layer slices as a distinct boundary input. The existing default-support-spacing value stays in use. Do not impersonate an object layer or replace active slices with support islands. |
| `motion/path/avoid_crossing.rs:114–138` | The generic empty/contained-safe-zone return and the later `support_islands` spacing branch are a temporary shell for upstream dispatch. For an internal normal-support-only entry, dispatch on the active layer before applying the generic object safe-zone return. Keep the object and external paths unchanged. |
| `motion/path/avoid_crossing/boundary.rs:169–181` | The current single-layer build rejects empty current slices. For the included support entry, permit the lower-object-layer contribution with an empty active layer. Port the separate inset and union, and feed the resulting polygons into the existing intersection and waypoint planner. Preserve active-layer cache lifetime. If there is no boundary, retain the direct route. |

**Included:** Initial internal routing with wall avoidance enabled on a normal-support-only
layer with no same-Z object layer. The normal-support interface is included. This is a
change to dispatch and geometry inputs, not a new router.

**Deferred:** External routing and skirt/brim one-shot state, post-wipe replanning, retract/lift
policy, same-Z object/support pairs, tree/raft/belt variants, coordinate precision, and `M73`
timing arithmetic. Do not fix unrelated stock-stream differences in this slice.

## Public CLI witness and controls

[`cantilever.stl`](../../tests/parity/normal-support-entry-route/cantilever.stl) is one manifold,
28-triangle, 1,484-byte binary STL. In model millimetres the base is `[0,4] × [0,5] × [0,1]`.
The roof spans `[0,8] × [0,5] × [1,1.6]` and shares a face with the base. Keep the filename
`cantilever.stl` because the streams include it in object labels.

Use pinned stock `Goofoo GP1 0.4 nozzle`, `0.20mm Standard @Goofoo GP1`, and `Goofoo ABS @System`.
Copy or mirror the profile tree with its vendor manifests. Change only these entries in
`Goofoo/process/0.20mm Standard @Goofoo GP1.json`, retaining its inheritance:

```json
{
  "enable_support": "1",
  "support_type": "normal(auto)",
  "independent_support_layer_height": "1",
  "reduce_crossing_wall": "1"
}
```

Run each public CLI in a fresh directory with its canonical lane environment. Use its ordinary
placement behavior and the same inputs:

```sh
"$slicer" --slice 1 --outputdir out \
  --load-settings "$profiles/Goofoo/machine/Goofoo GP1 0.4 nozzle.json;$profiles/Goofoo/process/0.20mm Standard @Goofoo GP1.json" \
  --load-filaments "$profiles/OrcaFilamentLibrary/filament/Goofoo/Goofoo ABS @System.json" \
  "$fixture/cantilever.stl"
```

Official 2.5.0 and seeded 2.5.0 (seed 0) publish identical normalized Native bytes for each
variant. All base invocations exit 0. With wall avoidance on, the **only** unequal byte span
outside the generator banner begins at G-code line 370. Native emits:

```gcode
G1 X124.4 Y124.005 Z.5 F21000
G1 X125.679 Y122.527
```

Base Ares emits `G1 X125.679 Y122.527 Z.5 F21000`. Both then unretract and start `Support interface`.
The separate seeded trace preserves those public bytes and confirms the same scaled start
`(-1467697,7695)` and destination `(678529,-2473046)` in the internal planner. Native uses
one polygon from the object layer at Z=0.4, 0.4 mm default spacing, and the scaled waypoint
`(-600100,-995242)`. Ares uses a support-only view with empty current and safe-zone slices and
returns before boundary selection.

- **Wall avoidance off:** Change only `reduce_crossing_wall` to `"0"` on the same fixture. Both
  engines already emit the direct Z=0.5 approach and match byte for byte after banner normalization
  in both lanes. Preserve full equality and the direct move.
- **Object-layer entry:** With avoidance still on, the Z=0.6 object entry already matches in both
  lanes and has a real detour. Keep the ordered `G1 X124.389 Y126.658 Z.6 F21000`,
  `G1 X121.611 Y126.889`, `G1 X121.611 Y126.439`, `G1 X122.061 Y126.439` before unretract and
  `Inner wall`. Do not pass this control by disabling avoidance or comparing only its endpoints.

**Acceptance:** Add a public CLI parity regression that fails at the isolated Z=0.5 route on
this base and requires the complete output bytes to match pinned Native after the rewrite in
both lanes. Assert both controls above. Normalize only the generator banner with the existing
comparator. Keep `M73`, labels, and every other output byte unchanged by the comparison.
