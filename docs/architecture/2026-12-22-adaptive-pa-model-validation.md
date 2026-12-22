# Adaptive pressure advance model validation and warnings

## OrcaSlicer boundary

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`), from
`a02f6ed9be12486a67c9b58a7acf30d7652597b4`
("Validate Only the Edited Variant's Adaptive PA Model and Accept Spaces in It",
#16978; cherry-picked from `2cb2f0d2e710931b835d1b31282479686d961b47`):

- `src/libslic3r/GCode/AdaptivePAProcessor.cpp:333-350`
  `trim_adaptive_pa_model_fields` splits a line with stream `getline` on `,`
  (a trailing comma does not create a final field), trims spaces, tabs and
  carriage returns from both ends of every field, and rejoins the fields
  with commas.
- `src/libslic3r/GCode/AdaptivePAProcessor.cpp:352-422`
  `validate_adaptive_pa_model` treats an empty model as valid, counts lines
  from 1, skips empty lines after trimming, rejects any character other
  than digits, commas and dots, requires exactly two commas, parses the
  three values with `std::stod`, and requires PA < 2, flow > PA and
  acceleration > flow. Its typed error texts are
  `Line <n>: only numbers, commas and dots are allowed`,
  `Line <n>: must contain exactly 3 comma-separated values (PA, flow, acceleration)`,
  `Line <n>: missing PA value`, `Line <n>: missing flow value`,
  `Line <n>: missing acceleration value`,
  `Line <n>: PA value must be less than 2`,
  `Line <n>: flow value must be greater than PA value`,
  `Line <n>: acceleration value must be greater than flow value`, and
  `Line <n>: invalid numeric value`.
- `src/libslic3r/GCode/AdaptivePAProcessor.cpp:424-440`
  `adaptive_pa_model_has_measurements` scans every line and comma-separated
  field with `std::strtod`, reporting a measurement only when conversion
  consumed characters and the result is not zero.
- `src/libslic3r/Print.cpp:2970-2993` `Print::validate` iterates model
  columns `0..max(model_values, last used extruder + 1)`. A column maps
  through `filament_self_index - 1` when that vector's length equals the
  column count, otherwise through the column number. Unused filaments are
  skipped. When `adaptive_pressure_advance` and `enable_pressure_advance`
  are both true for a used filament, the model is checked once: first the
  warning
  `Adaptive pressure advance is enabled for one or more extruders, but no measurements have been entered in their Adaptive Pressure Advance model.`
  when it has no measurements, otherwise
  `The Adaptive Pressure Advance model for one or more extruders may contain invalid values.`
  when validation returns an error; the loop then stops. Column reads use
  `get_at`, which broadcasts the first entry of a shorter vector.
- `src/OrcaSlicer.cpp:7008-7045` logs validation warnings in order as
  `got warnings: <message>` at warning verbosity only, before slicing.
  The warnings do not change G-code, `result.json`, or exit status.

## Rust destination

- New `crates/ares-core/src/project_slice/gcode_emit/adaptive_pa/validation.rs`
  ports the three functions. `AdaptivePaModelError` carries the 1-based line
  and a typed reason whose `Display` matches the upstream `Line <n>: ...`
  text. Numeric parsing reuses `number.rs` so `std::stod` prefix and range
  behavior stays identical to the model parser. Whitespace inside a number
  is still rejected by the character check; whitespace around fields is
  removed before parsing.
- New `crates/ares-core/src/print/validate/adaptive_pa.rs` reproduces the
  `Print.cpp:2970-2993` column scan using
  `resolved.usage.supported_used_filaments` (sorted 0-based extruders) and
  `settings.project.preset.filament_self_index`. Only used filaments can
  produce a warning, and the first matching enabled column yields one static
  warning.
- `print/validate.rs::validate_applied_project` appends this warning after
  the belt brim warnings. Existing `validation_warnings` callers keep their
  behavior; the CLI diagnostic log path is unchanged and no blocking error,
  G-code, JSON or strict result changes.

## Public CLI parity

Use saved single-object Ender-3 projects exported by the Native runner with
pressure advance and adaptive pressure advance enabled on the first
filament. Run both binaries with `--debug 2 --logfile logs/diagnostics.log
--slice 1 --outputdir out input.3mf` and compare diagnostic logs byte for
byte through the same CLI artifact boundary as
`belt_print/brim_fallback_advisory.rs`.

- Default placeholder model `0,0,0\n0,0,0` and an explicitly empty model
  value each log one `got warnings: ` line with the no-measurements text.
- A model with spaces after commas, e.g.
  `0.027, 8.1416, 2000.0\n0.027, 20.354, 2000.0\n0.017, 8.1416, 10000.0\n0.017, 20.354, 10000.0`,
  logs no warning (banner only) and its G-code matches Native when compared
  with the existing generator-line normalization.
- `0.5,0.2,2000\n0.4,0.1,10000` and `0.027, 0, 2000.0` each log one
  `got warnings: ` line with the invalid-values text.

No new normalization or exclusions are added.
