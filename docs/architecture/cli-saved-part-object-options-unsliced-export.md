# Per-object/per-part config keys in saved unsliced 3MF export

## Boundary

OrcaSlicer v2.5.0. The 3MF exporter writes each object's own config
keys (`src/libslic3r/Format/bbs_3mf.cpp:8324-8326`, iterating
`obj->config.keys()`) and each volume's own config keys
(`bbs_3mf.cpp:8395-8400`, iterating `volume->config.keys()`), with
values from `opt_serialize` — the typed value re-serialized, never
the loaded text. `DynamicConfig::keys()` walks the underlying
`std::map` (`src/libslic3r/Config.hpp:3119`;
`src/libslic3r/Config.cpp:1923-1931`), so keys are emitted in
alphabetical order and a duplicated key keeps its last loaded
value. The per-type serialize forms are the
`ConfigOption*::serialize` members (e.g. floats joined on commas
with `nil` for null elements at `Config.hpp:909-918`, percent
appending `%` at `:1253-1260`, float-or-percent vectors at
`:1434-1444` and `:1488-1498`). On load the importer erases the
`extruder` key of a sole volume (`bbs_3mf.cpp:2387-2389`), so that
key is written only where the volume still carries it.

On the unsliced `--export-3mf` route Ares drops every such key
except `extruder`: the ordinary branch of `saved_part` emits only
the loaded extruder override
(`crates/ares-core/src/project/export/geometry/saved_part.rs:51-57`),
the saved object metadata is a hardcoded single `extruder` entry
(`crates/ares-core/src/project/export/saved.rs:149-160`), and the
build-transform gate admits non-`extruder` options on neither route
(`crates/ares-core/src/project/export/saved/transform.rs:26-36,50-56`;
the gate is consulted only for non-translation instances at
`export/saved/instances.rs:14-18`). Translation-only projects
therefore export successfully with the keys silently dropped —
exit 0, archive differing in `Metadata/model_settings.config`
alone — while affine instances carrying options are refused
outright, although Native round-trips both unchanged.

Below the writers everything needed already exists. The loader
parses known option keys into the typed region/object overrides
and retains the `(key, value)` pairs as loaded
(`crates/ares-core/src/options/model_config_deserialize.rs:58-60`;
`project/model_settings/part_metadata.rs:71-77`;
`project/model_settings/object_metadata.rs:38`). The typed values
serialize through the existing `ConfigOption::serialize` port
(`crates/ares-core/src/options/config_export/value.rs:45`
`serialize_config_value`, whose token forms are documented at
`crates/ares-core/src/options/encode.rs:1-11` per `Config.hpp`
kind), and the non-ordinary branch of `saved_part` already emits
config metadata for its volumes (`saved_part.rs:39-46`).

## GUI reachability of the measured shapes

Per-object and per-part print settings are routine GUI state: the
object-settings dialog copies every print-config key that differs
from the edited preset into the selected object/volume config
(`src/slic3r/GUI/GUI_ObjectSettings.cpp:324-336`
`add_missed_options`), and the settings pages feeding it include
e.g. `wall_loops` (`Tab.cpp:3157`, `:3780`). Changing walls, shells
or infill for one part or one object and saving writes exactly the
metadata keys measured here. The test seeds insert those keys at
archive level — the archive image of the GUI action — and every
measured input is Native-round-tripped before Ares sees it, except
the non-canonical-spelling witness described below.

## Written values are re-serialized, not retained text

Emission must not write the loaded strings. The retained pairs are
the loaded text, where upstream `opt_serialize` renders the typed
value (`bbs_3mf.cpp:8399`): a stored `wall_loops` of `03` is
written back as `3`, a stored `bridge_flow` of `1.00` as `1`, a
stored `sparse_infill_density` of `20.0%` as `20%`, a stored
`print_extruder_id` of `01,002` as `1,2` (all measured against
Native). The decode-then-encode text route
(`options/decode.rs`/`options/encode.rs`) cannot carry this alone:
its `FloatsOrPercents` arm rejects `nil` elements
(`options/decode.rs:306-320`) that Native itself writes for
nullable float-or-percent lists (measured: `150%` lists and a bare
`nil` survive a Native round-trip). The typed route has no such
gap: the loader already parsed each retained key into its typed
override field, and serializing those fields through
`serialize_config_value` reproduces `opt_serialize` for every kind
the overrides hold — scalars, percents (with `%`), float-or-percent
values, and the nullable vectors including `nil` elements. A
serialization failure on any field is an export error, never a
fall back to the retained string.

