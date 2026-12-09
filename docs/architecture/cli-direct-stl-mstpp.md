# Direct STL per-plate slicing time limit

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) declares `mstpp` as a signed integer action in `src/libslic3r/PrintConfig.cpp:12816–12821`. The CLI accepts both `--mstpp=-1` and `--mstpp -1`. `Config.cpp:1816–1820,1847–1869,1910–1918` parses both forms and records each option at its first occurrence. `OrcaSlicer.cpp:8222–8226` preserves that action order. The limit starts at zero; the `mstpp` action sets it for subsequent actions (`OrcaSlicer.cpp:6289–6297,6396–6397,6441–6444`). An omitted limit or one placed after `--slice` does not constrain that slice. An explicit zero disables the check.

## Slice and report boundary

Port this action on the top-level single-STL slice route in `ares-cli`. Use the order of the CLI actions, before any slicing starts, to select the effective limit. Measure wall-clock time as the difference between whole-second UTC samples taken before plate processing and after G-code export, following `OrcaSlicer.cpp:6533–6534,7186–7194,7259–7265`. For a nonzero limit, report failure only if elapsed seconds exceed the signed limit. This is a post-export check, not a watchdog. It must not remove G-code or run later actions after a failure.

`CLI_SLICING_TIME_EXCEEDS_LIMIT` is `-58` (`src/libslic3r/Utils.hpp:79`). Native exits `198` on Linux and reports the one-based plate index with `Slicing time of a certain plate exceeds the limit. Please simplify the model or use a larger slicing layer height.` The completed plate remains in `sliced_plates`, with `sliced_time` and `warning_message` set. The warning takes the form `plate 1's slice time <seconds> exceeds the limit <limit>, return error.` Native also writes it to the diagnostic file sink (`OrcaSlicer.cpp:7266–7271`). With an explicit output directory, the already-exported `plate_1.gcode` remains alongside `result.json`.

## Verification

Run Native first in official and seeded profiles. On the retained-placement STL fixture with explicit presets and `--slice 0`, verify omission, zero before slicing, and both spellings of `-1` before and after slicing. Successful cases match the inventory, normalized report, and complete normalized G-code of omission. The failure cases compare exit, inventory, stable report fields, the warning using each engine's reported elapsed seconds, and the diagnostic log. The G-code must match the omission control. Do not assert a fixed elapsed time or test a positive limit against wall-clock duration. Saved projects, multi-input slicing, and non-slice actions as entry points are outside this slice.
