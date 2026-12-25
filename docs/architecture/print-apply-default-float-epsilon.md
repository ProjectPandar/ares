# Print::apply default float tolerance

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`).

## Upstream behaviour

- `Print::apply` (`Print.cpp:2599-2603`) starts from option defaults and applies only keys reported
  by `ConfigBase::diff()`.
- `ConfigOptionFloat`, `ConfigOptionPercent`, `ConfigOptionFloatOrPercent`, and nullable float /
  percent vectors compare equal within `EPSILON = 1e-4`
  (`Config.hpp:62,834,856-862,985-995,1356`). Values closer than `EPSILON` to the option default
  therefore keep the exact default value during slicing (for example `layer_height = 0.2000004`
  slices at `0.2`), while plain non-nullable float vectors such as `filament_diameter` compare
  exactly.
- The exported G-code config block writes the given config tokens, not the snapped default tokens,
  unless a later filament-map refresh replaces the value.

## Port

| Upstream | Ares |
| --- | --- |
| `ConfigOption*` `EPSILON` equality in `Print::apply` | `options::default_tolerance::keep_print_defaults` |
| Preserving given tokens in G-code config block | `options::default_tolerance::restore_given`, `options::config_export::writer` |
| Effective-config phase application | `project::effective_config::phases` |

## Scope

- Included: scalar float, percent, float-or-percent, and nullable float/percent vectors in printer,
  process, and filament option groups; exact comparison for plain float vectors; preserving given
  tokens on G-code config export.
- Deferred: object-level modifier overrides already apply through their own config diff.
