# Body export rewrites

## Scope

Port the three accepted B84 body-export gaps measured from pinned OrcaSlicer
v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`). The source boundary is
`OrcaSlicer/src/libslic3r/GCode/GCodeProcessor.cpp`'s normal export loop;
`crates/ares-core/src/project_slice/gcode_emit/processor/export_stream.rs`
and `stop_times.rs` are the temporary Rust compatibility shell for that
boundary.

This slice includes only the three exercised differences from
`w6-body-export-progress-premise.md`: progress records before the first
reserved marker, fractional stop records when `disable_m73` is set,
and exact reserved tags authored with CRLF. Generated `M117` is deferred: the
pinned `GCode.cpp:5743-5762` color-change M117 block is compiled out, and
ordinary authored M117 already passes through.

## Arm 1: progress before the first marker

Native's `process_line_move` lambda is defined at
`GCodeProcessor.cpp:1447-1514`. The `G0`/`G1` path calls it at `:1848`,
after appending the move at `:1846`; the arc path calls it at `:1854`. Neither
checks for a marker. After a matching cached move, `:1465-1471` computes and
compares the progress pair and `:1469-1470` appends it via the formatter at
`:1211-1220`. This produces `M73 P1 R8` and `M73 P5 R9` after the second
file-start move in the short and slow witnesses, respectively. Native
initializes the deduplication pair at `:1253`. The first marker appends its
own record at `:1285-1287` without resetting that pair.

Destination: remove `first_marker` from `processor.rs` and
`export_stream.rs`. Initialize the main deduplication pair from total time
and leave it untouched by marker expansion. Preserve the existing cache
lookup and motion classification.

## Arm 2: fractional stop output with `disable_m73`

The integer stop formatter returns an empty string when `m_disable_m73`
is set (`GCodeProcessor.cpp:1222-1228`). The sole decimal stop writer is
`:1504`, which calls `format_line_M73_stop_float` at `:1242-1246`. That
formatter has no disable guard; it uses the Normal mask `M73 C%s\n`
(`:2826`), the fractional minutes conversion (`:1206-1209`), and two decimal
places (`:1238-1240`). It produces the witnessed `M73 C0.01`: rounded whole
minutes are zero, `is_last` selects the last eligible sample for the current
stop (`:1486-1500`), and the current stop is **not** the final registered stop
(`:1501-1504`). Main and integer stop output are suppressed at the
formatters, not at the move-loop call (`:1848`). The stop state still updates
at `:1294`, `:1482`, and `:1506`, even when integer formatting emits nothing.

Destination: run cached stop processing during slice export even when main
progress is disabled. Match the integer suppression and state updates while
retaining fractional output. Keep the public processor's explicit
`post_process=false` replay path from generating progress records.

## Arm 3: exact reserved tags with CRLF

Native's line reader preserves both carriage return and newline in
`gcode_line` (`GCodeProcessor.cpp:1794-1803`). Placeholder processing removes
only the trailing `\n` at `:1276`, so the exact tags followed by CRLF retain
`\r` and fail the comparisons at `:1280`, `:1298`, and `:1330`. Native emits
each unprocessed CRLF line via `export_line.append_line(gcode_line)` at
`:1869`. With LF the first/last marker replacements are appended at
`:1285-1287`, estimates at `:1313` and `:1324`, and the layer total at `:1333`.

Destination: match the four exact reserved tags against the original line
minus its LF, not the string already stripped of both CR and LF. Keep
ordinary-line ending preservation and the accepted material-statistics
rewrite, whose Native replacement explicitly rebuilds with LF (`:1348-1359`).

## Verification boundary

Add E2E parity cases under the existing whole ordered normalized G-code
comparator. Every case must assert that its authored span was reached in the
Native output before comparing complete Native and Ares output. Run Native
first in Official and Seeded lanes. The tests-only tip must report failing
first; production commits contain no test or fixture changes.
