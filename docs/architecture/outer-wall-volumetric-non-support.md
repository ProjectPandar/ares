# Outer-wall volumetric speed placeholder from the non-support filament

The persistent placeholder parser carries one
`outer_wall_volumetric_speed` value, installed at print start from
the **initial non-support filament** (`GCode.cpp:4059-4062`):

```cpp
float outer_wall_volumetric_speed = get_outer_wall_volumetric_speed(m_config, print, initial_non_support_extruder_id,
                                                                    (int) get_filament_config_index((int) initial_non_support_extruder_id),
                                                                    get_extruder_id(initial_non_support_extruder_id));
```

`get_outer_wall_volumetric_speed` (`GCode.cpp:760-774`) computes
`outer_wall_speed * flow` for that filament's extruder column and
caps it at `filament_max_volumetric_speed.get_at(filament_variant_idx)`,
where the variant index comes from `get_filament_config_index`
(`GCode.cpp:5067-5075`) -> `Print::get_filament_config_indx`
(`Print.cpp:5074-5077`) -> `get_config_index_base`
(`PrintConfig.cpp:833-838`) over `filament_extruder_variant` /
`filament_self_index`, with the static identity fallback when no
layered nozzle-group result is published (`Print.cpp:5125-5126`).

Ares installs the placeholder in `insert_outer_wall_volumetric_speed`
(`placeholders.rs:308-341`) but hardcodes filament 0: the physical
extruder comes from `mapped_extruder_id(full, 0)` and the cap from
`filament_max_volumetric_speed.first()`. That coincides with upstream
only when the first filament is the initial non-support filament.
When filament 0 is a support filament, the machine-start template's
`outer_wall_volumetric_speed` expressions (nozzle-load line and the
extruder-calibration block) render the wrong feedrates — on the
flipped-support witness below, `F6033.27` against Native `F2400`
(uncapped 15.0833 against the non-support cap 6).

Fix: thread the already-computed non-support filament
(`InitialFilaments::non_support()`, the port of
`ToolOrdering::cal_non_support_filaments`) through `base_config`
into `insert_outer_wall_volumetric_speed`, and select the cap column
with a filament-side port of `get_filament_config_index` beside the
existing nozzle-side `nozzle_config_index`
(`project/effective_config/nozzle.rs`): identity without a nozzle
assignment publication, otherwise the assignment's variant string
searched over `filament_extruder_variant` / `filament_self_index`
with id `filament + 1`. The flow build and line-width selection are
unchanged. This slice is a rewrite of `GCode.cpp:4059-4062` into that
existing destination boundary; included behaviour is exactly the
placeholder's filament/variant/extruder selection. Deferred: the
per-toolchange tower dynamic-config insertion of the same name
(`wipe_tower/type1/dynamic.rs`, upstream `GCode.cpp:11212-11219`),
which this slice does not re-witness, and any line-width
absolute-value resolution differences that no witness exhibits.

Witness: `tests/parity/bbl-type1-tower/support-caps-flipped.3mf`,
the tracked support-caps project with `filament_is_support=["1","0"]`,
resaved through official Native (`--export-3mf`). Native resave byte
order is not deterministic (object order in
`Metadata/model_settings.config` varies between runs and lanes), so
the fixture is frozen by its sha256
`01c620996e489f3b5200d96901b805223bbcf14ad2b16815056d65e608e4d557`
like every tracked fixture. Whole-G-code comparison through the
live CLI/API seam in both Native lanes: the flipped fixture fails
before this fix (first body difference at the nozzle-load line) and
matches after; the tracked support-caps controls pass throughout.
