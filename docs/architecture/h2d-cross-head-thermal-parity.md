# H2D cross-head timing and thermal commands

## Upstream behavior

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) exports model time and `M73` progress from `GCode/GCodeProcessor.cpp:1300–1311,1462–1471`. Its preheat injector derives the target from the incoming filament's nozzle temperature and `filament_preheat_temperature_delta` (`:2154–2193`). It uses the heating and cooling rates to locate and bound the transitions (`:2332–2333,2379–2425`). Ares applies those behaviors in `project_slice/gcode_emit/processor/export_stream.rs` and `processor/pre_heating/injector.rs`.

The Type1 tower-return branch reads `gcode_last_pos` after parsing `change_filament_gcode` into an uninitialized vector (`GCode.cpp:1521–1538`). The parser only assigns axes present in the expanded motion commands (`GCode/GCodeProcessor.cpp:4331–4393`). The H2D cross-head template leaves X unset on the exercised branch. Following [the Type1 tower-return decision](2026-10-30-tower-return-travel-uninitialized-read.md), the parity input ends the change script with an explicit XY move. Both slicers then calculate the tower return from a defined start position.

## Public comparison

Reuse the synthetic H2D cross-head project with the prime tower enabled. Compare the complete ordered G-code from the public API and CLI against Native for both the full machine scripts and simplified start, layer-change and end scripts. The comparison covers model time and `M73` placement.

On the full-script project, change one thermal option per comparison. A positive preheat delta lowers the incoming preheat target. Slower cooling raises the initial pre-cool target for the idle head. Faster heating moves the preheat closer to the cross-head change while retaining the target. Each test checks that Native exhibits the expected effect and compares the whole stream for the control and variant.
