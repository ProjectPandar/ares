# FanMover lead-time insertion within a move

OrcaSlicer v2.5.0 at `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19` runs FanMover after CoolingBuffer in the layer pipelines (`src/libslic3r/GCode.cpp:5204–5209,5220–5248,5300–5305,5316–5342`). An ordinary part-fan increase can advance the fan command into the front buffered move.

`src/libslic3r/GCode/FanMover.hpp:21,37,63` declares `BufferData::time` and `nb_seconds_delay` as `float` and `m_buffer_time_size` as `double`. The caller tests `m_buffer_time_size - m_buffer.front().time * 0.1 > nb_seconds_delay` in double precision (`src/libslic3r/GCode/FanMover.cpp:359,390`). It computes `m_buffer_time_size - nb_seconds_delay` in double precision and narrows the result at the call to `_print_in_middle_G1`, which takes `float nb_sec` (`:360,391,193`). The caller removes the front record after emission (`:361,392`).

## Insertion order

Port `_print_in_middle_G1` into `FanMover::print_in_middle` in `crates/ares-core/src/project_slice/gcode_emit/fan_mover/fan.rs`. Keep the caller test and subtraction in `f64` and narrow the insertion time to `f32` at the helper boundary. Inside the helper, promote both the insertion time and the `f32` record duration to `f64` for the comparisons against the double `0.1` and `0.9` thresholds (`FanMover.cpp:194,198`). Use the source’s strict inequalities and apply the branches in source order.

1. Below 10%, emit the fan command and then the intact move (`FanMover.cpp:193–197`).
2. Above 90%, emit the intact move and then the fan command (`:198–201`). This applies to both `G1` and `G0`.
3. From 10% through 90%, split a record with the `G1 ` prefix and emit its first part, the fan command, and its remainder (`:202–228`). For other records, emit the fan command before the intact record (`:230–234`).

Use the existing float interpolation and `split_line` for the interior case. Emit a newline after the fan command when its input lacks one. Remove the front record and subtract its full stored duration once. This slice owns the output ordering and threshold comparisons of `print_in_middle`.

## Public parity cases

Use independent synthetic Ender-3 inputs derived from `tests/parity/fan-mixed-timing/control.3mf`. Compare the complete ordered live Native, public API and CLI streams using the generator-banner normalization.

| Input | Configuration | Observed before the port |
|---|---|---|
| `end-window` | 15 ms lead and a 200 ms `G1` travel | Fan command precedes the intact travel in Ares |
| `g0-end-window` | 15 ms lead and a 200 ms `G0` travel | Fan command precedes the intact travel in Ares |
| `start-window` | 185 ms lead with a 200 ms travel followed by a 5 ms travel | Fan command follows the first travel in Ares |
| `inside-window` | 40 ms lead and a 200 ms `G1` travel | Exact, including the split at X116.000 |
| `timing-off` | Zero lead and kickstart | Exact |
| `overhang-only` | 15 ms lead restricted to overhangs | Exact |
| `empty-template` | 15 ms lead and no layer template | Exact |

The start case exercises a defined conversion at the caller boundary. With float durations for the 200 ms and 5 ms moves and the 185 ms delay, the double subtraction yields about 0.0200000004843 s. The double 10% threshold is about 0.0200000002980 s, so the caller enters the helper. Its float argument is about 0.0199999995530 s, which is below that threshold. Both Native lanes emit the fan command first. Both lanes also match with zero timing or with a nearby 184.9 ms interior lead on the same moves.

Run the committed suite on both reference lanes before changing production code and require all seven complete comparisons to match after the port.
