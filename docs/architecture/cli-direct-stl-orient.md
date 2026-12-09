# Auto Orient for direct single-STL slicing

## Scope

Support `--orient 1` and `--orient 0` when slicing one STL through
`ares --slice ... --outputdir ...` with loaded settings and filament presets.
This route must not require `--export-3mf` to accept either value. Omission and
`--orient 0` leave the model unchanged by Auto Orient. `--orient 1` runs Auto
Orient on the imported object.

Multi-input jobs, other orient values, other input formats, project export,
saved projects, and the `ares slice` subcommand are outside this change.

## Native behavior and order

References are to OrcaSlicer 2.5.0 at
`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`.
`libslic3r/PrintConfig.cpp:12972–12976` defines the integer option.
`OrcaSlicer.cpp:4973–5003` records orientation eligibility for each object in
the transform loop. It does not orient the mesh at that point. Ground-face
options lay the instances on the selected face during that same loop
(`OrcaSlicer.cpp:5084–5136`). After the loop, the CLI calls
`orientation::orient(ModelObject*)` on eligible objects
(`OrcaSlicer.cpp:5266–5288`), before the final arrangement phase
(`OrcaSlicer.cpp:5343–5346,5619`), regardless of `--orient`'s position relative
to a ground-face flag. Disabling Auto Orient does not disable ground-face
transforms.

The call uses the FFF `AutoOrienter` in `libslic3r/Orient.cpp`, not the SLA
orienter or the GUI instance overload. The object overload
(`Orient.cpp:625–636`) scores `ModelObject::mesh()`, computes the rotation
from the selected direction to `+Z`, rotates the object, and ensures bed
contact.

## Ares integration boundary

Use the existing [AutoOrienter port](auto-orientation-spec.md). The loaded
settings API already exposes `LoadSettingsSliceRequest::orient`.
`project_slice/profile_entry.rs::load_profile_slice` uses that setting to
call `plater/auto_orient/project.rs::apply_cli_orientation`, which scores the
transformed object mesh and applies the rotation and bed drop through
`project/domain/auto_orient.rs::apply_object_orientation`. Reuse this object
path; do not implement new scoring or rotate the raw STL as a substitute.

Enable the operation on the direct STL slice request only for the explicit
force case. Score the object after import and any ground-face transform.
Apply final arrangement, when requested, to the oriented object rather than
packing its earlier footprint. `--arrange 0` does not suppress orientation.
Preserve the existing slice report and output publication paths.

## Witness and controls

Use the asymmetric tetrahedron from the fresh-STL orientation test, with
vertices `(0,0,0)`, `(11,0,0)`, `(1,7,0)`, and `(2,1,17)` in millimeters.
Supply explicit Ender-3 machine, process, and filament presets, center the
printable area at the origin (`[-110,110]` mm on each axis), and use
`--arrange 0 --slice 0 --outputdir out` to isolate the orientation operation.

Run omitted, `--orient 0`, and `--orient 1` against both official and seeded
Native. All three must succeed and yield `plate_1.gcode` and `result.json`.
In Native, omitted and `--orient 0` produce the same output (81 layers,
17.00 mm maximum Z) and `--orient 1` changes it (30 layers, 6.20 mm maximum
Z). Compare exit status, output inventory, reports under the existing timing
normalization, and complete ordered G-code under the existing generator
normalization. The height and layer count distinguish the witness but do
not replace the full stream comparison.
