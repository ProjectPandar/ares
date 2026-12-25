# Arachne wall parameters: a zero `min_length_factor` keeps the default

## OrcaSlicer boundary

- `src/libslic3r/Arachne/WallToolPaths.cpp:47-87`: `make_paths_params`.
  Each option is read inside `if (const auto &opt = config.option)`.
  `ConfigOptionSingle<T>::operator T()` (`Config.hpp:331`) turns that into
  a test of the value, so an option set to 0 takes the `else` branch or
  leaves the member of `WallToolPathsParams` (`WallToolPaths.hpp:28-42`)
  at its initial value.
- `WallToolPaths.cpp:703`: `min_length_factor` scales the length under
  which an odd open wall line is removed on a layer that is neither top
  nor bottom.

| Option | `WallToolPaths.cpp` | Value used for 0 | Same as computing with 0 |
| --- | --- | --- | --- |
| `min_feature_size` | `:52-53` | initial `0.f` | yes |
| `min_length_factor` | `:55-58` | `0.5f` | no |
| `initial_layer_min_bead_width`, `min_bead_width` | `:60-66` | initial `0.f` | yes |
| `wall_transition_filter_deviation` | `:68-69` | initial `0.f` | yes |
| `wall_transition_length` | `:71-72` | initial `0.f` | yes |
| `wall_maximum_resolution` | `:79-80` | initial `scaled(0.5)` | 0 is refused before slicing |
| `wall_maximum_deviation` | `:82-83` | initial `scaled(0.025)` | 0 is refused before slicing |

## Rust boundary

- `perimeters/arachne/config.rs`: `make_paths_params` passed
  `min_length_factor` through, so 0 removed no short line. It now maps 0
  to 0.5. The other rows need no change: their value for 0 is the computed
  one, or the command line refuses the value in both programs.

## Included and deferred

Included: the `min_length_factor` branch.
Deferred: upstream keeps `min_length_factor` as `float` and multiplies it
with the integer width in `float` (`:703`); Ares multiplies in `f64`. The
default 0.5 is exact in both.

Verification: `sweep_parity/large_models/arachne_zero_min_length_factor.rs`
compares the complete output for `extruder_idler.obj` with
`wall_generator=arachne` and `min_length_factor=0` against Native.
