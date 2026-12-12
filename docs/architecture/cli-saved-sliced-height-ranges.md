# Saved sliced export with height-range modifiers

## Boundary

Upstream `bbs_3mf.cpp` stores per-object height-range modifiers as
`Metadata/layer_config_ranges.xml`: the importer extracts the member
(`:240` path constant, `:2020-2022`, loader `:3053-3110`), assigns each
object's ranges (`:2235-2238`), and the exporter regenerates the member
from model state in `_add_layer_config_ranges_file_to_archive`
(`:7994-8048`, called at `:6711` between the CAD-recipe and brim-ear
members). Slicing consumes the ranges in `PrintApply.cpp:342-395,958-1027`.

This slice ports that writer onto the saved sliced route. The Ares
destination is `crates/ares-core/src/project/layer_config_ranges.rs`
(loaded range model) written through the existing stored-members seam
(`project/export/sliced.rs` `PackageOptions.stored_members`, fed by
`layer_height_profiles::stored_members`), which already emits members
before the project settings (`bbs_3mf.cpp:6690,6716`).

## Included behaviour

- A saved project whose objects carry layer config ranges slices with
  `--slice 1 --arrange 0 --export-3mf` instead of refusing: the member is
  admitted on the full sliced route (it is regenerated from loaded model
  state, like `slice_info.config`, so it leaves the additional-members
  set at `project/export/saved.rs` and never reaches the
  `saved_assets.rs` refusal).
- The member is regenerated per `_add_layer_config_ranges_file_to_archive`:
  one `<object id="N">` per object holding ranges, N the 1-based model
  object ordinal (`:8001-8003`, not the 3MF object id); one `<range>`
  per range in loaded order with `min_z`/`max_z` attributes; one
  `<option opt_key="...">value</option>` per option in
  `DynamicConfig::keys()` order (`Config.cpp:1923-1929` iterates
  `options`, a `std::map` at `Config.hpp:3119` — alphabetical). The
  loaded object stores `layer_height` separately from the region
  overrides (`layer_config_ranges.rs` decode); the writer merges both
  into the single alphabetical key sequence upstream has.
- Values serialize per upstream `ConfigOption::serialize`, through the
  existing config-export serializer port (`serialize_config_value`):
  floating-point values through `std::ostringstream` default formatting
  (`Config.hpp:837`, `:1372` — six significant digits, `%` suffix for
  percents), ints decimal, bools as `0`/`1`, enums by name (`:2106`),
  vectors comma-joined (`:909`, `:2244`), string vectors through
  `escape_strings_cstyle` (`Config.hpp:1189-1208`), nullable nil as
  `nil` (`:974-982`). The range bounds are ptree
  attribute doubles, which keep full precision (`0.3` writes as
  `0.29999999999999999` in the measured Native output); that formatting
  is ported separately from option values.
- Document shape: `pt::write_xml` output (`:8032`) followed by the
  beautification replacements (`:8035-8042`): newline indents of one
  space per level for `object`/`range`/`option` and their closers, and
  a final `><` -> `>\n<` pass. No trailing newline (measured Native
  bytes end at `</objects>`).
- Empty guard (`:8044`): when no object carries ranges (or every range
  serializes empty), no member is written.
- Member position: stored members are written in upstream call order —
  layer-height profile, then layer config ranges, then brim ear points
  (`bbs_3mf.cpp:6691-6718`) — i.e. ranges slot between the two existing
  stored members, all before `Metadata/project_settings.config`.

## Deferred

- Unsliced saved export of ranges: `scene.rs` still refuses layer
  ranges; that route is a separate slice.
- Raw-byte carry of the input member: upstream regenerates from model
  state, and so does this port.
- Ranges on objects past the first, multi-plate selection interplay,
  and range options whose upstream serialize kind has no Ares value
  producer yet: writer formats the value kinds the loaded model can
  hold; unmeasured kinds stay out until a witness needs them.
- The downstream mixed height/no-height range gates
  (`project_slice/capabilities.rs`, `raw_intersections.rs`) keep their
  current behaviour; no new refusal tests are added for them.

## Verification

Whole-archive comparison against Native in both lanes on the tracked
`tests/parity/object-layer-ranges/` fixtures: `modifier-range.3mf`
(one range, `layer_height` + `outer_wall_speed`) resaved through Native
unsliced export so the measured input is Native-written, then sliced
`--slice 1 --arrange 0 --export-3mf`; plus the `modifier-baseline.3mf`
control (no ranges member). Native exits 0 with a 14-member archive
holding the regenerated member; Ares at base exits 243
`additional saved archive members`. The `saved sliced` cohort runs at
tip vs base in both lanes with zero pass-to-fail.
