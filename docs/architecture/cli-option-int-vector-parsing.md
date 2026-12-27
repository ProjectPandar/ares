# CLI Option Integer Vector Parsing

## Upstream Source Boundary
- `OrcaSlicer/src/libslic3r/Config.hpp:1116-1139` (`ConfigOptionIntsTempl::deserialize`): splits each operand with `std::getline(..., ',')`, trims whitespace, throws on `nil` for non-nullable vectors, and reads a leading signed decimal prefix with failed extraction yielding `0`.
- `OrcaSlicer/src/libslic3r/Config.hpp:1040-1050` (`ConfigOptionInt::deserialize`): scalar integer extraction accepts a leading signed decimal prefix and rejects missing/overflowing digits.
- `OrcaSlicer/src/libslic3r/Config.cpp:1784-1919` (`DynamicConfig::read_cli`): repeated vector operands are appended in argv order; scalar operands keep the last value.
- `OrcaSlicer.cpp:1383, 1671-1672, 6396-6397`: consumes `skip_objects`, `clone_objects`, `load_filament_ids` (integer vectors) and `mstpp` (scalar integer).

## Rust Destination Boundary
- `crates/ares-cli/src/args/cli_int_lists.rs`: `ConfigOptionInts::deserialize`-style list parsing (`cli_int_vector_element`) and scalar `ConfigOptionInt::deserialize` parsing (`scalar_int_prefix`).
- `crates/ares-cli/src/args.rs` and `crates/ares-cli/src/args/slice_args.rs`: capture raw occurrences for `--skip-objects`, `--clone-objects`, `--load-filament-ids` and resolve them into the existing `i32` fields before route admission; parse `--mstpp` through the scalar prefix parser.

## Included and Deferred Behavior
- **Included:** trailing commas ignored, surrounding whitespace trimmed, malformed non-empty integer tokens coerced to `0`, empty operands contributing no elements, and repeated occurrences appended in argv order.
- **Deferred:** leading or middle empty integer elements (Native reads an uninitialized `int`, ARD-0128) remain deterministic invalid-value refusals instead of porting stack garbage.
