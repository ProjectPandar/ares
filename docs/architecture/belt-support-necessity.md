# Support necessity on a moving belt

OrcaSlicer 2.5.0 checks for unsupported islands when support is disabled
and the CLI permits checks (`PrintObject.cpp:962–986,5292–5305`).
The check runs the automatic tree detector through its first pass. A
sharp tail produces a noncritical floating-regions warning. The CLI
records it in the plate message and warning list, and strict mode stops
export (`OrcaSlicer.cpp:7142–7160`).

## Geometry

On a belt the previous slice advances along the belt axis by the
negative product of layer height and signed shear. The belt surface at
the current layer's bottom also supports material. The detector clips
this surface to the combined slice bounds plus 10 mm and unions it with
the shifted slice. It tests each expanded island for overlap with that
union before identifying a sharp tail (`Support/TreeSupport.cpp:777–786,
929–986,996–1046,1083`).

Pass the same floor context and matching layer print Z to the existing
first-pass detector during the necessity check. Global layer heights and
the global floor include the same shift (`PrintObjectSlice.cpp:1034–1041`,
`Support/BeltFloorContext.cpp:16–29`). Preserve ordinary build plate tilt,
support generation, the no-check option and CLI warning handling.

## Verification

Compare saved IdeaFormer IR3 V2 projects with the live Native CLI.
Use one and two filament slots with three parts, two parts, a part and
one or two cutters, and two placements of a two-part object with a
cutter. Contacting islands should slice without a warning, including in
strict mode. Raise the separate part by 6 mm to verify the warning and
strict failure for an unsupported island. Include a no-check control.
Compare exit codes, output inventory, the complete report except timing
fields, and ordered G-code with only the generator line normalized.
