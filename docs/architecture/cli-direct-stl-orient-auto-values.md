# Signed automatic `--orient` values for direct STL

## Contract

For one positional STL with explicit machine/process and filament preset lists, `--slice 0` and `--outputdir`, accept any signed 32-bit `--orient` value. `0` still disables orientation and `1` still forces it. All other values use the existing automatic path for `2`, whether the option appears before or after `--slice`. Both `--orient -1` and `--orient=-1` are valid. An out-of-range value or a wholly nonnumeric argument is rejected before slicing and produces no G-code or result report.

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) registers the integer at `src/libslic3r/PrintConfig.cpp:12972–12976`. `src/libslic3r/Config.hpp:1040–1050` extracts a signed `int` and fails on overflow or missing digits. Only `0` and `1` override per-object eligibility in `src/OrcaSlicer.cpp:4973–5003`; other integers leave the automatic decision in place. The later orientation phase at `:5268–5288` precedes arrangement. This port changes option parsing and admission, not orientation or arrangement itself.

## CLI boundary

Register a value parser under the top-level `--orient` attribute in `crates/ares-cli/src/args.rs`, with `allow_negative_numbers`. Implement it in `direct_stl/orient.rs`: parse a signed 32-bit integer and return `0` or `1` unchanged, or canonical `2` otherwise. Keep the existing admission rules for all three modes, including the singleton loaded-STL restriction for `2`. Do not change the `ares slice` subcommand, saved-project or export admission, or automatic behavior for multiple inputs.

This slice covers complete decimal integer arguments. Native's acceptance of partial numeric tokens and exact invalid-option reporting are deferred parser work. In the measured invalid cases Native prints `Invalid value for option --orient`, a blank line and `setup params error`, then exits `254` on Linux (`src/libslic3r/Config.cpp:1910–1917`, `src/OrcaSlicer.cpp:1329–1333`). Keep Clap's exit `2` and diagnostics; do not add a special case for this option.

## Witness and controls

Use the centered Ender-3 asymmetric tetrahedron fixture from [direct STL orientation](cli-direct-stl-orient.md) with `--arrange 0`. In both official and seeded lanes, compare Native `--orient 2` against `3` and `255` in both positions, as well as `-1`, `=-1`, `256`, `-2147483648` and `2147483647`. Each must succeed with the same inventory, complete banner-normalized G-code, and complete timing-normalized result report. Run Ares with identical argv and compare against the corresponding Native output. Keep the omission, disable, force, and canonical-auto controls; forced `1` changes the pose (30 layers instead of 81 in the measured fixture). For `2147483648` and a nonnumeric token, assert only rejection without slicing artifacts in both CLIs, not parity of exit status or diagnostics.
