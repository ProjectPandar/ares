# Auxiliary-axis G92 origin handling

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) sets the unknown-axis flag when it reads a complete numeric argument whose letter is ASCII uppercase and outside its recognized set `X Y Z E F I J P` (`GCodeReader.cpp:75–100`). Argument words are separated by spaces or tabs and end at a word boundary, comment, or line terminator. An axis letter alone, a malformed numeric word, or a lowercase axis letter contributes no flag.

`GCodeProcessor::process_G92` applies present XYZE updates and synchronizes when E is absent (`GCodeProcessor.cpp:6529–6576`). The all-origin reset requires `!any_found && !has_unknown_axis`. Thus `G92 A0 B0` preserves existing origins and synchronizes. Bare `G92` still resets all origins. A command that contains both recognized position words and unknown-axis words still applies the recognized updates.

## Whole-file witnesses

Append a probe to the stock `machine_start_gcode` of `tests/parity/replay/ender3-classic.3mf`. The prefix `G1 X20 Y20 F600`, `G92 X5 Y5`, and `G1 X30 Y30 F600` establishes a nonzero origin and then moves away from it. Follow the candidate command with `G1 X40 Y40 F120` so that a mistaken origin reset changes the estimated move duration.

| Candidate command | Expected Native behavior |
| --- | --- |
| `G92 A0 B0` | Preserves origins and synchronizes |
| `G92 U-1.25e-2` | Preserves origins and synchronizes |
| `G92` | Resets all origins and synchronizes |
| `G92 F0 I0 J0 P0 a0 A+1 A0B0` | Resets all origins and synchronizes |
| `M400 P0` | Synchronizes without changing origins |

Compare complete ordered Native, API, and CLI output in Official and Seeded using live Native references and the existing generator and vendor timestamp normalization. The origin-preserving cases follow the synchronization control in the print estimate. The other `G92` cases follow the bare reset. The authored command and the emitted motion coordinates carry through the export. `M73` records and estimate comments expose the effect of the processor state.