One witness therefore feeds a hand-built archive with
non-canonical spellings (`03`, `1.00`, `20.0%`, `01,002`, `0.20`,
`25.0`, `150.0%`, bare `nil` lists) to both executables: Native
re-saves it in canonical form as the oracle, and Ares must produce
the same archive from the same non-canonical input. Every spelling
in the witness is one the Ares loader's typed parse already
accepts; bool spellings beyond `0`/`1` are not (see Deferred).

## Included

- `saved_part` emits the volume's typed config map — every
  `RegionOptionOverrides` field present on the volume, sorted by
  key, values from `serialize_config_value` — on the ordinary
  branch, replacing the extruder-only emission. The `extruder`
  entry comes from the same typed map, so the sole-volume erasure
  (`load/assemble/volumes.rs:74-76`) is respected by construction.
  The non-ordinary branch switches from the retained strings to
  the same typed map.
- The saved object record emits the object's typed config map —
  object overrides plus region overrides merged by key — with the
  existing computed `extruder` value merged into the same sorted
  map, replacing the hardcoded single entry.
- The build-transform gate admits options on the unsliced route
  (`options_admitted` and `supported_options` unsliced arms), so
  affine instances carrying config keys export instead of refusing
  with `saved model metadata or transforms`. The sliced-route arms
  are unchanged; sliced archives benefit from the shared
  `saved_part` emission for the shapes they already admit.
- No loader change, no sharing-plan change: config keys are
  per-volume/per-object metadata, and the sharing plan is keyed by
  mesh identity (`bbs_3mf.cpp:7372`), unaffected by config.

The Rust destination is a `serialized_options` enumeration on
`RegionOptionOverrides` (`options/region_options/overrides.rs`,
generated over the same field macro that declares the struct) and
on `ObjectOptionOverrides` (`options/object_options.rs`), consumed
by `saved_part` and the saved object construction. Existing Ares
scaffolding reused as-is: the typed override fields and their
parse at load, the `serialize_config_value` machinery, and the
record layout in `export/xml.rs:155-166` (config keys already sit
where upstream writes them, after the source metadata and before
`mesh_stat`).

## Deferred

- Bool spellings beyond `0`/`1` at load: Native warns and falls
  back to `0` for values such as `true` or `2`, where the Ares
  typed bool parse rejects the project. Pre-existing load
  divergence, independent of emission; the witness uses only
  spellings both parsers accept.
- Sliced-route affine admission for objects carrying options: the
  sliced gate arms stay as they are in this slice.
- The generic (non-saved) scene writer still emits retained option
  strings for placed files; only the saved route switches to typed
  emission here.
- Texture displacement, parametric shapes and precise-seam volumes
  (no loader storage today), `paint_supports` on the unsliced route
  and the retained-settings `project_settings.config` refresh
  remain deferred untouched.

## Public verification

Spec-paired parity tests, Native-generated inputs at test time (no
committed Native output): unsliced whole-archive matches for a
part-level option, both-parts and multipart options, an
object-level option, a two-key alphabetical emission, and the
non-canonical-spelling witness (hand-built spelling archive
against the Native re-save oracle), in both lanes. Failing-first
on the final tests content in both lanes; the code commit touches
no test files. The `export_3mf`, unsliced-saved and
`export_3mf_sliced` cohorts show zero pass-to-fail transitions
against the base in both lanes, with formatting, native and wasm
clippy, and the MSVC `ares-cli` clippy target run at the tip.
