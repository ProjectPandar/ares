# Non-BBL multi-extruder trivial filament map

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) returns a
trivial per-filament map before the filament-grouping dispatch on a non-BBL
printer with more than one physical extruder: the first filaments map to their
matching extruder and the rest to `master_extruder_id`. The same source
tolerates an `extruder_printable_height` vector shorter than the physical
extruder count when collecting height-limited geometric unprintables. Ares
rejects the five-head grouping scope, enters the automatic grouping solver for
the two-head case, and panics when indexing the single printable-height entry.

## Source and Rust boundary

Source paths start at `src/libslic3r`; Rust paths start at `crates/`.

1. `GCode/ToolOrdering.cpp:1752–1767` computes `filament_nums`,
   `extruder_nums`, `has_multiple_nozzle`, `has_multiple_extruder`, and the
   default logical nozzle list (`1901–1917`, one per physical extruder with
   `group_id` and `extruder_id` equal to the extruder index). `1770–1775`
   returns the configured Manual map when multiple nozzles are absent and
   `1778–1794` handles Nozzle Manual. `1796–1805` seeds the map with
   `master_extruder_id` and, when `has_multiple_extruder &&
   !print->is_BBL_printer()`, assigns filament `i` to extruder `i` for
   `i < filament_nums && i < extruder_nums` and returns the result before the
   grouping dispatch at `1807–1876`. `Print.cpp:3706–3743` stores that result
   for tool ordering and writes its derived extruder, volume and nozzle maps
   into the configuration for modes before Manual (`MultiNozzleUtils.cpp:319–369`,
   `Print.cpp:4661–4681`, with `filament_map_2` seeded from the same map at
   `4697–4699`). In
   `project_slice/gcode_emit/tool_ordering/filament_group/mod.rs`, `check_scope`
   returns the static scope for a non-BBL multi-extruder printer before the
   configured multiple-nozzle and TPU admission checks. In
   `options/project_variants/filament_maps.rs`, `update_static_filament_maps`
   keeps its multiple-nozzle guard for BBL printers, one physical extruder and
   the manual modes, admits non-BBL multi-extruder automatic modes, and
   publishes the trivial map through the existing non-BBL arm.
2. `PrintObject.cpp:349–382` returns early for one physical extruder
   (`351–353`), sizes `geometric_unprintables` and the exclusion-region list by
   `nozzle_diameter` (`355–358`), and applies `extruder_printable_height` by
   iterating the supplied height entries (`374–379`); the equality assert at
   `375` is compiled out in release builds. `BuildVolume.cpp:101–118` logs the
   short vector and falls back to the bed `printable_height` for missing
   entries (`118`). In
   `project_slice/gcode_emit/tool_ordering/recommend/geometry.rs`, each head
   compares its layer height against its supplied height entry or the bed
   `printable_height` fallback instead of indexing the height vector across the
   full physical head count.
3. On the base, a saved project with two `nozzle_diameter` entries and one
   `extruder_printable_height` entry (`0`) enters `check_scope`'s automatic
   branch when `extruder_max_nozzle_count` is above one and panics at
   `geometry.rs:145` indexing entry `1`. A saved project with five
   `nozzle_diameter` entries is rejected by `check_scope` because
   `matches!(nozzle_diameters, 1 | 2)` is false under configured multiple
   nozzles.

## Scope and deferred paths

The change covers non-BBL printers with more than one physical extruder and
any configured nozzle maximum above one: automatic map modes publish the
trivial extruder, nozzle and volume maps, and two-head projects with a short
`extruder_printable_height` vector slice successfully using the bed height
fallback. Both measured fixtures save plate metadata with Auto For Flush,
which overrides the project-level mode.

Deferred unchanged paths are BBL multi-extruder and single-extruder
multi-nozzle grouping, the one-nozzle-per-extruder grouping engine, Nozzle
Manual, manual-mode map publication on non-BBL multi-extruder printers,
dynamic map reorder, mixed slots, and loaded AMS tray records.

## Verification contract

Native `--export-3mf saved.3mf` resaves each tracked project in the active
reference lane, and both Native and Ares slice that saved project with the
same CLI override. Compare exit status, stderr, normalized result report,
output inventory, the config map lines, and full G-code with the generator-line
comparator.

The parity module
`crates/ares-cli/tests/orca_parity/cli_non_bbl_multi_extruder_trivial_map.rs`
is wired from `case_support.rs`; the root `orca_parity.rs` file stays
unchanged. It pins these measured Native results in both lanes:

| Project | Overrides | Result |
| --- | --- | --- |
| `timelapse-photo-head-count/left-tall-off-empty.3mf` | max nozzle count 2 | exit 0; mode Auto For Flush; map `1,2`; map_2 `0,1`; nozzle `0,1`; volume `0,0` |
| `retraction-option-values/toolchange-length-default.3mf` | max nozzle count 2 | exit 0; mode Auto For Flush; map `1,2`; map_2 `0,1`; nozzle `0,1`; volume `0,0` |
