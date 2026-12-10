# Belt spiral vase admission by Native conditions

## Decision

Replace Ares's configured logical filament count refusal for belt spiral vase
mode with Native's actual validation boundary. In
`crates/ares-core/src/project_slice/belt.rs`, remove only `slots != 1` from
the `spiral_mode` condition. Keep the `enable_support` arm unchanged in this
slice.

The existing condition is:

```rust
if slots != 1 || objects.clone().any(|object| object.object.enable_support.0) {
    return Err(unsupported("spiral_mode"));
}
```

The resulting support arm still refuses enabled support before spiral
validation. This is intentional: the accepted premise measured configured
unused slots, not spiral vase plus support. Support plus belt spiral is the
next premise.

## Native boundary

Pinned Native OrcaSlicer v2.5.0 is
`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.

`src/libslic3r/Print.cpp:2324–2347` validates spiral vase after the belt brim
check. It rejects:

- more than one applied copy when the sequence is not By Object
  (`:2324–2333`),
- a used mixed/virtual material (`:2335–2340`), and
- incompatible material regions in the applied object (`:2342–2347`).

It does not reject an object using one filament merely because additional
filament slots are configured on the printer. `src/libslic3r/Print.cpp:689–713`
and `PrintRegion.cpp:79–117` collect the actual region/volume extruders; an
unused configured slot is not object material use. Native's later spiral
checks and generator remain unchanged.

The belt validation order is also part of the contract. The brim warning stays
before the spiral vase checks (`Print.cpp:2153–2162` and `:12555–12585`), so an
active brim retains Native's diagnostic and priority. The applied-copy check
stays in `print/validate.rs::validate_spiral_copies`, which counts resolved
applied print-object instances rather than raw model XML instances.

## GUI reachability and scope

Spiral vase mode is exposed in the process Special mode group
(`src/slic3r/GUI/Tab.cpp:3459–3461`). Users can add configured filaments with
the sidebar action (`Plater.cpp:15223–15225`) and assign a model or volume to
a filament through the Change Filament menu
(`GUI_Factories.cpp:1124–1181,2555–2637`, applied by
`GUI_ObjectList.cpp:6895–6908`). A single object can therefore use slot 1,
2, 3, or 4 while other configured slots remain unused.

The measured implementation scope is one printable object, one applied copy,
By Layer, one used material, no brim, no support, no purge, and a valid X/+45°
belt transform. It covers two through four configured slots and selected
slots 1, 2, 3, and 4. Spiral-disabled and single-slot controls remain in the
parity matrix.

Do not change support admission, brim admission, mixed-material validation,
material-region validation, By Object behavior, copy counting, or spiral
motion/G-code generation.

## Parity contract

Add public API and CLI parity witnesses against Native for the multi-slot vase
cases and controls. Compare complete ordered G-code after removing only the
generator banner. In Official and Seeded, Native runs must precede Ares runs.
Retain Native rejection witnesses for active brim and multiple applied copies;
compare their status, diagnostic, validation report, and no-G-code behavior.

## Sources

- `OrcaSlicer/src/libslic3r/Print.cpp:2153–2162,2324–2347`
- `OrcaSlicer/src/libslic3r/PrintRegion.cpp:79–117`
- `OrcaSlicer/src/libslic3r/PrintConfig.cpp:12555–12585`
- `OrcaSlicer/src/slic3r/GUI/Tab.cpp:3459–3461`
- `OrcaSlicer/src/slic3r/GUI/Plater.cpp:15223–15225`
- `OrcaSlicer/src/slic3r/GUI/GUI_Factories.cpp:1124–1181,2555–2637`
- `OrcaSlicer/src/slic3r/GUI/GUI_ObjectList.cpp:6895–6908`
- `crates/ares-core/src/project_slice/belt.rs:202–215`
- `crates/ares-core/src/print/validate.rs:162–184`
