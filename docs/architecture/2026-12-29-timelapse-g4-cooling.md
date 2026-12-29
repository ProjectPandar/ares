# Timelapse G4 cooling time parity

OrcaSlicer's layer cooling buffer parses `G4` wait lines at
`CoolingBuffer.cpp:562-566` (v2.5.0/v2.5.5) and
`atof_decimal_point` (`LocalesUtils.cpp:95-106`):

```cpp
size_t pos_S = sline.find('S', 3);
size_t pos_P = sline.find('P', 3);
line.time = line.time_max = float(
    (pos_S > 0) ? atof_decimal_point(sline.c_str() + pos_S + 1) :
    (pos_P > 0) ? atof_decimal_point(sline.c_str() + pos_P + 1) * 0.001 : 0.);
```

`std::string::find` returns `npos` when the letter is absent, and `npos > 0`
is always true. The `P` branch is therefore dead: a `G4 P100` wait contributes
zero cooling time, a `G4 S0.5` wait contributes 0.5 s, and an `S` anywhere
after column 3 wins. The G-code processor (`process_G4`, `GCodeProcessor.cpp`)
still counts both `S` seconds and `P` milliseconds in the print-time estimate,
so the original keeps the reported time while the cooling pass ignores `P`
dwell.

The timelapse snippet is inserted in `process_layer` (traditional and inline
paths) or at the layer change, before the layer enters the cooling filter in
both programs; Ares' layer pipeline likewise sends the snippet in the Stage 1
layer bytes before `CoolingStage`. The divergence was in Ares'
`cooling/feedrate/parse.rs`, which ported the intended `S`-then-`P` priority
and therefore slowed layers containing `G4 P100` less than Native. Match the
upstream sentinel behavior for every rendered timelapse snippet (P-only, S,
both, and no time word). The G-code processor time estimate is unchanged.

The cooling parser uses the shared `project::numeric::atof_decimal_point`
double-prefix port, converts to f32, and covers `G4 P100`, `G4 S0.5`,
`G4 S+0.5`, and `G4 P100 S` in the parity tests. The axis-word loop keeps the
existing bounded f32 scanner because it avoids UTF-8/string conversion per
word.
