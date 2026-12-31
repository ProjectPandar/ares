# Published window reference files

Three files written by the OrcaSlicer 2.5.5 window on Linux through
`Publish 3MF...`; they are the expected texts and archive members for the
published export.

- `brim-off.published.3mf`: `tests/parity/type1-generated-footprint/brim-off.3mf`,
  layer height changed to 0.24. Ticks: pre-ticked `layer_height`; slot 1
  Enable, Color, Type and `Long retraction when cut (beta)`.
- `full.published.3mf`: the same project and layer height 0.24; the same
  ticks plus slot 2 Enable and Full Publish.
- `mixed.published.3mf`: `tests/parity/mixed-filament-runtime/alternating.3mf`,
  layer height changed to 0.24. Ticks: pre-ticked `layer_height`; mixed
  slot 3 Enable (which switches slots 1 and 2 to Enable and Full Publish).
