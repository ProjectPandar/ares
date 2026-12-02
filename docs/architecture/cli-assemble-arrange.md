# Arrange a positional STL assembly before slicing

**Source:** OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`),
`src/OrcaSlicer.cpp:4911–4937` builds one object and one instance from the input
volumes, retaining part geometry and extruder assignment. `:5051–5066` interprets
`--arrange 1` as forced arrangement independently of assembly. The ordinary
non-list arrangement at `:5619–5627,6009–6014` runs on that assembled model,
before slicing.

**Slice:** For positional STL inputs with
`--assemble --arrange 1 --slice 0 --outputdir out`, admit the flag and arrange
the combined object as one unit after assembly and before slicing. Leave
`--arrange 0` fixed-placement behavior intact. The forced route must resolve
explicitly supplied presets through the existing CLI source loader; placement
and print settings must operate on the same assembled model. The CLI boundary
is `crates/ares-cli/src/assembly.rs` (admission, placement selection, CLI output).
Replace its fixed-placement handoff only for this route, using the existing core
assembly model and arrange/slice preparation. Do not create a separate STL
object per input or translate each volume independently. Assembly lists,
archive/3MF inputs or exports, orientation, clones, and implicit/automatic
arrangement are out of scope.

**Public E2E:** Run OrcaSlicer v2.5.0 and the Ares `slice` CLI with two small
synthetic STL parts with unequal footprints and heights and a known, nonzero
relative XY offset. Position both outside the printable area in the authored
frame and use a stock printer and explicit presets so the combined footprint
fits once arranged. Confirm that OrcaSlicer cannot slice the fixture with
`--arrange 0` and succeeds with a nonempty `plate_1.gcode` with `--arrange 1`.
The positive comparison verifies one object identity and material-extruding
paths from both parts, moved onto the bed with their relative placement
retained. Compare whole G-code to OrcaSlicer with only the existing
generator-banner normalization.
