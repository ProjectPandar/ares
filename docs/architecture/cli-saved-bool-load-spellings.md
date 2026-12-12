# Bool load spellings in per-object/per-part model config

## Boundary

OrcaSlicer v2.5.0. Loading a 3MF applies every object and volume
config entry through `ConfigBase::set_deserialize`
(`src/libslic3r/Format/bbs_3mf.cpp:2280` object config,
`:5459`/`:5639` volume config), which reaches the single
substitution site `ConfigBase::set_deserialize_raw`
(`src/libslic3r/Config.cpp:630`):

- Vector bools take the dedicated branch (`Config.cpp:668-681`):
  `deserialize_with_substitutions` (`Config.hpp:2016-2045`) with
  `DefaultsToTrue` exactly when the option's default vector is a
  single `1`. Per trimmed element, `nil` (nullable only), `1` and
  `0` pass through; an enum-like element (`Config.hpp:107-116`)
  becomes `enum_looks_like_true_value(element) || DefaultsToTrue`
  (`Config.hpp:118-121`: trimmed `enabled`/`on`, case-insensitive);
  anything else fails.
- A scalar bool whose `ConfigOptionBool::deserialize` fails
  (`Config.hpp:1927-1947`: first comma element, trimmed, must be
  `1` or `0`) falls into the shared fallback (`Config.cpp:690-694`)
  and takes `enum_looks_like_true_value` of the whole string.

Ares implements that substitution for the embedded
project-settings wire only
(`crates/ares-core/src/options/json_deserialize/substitutions.rs`
`normalize_unknown_wire_substitutions`). The per-object/per-part
model-config path (`options/model_config_deserialize.rs`)
deserializes straight into the typed overrides and the retained
options with no substitution, so every non-`0`/`1` spelling is
rejected (`options/decode.rs` `bool_element`: "expected Orca
boolean 0 or 1") where Native warns, substitutes and loads.

## Included

- One substitution implementation: the scalar and vector bool
  rules live in the existing substitution module and are shared
  by both load paths. The embedded-settings path keeps recording
  `ConfigSubstitution`s through `normalize_unknown_wire_substitutions`;
  the model-config path calls the same per-value substitution at
  its single deserialize boundary
  (`deserialize_model_field`), before typed assignment and before
  the retained `(target, value)` pair is returned, so the typed
  override and the re-emitted archive both carry the substituted
  `0`/`1` wire. No second copy of the true-like, enum-like or
  default-vector rules.
- Scalar rule: unchanged wire when the first comma element
  trimmed is `0`/`1`; otherwise the whole wire becomes `1` iff
  true-like, else `0` (so `true`, `yes`, `2`, `enabled,0` and
  `on,1` all become `0`, and `on`/`enabled`/`ON` become `1`).
- Vector rule: per element as upstream above, with the
  defaults-to-true verdict derived from the option definition's
  default wire (a single `1` element). An element that is neither
  `0`/`1`/`nil` nor enum-like leaves the wire untouched, so the
  existing rejection fires exactly as today (Native rejects `2`
  in a bool vector too).
- No writer, mesh-sharing or inspection change: the writers
  already re-emit the retained/typed values, and mesh identity
  does not include config values.
- CLI intake is not touched: it enters configuration through a
  different path with its own spelling rule and never reaches the
  model-config deserialize boundary.

## Test inputs

These spellings cannot come from a Native writer: the GUI and
Native serialize bools as `0`/`1`, so no Native-written 3MF
carries `on` or `yes` in a bool entry. Each witness therefore
starts from a tracked Native-written project fixture and makes
one targeted attribute edit to `Metadata/model_settings.config`
inside the test (the same rationale as the preceding plain-3MF
saved-export slices), then runs the identical `--arrange 0
--export-3mf` argv through Native and Ares. The `0`/`1` controls
use the unedited fixture byte-equal through both binaries.

## Deferred

- Enum and enum-vector substitution on the model-config path
  (the embedded-settings path already substitutes those; the
  model path is not in this slice).
- Texture displacement, parametric shapes and precise-seam
  volumes (no loader storage today), sliced fuzzy skin (bounded
  slice-pipeline admission), `paint_supports` on the unsliced
  route (held), and the retained-settings
  `project_settings.config` refresh (held).
