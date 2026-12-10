# Active prime-tower footprint during saved-project arrangement

Status is closed as a setup artifact. The equal-bed, two-plate saved-project
witness is parity-equal when Ares resolves its resources through the normal
executable-relative `target/resources` link.

## Scope

The Native pin is OrcaSlicer v2.5.0-beta
`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`. The Ares base is
`5ea5129776d3593da7d26eceeb09e6a1f6c1e59f`.

The public witness is `tests/parity/validation/print-bed-two-plates.3mf`
with `--uptodate`, the Bambu machine refresh file, and `--arrange 1`. The
official and seeded parity runs execute Native before Ares. The Ares executable
uses `target/resources -> OrcaSlicer/resources`, matching the existing parity
setup.

## Original measurement and correction

The initial scratch measurement reported Native
`G1 X167.515 Y240.147 E0.7031 F3000` and Ares
`G1 X167.494 Y242.653 E0.8171 F3000`. That Ares output came from a run without
the executable-relative resources link. Its arrange-time diagnostics therefore
reported the registry fallback `filament_prime_volume = 45` and the saved map
`[1, 1]`.

With the required resources link and the tests-only tip, both engines emit the
same effective values and first tower body.

| Output | Effective `filament_prime_volume` | Effective map | First tower move |
| --- | --- | --- | --- |
| Native | `30,30` | `2,1` | `G1 X167.515 Y240.147 E0.7031 F3000` |
| Ares | `30,30` | `2,1` | `G1 X167.515 Y240.147 E0.7031 F3000` |

The earlier `25.156854` versus `26.156854` footprint calculation was therefore
caused by missing Ares resources. It does not justify a production change.

## Existing source boundary

Native's footprint and arrangement producers are
`src/slic3r/GUI/PartPlate.cpp:3974-4025` and `:4057-4138`,
`src/libslic3r/GCode/WipeTowerEstimate.cpp:86-245`,
`src/libslic3r/GCode/WipeTower.cpp:1763-1826`, and
`src/OrcaSlicer.cpp:5398-5619`.

Ares counterparts are
`crates/ares-core/src/plater/arrange_job.rs`,
`crates/ares-core/src/plater/arrange_job/wipe_tower.rs`,
`crates/ares-core/src/plater/plate_list/wipe_tower.rs`, and
`crates/ares-core/src/project_slice/gcode_emit/wipe_tower/estimate/footprint.rs`.
The sources are retained for future attribution only. No production source
change belongs to this candidate.

## Coverage

The tests-only commit adds
`equal_bed_two_plate_arrange_on_matches_native_tower_footprint` to
`crates/ares-cli/tests/orca_parity/runner/active_tower_relocation.rs` and
registers it in `runner/test_modules.rs`. It compares the first tower-body
section through the normal saved-project CLI path in both parity lanes.

The fixture's `--arrange 0` Native invocation returns status `206`. Ares's
behavior under the normal resources setup is a separate rejection contract, so
it is not retained as a parity assertion in the tests-only commit.

## Deferred case

The one-plate `M625` versus `M622.1 S1` observation remains a separate candidate.
The next premise covers Native behavior when a key is absent from an
`--uptodate-settings` file, with Native-first official and seeded runs.
