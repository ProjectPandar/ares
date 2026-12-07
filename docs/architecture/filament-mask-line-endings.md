# Filament-statistics mask line endings

OrcaSlicer v2.5.0 `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19` matches six filament-statistics comment prefixes in `src/libslic3r/GCode/GCodeProcessor.cpp:1341–1368`. The replacement discards the original suffix and ends with LF. The export loop applies inline substitutions after the prefix rewrite (`:1835–1843`) and writes ordinary lines with their original endings (`:1794–1803,1870–1871`).

Ares builds the same statistic body in `processor/material_statistics.rs` but reuses the input ending in `processor/export_stream.rs`. Select LF when a filament mask produces a replacement body. Keep the existing prefixes, numeric formatting, and source-line mapping. Ordinary and inline-substituted comments use the input ending.

## Parity cases

Compare full ordered CLI G-code with generator-only normalization. Use the saved H2C smooth three-cube Type1 tower project and the Ender-3 Klipper `exact-milli-control.3mf` project. Insert the authored lines into the H2C layer 2 snapshot after `M9711` and into Ender-3 machine-end G-code. Quote the bracketed units in template expressions so they render as literal text.

The authored block includes all six mask prefixes with a suffix containing `@USED_FILAMENT_LENGTH@`. Confirm that Native emits six numeric replacements ending in LF. A doubled-space prefix and a separate comment with two exact inline length tokens and a suffixed token verify that ordinary and inline-expanded lines retain their input ending. Both exact inline tokens resolve to the same nonzero length.

| Input on each printer | Failing-first expectation | After the fix |
| --- | --- | --- |
| Stock | Pass | Pass |
| Authored LF | Pass | Pass |
| Authored CRLF | Fail with six extra carriage returns | Pass |

The premise run exercised all six masks on both printers in Official and Seeded. Each lane had four whole-file matches and two CRLF differences. The byte audit located all differences at the six rewritten line endings in each failing file.
