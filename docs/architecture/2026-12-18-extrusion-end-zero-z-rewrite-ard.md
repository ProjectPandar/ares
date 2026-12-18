# Extrusion end Z=0 rewrite

Date: 2026-12-18

## Boundary

`GCodeProcessor::process_G1` rewrites an extrusion endpoint whose Z is zero.
The extrusion geometry block selects `m_height`, falls back to
`DEFAULT_TOOLPATH_HEIGHT` when it is zero, and then replaces the endpoint Z:

```cpp
if (m_height == 0.0f)
    m_height = DEFAULT_TOOLPATH_HEIGHT;

if (m_end_position[Z] == 0.0f)
    m_end_position[Z] = m_height;

if (origin == G1DiscretizationOrigin::G1)
    m_extruded_last_z = m_end_position[Z];
```

This is `GCodeProcessor.cpp:5351-5365`. The rewrite is defined C++ behavior,
not an undefined-behavior port.

The rewrite happens before the time block (`:5410-5457`) and before the seam
and vertex store (`:5696-5741`), but after the raw displacement has already
classified the move and fed the extrusion-geometry inputs. `m_start_position`
is then replaced by `m_end_position` at the end of each processed line
(`:4198`), so the rewritten Z is the starting Z of the following move. The
same assignment occurs between internal arc segments (`:6293`, `:6301`,
`:6360`, `:6367`).

Consequences of the ordering:

- The current move's displacement, classification, extrusion volume, and
  timing block use the unmodified endpoint.
- Height selection uses the unmodified endpoint and `m_extruded_last_z`.
  `m_extruded_last_z` is then updated from the rewritten endpoint.
- The stored vertex uses the rewritten endpoint, and its stored Z subtracts
  `m_z_offset` (`store_move_vertex`, `:7514-7571`).
- Object mass is accumulated after the rewrite, so its segment midpoint uses
  the rewritten endpoint (`:5737-5738`, `:7644-7660`).
- Seam detection sees the rewritten endpoint through the previous stored
  vertex, and the restored endpoint survives the seam vertex store.
- The next move, including a move without an explicit Z word, starts from the
  rewritten endpoint.

With `--z-offset -1`, an extrusion at a printed Z of `1.0` is emitted with
`G1 Z0`. Native rewrites that endpoint to the current toolpath height (for
example `0.2`), while Ares leaves it at zero. Subsequent Z-hop and retract
moves then start from a different Z, changing their travel distance and timing.
This shifts progress-marker placement while total print time can still round
to the same value. With `--z-offset 0` the control project has no extrusion
endpoint at Z zero, so its output is unchanged.

## Ares boundary

- `crates/ares-core/src/project_slice/gcode_emit/processor/moves/extrusion.rs::extrusion_geometry`
  owns height selection, default height, the endpoint Z rewrite, and
  `extruded_last_z`, and returns the rewritten endpoint to the move recorder.
- `crates/ares-core/src/project_slice/gcode_emit/processor/moves.rs::motion`
  keeps raw endpoints for displacement, classification, extrusion volume, and
  the queued block, then uses the rewritten endpoint for object mass, the seam
  restore, and the stored vertex.
- `crates/ares-core/src/project_slice/gcode_emit/processor/estimate.rs`
  carries the rewritten endpoint back into the motion state and seam detector
  after each recorded move so the next input line and the next seam check see
  the same position as Native.

The parity test compares the complete generated G-code against live Native
with only the generator banner normalized, and keeps a `--z-offset 0` control
row alongside the `--z-offset -1` row.
