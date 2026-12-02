# Skip the embedded G-code configuration block

OrcaSlicer 2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`)
reads the printer's `gcode_skip_config_block` in `GCode.cpp:3426`.
With the default `0`, it writes the block in the BBL preamble
(`:4310–4321`) or after the non-BBL executable section and before the
statistics (`:4912–4929`). With `1`, neither site writes the block.
This omits the delimiters, the serialized options, the compatibility
fields, and the blank line that belongs to the block. It does not remove
the executable section or the statistics. The preamble's separate
thumbnail callback branch (`:4321–4334`) is not part of the block.

Ares already reads the option into `PrinterRemainingOptions` and
serializes it. The Rust destination is the file emission seam:
`project_slice/gcode_emit/preamble.rs:41–44` and
`project_slice/gcode_emit/orchestration.rs:288–291`. Apply the same
predicate at the two emission sites without suppressing the internal
configuration used by slicing and templates. Preserve the existing
placement at `0` and the upstream thumbnail branch when applicable.
Preset transport, template expansion, and G-code import are outside this
slice.

## Public output checks

Slice the same synthetic cube on stock Bambu Lab H2S 0.4 mm and stock
Creality Ender-3 0.4 mm profiles. For each printer, keep an explicit `0`
control and change only `gcode_skip_config_block` to `1` in the other
project. Use identical archive bytes in the official and seeded lanes.

Assert one complete block at the expected position in each `0` control
and no block in either `1` case. Compare each complete G-code file from
the validated project API and `ares slice` against its Native counterpart
using the generator-line-only comparator. The enabled-output comparison
must still include all bytes outside the omitted block; do not strip
config blocks, statistics, thumbnails, or motion from the comparator.
