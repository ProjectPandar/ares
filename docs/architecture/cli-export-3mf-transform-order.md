# Ordered transforms in unsliced STL 3MF export

## Scope

The single-STL unsliced `--export-3mf` route accepts the already parsed ordered sequence of volume transforms when the existing route conditions hold: one STL input, explicit machine/process and filament presets, `--arrange 0`, and no slicing, conversion, grounding, refresh, arrangement, or competing export action.

This slice covers mixed Z rotation and uniform scale in either command-line order:

```text
--arrange 0 --rotate DEGREES --scale RATIO
--arrange 0 --scale RATIO --rotate DEGREES
--load-settings MACHINE;PROCESS --load-filaments FILAMENT
--outputdir OUT --export-3mf PROJECT.3MF INPUT.STL
```

The implementation must also preserve the existing behavior for omitted transforms, a single rotation, a single scale, and repeated occurrences of one transform key. It must not add a new transform-count limit or replace the existing ordered transform sequence with a fixed two-element pattern. X/Y rotation combinations, unit conversion, grounding, refresh actions, arrangement, multiple inputs, and sliced export remain outside this slice.

## Native ordered-transform contract

The pinned Native source is OrcaSlicer v2.5.0 at revision `40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

- `src/OrcaSlicer.cpp:8203-8206` reads command-line options into `opt_order` through `m_config.read_cli(argc, argv, ..., &opt_order)`.
- `src/OrcaSlicer.cpp:8221-8227` iterates `opt_order` and appends recognized transform keys to `m_transforms` in that order.
- `src/OrcaSlicer.cpp:4909-4910` processes `m_transforms` sequentially.
- `src/OrcaSlicer.cpp:5069-5073` applies Z rotation at the current sequence position.
- `src/OrcaSlicer.cpp:5142-5152` validates a positive scale ratio and applies scale at the current sequence position.

Consequently, `--rotate 30 --scale 1.5` and `--scale 1.5 --rotate 30` are distinct operations. The sequence must be applied after STL import and unit conversion and before the unsliced project writer. Repeated values retain the existing parser behavior and are not a new concern for the exporter.

## Ares seam and admission

The parser already constructs `SavedTransformArgs::ordered` from the command-line option positions. The unsliced export path already forwards that ordered sequence to `ImportedStl::apply_cli_transform`, which is the same transform seam used by direct STL slicing. The route admission must remove the current single-transform restriction for this route rather than add a `[RotateZ, Scale]` or `[Scale, RotateZ]` special case. Existing route conditions and existing unsupported-axis checks remain in force; no new count or combination limit is introduced.

Each transform must mutate the imported volume in sequence. The exporter must preserve the original STL source offset in model-settings metadata while serializing the transformed component/build pose through the existing unsliced 3MF writer. Mesh bytes must not be rewritten.

## Public parity coverage

Use the accepted asymmetric STL fixture and explicit centered machine, process, and filament presets. Native runs first in both official and seeded lanes. Ares then runs identical argv.

The focused matrix contains:

- omitted transform control;
- one rotation control;
- one scale control;
- `--rotate 30 --scale 1.5`;
- `--scale 1.5 --rotate 30`;
- repeated `--rotate 30 --rotate 15`.

The two mixed orders must produce different Native pose/model-settings members while preserving the ordered nine-member inventory, unchanged STL mesh bytes, source offsets, normalized report, exit status, and empty streams. Ares must match the two mixed Native archives and the existing controls. The repeated-rotation case must retain its existing behavior.

The comparison checks ordered archive inventory, every uncompressed member payload, reports after normalizing only the existing elapsed fields `prepare_time` and `export_time`, exit codes, stdout, and stderr. The frozen parity root remains unchanged.
