# Reserved total layer number placeholder

## Upstream behavior

OrcaSlicer v2.5.0 `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19` writes
`;_GP_TOTAL_LAYER_NUMBER_PLACEHOLDER` in the generated header for both
BBL and compatible printers (`src/libslic3r/GCode.cpp:4237–4246`).
`src/libslic3r/GCode/GCodeProcessor.cpp:1329–1335` expands the exact reserved
line to `; total layer number: <m_layer_id>` using the final processor count.
The same rule applies to an exact tag in custom G-code. A suffix makes it an
ordinary comment, as does an already formatted `; total layer number: …` line.
The processor counts exact family-specific layer-change tags (`:4692–4694`)
through the end of the unfinished stream, not just up to the placeholder.

Ares currently emits a numeric header field and then patches the first
occurrence of its prefix anywhere in the unfinished stream. A literal field in
`file_start_gcode` can intercept the patch. The processor does not expand the
actual reserved tag.

## Port boundary

Write the exact reserved tag in `gcode_emit/header.rs` in place of the numeric
field. Move the existing exact family-specific layer-change count into
processor export preparation so the generated header and all other exact tag
occurrences use the same final count. Match the raw line, without a prefix or
numeric-literal fallback. Remove the old pre-export prefix search and splice.
Do not change layer scheduling, the layer-change tags themselves, the
`total_layer_count` template variable, the non-BBL `; total layers count =`
footer, progress, estimates, or material-statistics passes. BTT thumbnail
exports still omit the header; an explicit reserved tag remains an export tag
whether or not the header is present.

## Parity cases

Compare whole ordered CLI G-code with the existing generator-only normalization.
Check Native's generated header against the final count of exact layer-change
lines. In authored cases, check the line between insertion markers and confirm
that the markers appear in the intended part of the stream.

| Input | Location | Native expectation | Before | After |
| --- | --- | --- | --- | --- |
| Stock H2C smooth Type1 tower | Header | 33 layers | Pass | Pass |
| Exact tag | H2C layer 2 snapshot | Expands to 33 | Fail | Pass |
| Tag with suffix | H2C layer 2 snapshot | Preserved | Pass | Pass |
| Literal count 999 | H2C layer 2 snapshot | Preserved | Pass | Pass |
| Literal count 999 | H2C file start before header | Preserved | Fail | Pass |
| Stock Ender-3 Klipper | Header | 50 layers | Pass | Pass |
| Exact tag | Ender-3 machine end | Expands to 50 | Fail | Pass |
| Tag with suffix | Ender-3 machine end | Preserved | Pass | Pass |
| Literal count 999 | Ender-3 machine end | Preserved | Pass | Pass |

The detached premise run reached all locations in Official and Seeded, with
six whole-file matches and three differences per lane. The three differences
were confined to the authored span. The existing standalone replays retain
Native's rendered header line as an ordinary comment and should remain equal.
