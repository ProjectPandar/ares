# Data directory setup for direct exports

OrcaSlicer v2.5.0 (40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19) defines
`--datadir` as a string in `src/libslic3r/PrintConfig.cpp:13142–13144`.
`CLI::setup` reads it independently of the action list and sets the root
before dispatch (`src/OrcaSlicer.cpp:8206–8241`). `set_data_dir` creates
missing parents (`src/libslic3r/utils.cpp:358–375`). A root still missing
after that attempt gives the directory diagnostic and `setup params error`,
then returns −2 before report or product publication (`OrcaSlicer.cpp:1329–1333`).

For direct unsliced STL inputs, allow the flag before or after an export.
This covers 3MF, both STL writers, settings and model information
(`OrcaSlicer.cpp:6326–6340,6398–6412,6423–6425,7340–7370,8081–8086`).
Keep the action requirement and the existing restrictions on actual slices.
Reuse the CLI directory helper before any direct unsliced writer, including
the STL writers that already accept the option. Omitted and empty roots
need no setup. Preserve existing contents and keep output paths independent.

Admit standalone typed preset documents without a parent, which bypass the
bundle at `OrcaSlicer.cpp:2118–2123`. Preserve the prior dispatch rules for
input that may need selected users, project refresh or vendor lookup until
its source adapter can resolve those inputs. Keep file I/O in `ares-cli`.

Compare both live references with the same tracked cube and flattened
presets. Check directory entries, status, stderr, report apart from elapsed
time, complete archive members, STL and settings bytes and info text. A
regular file blocking a parent must survive intact with exit 254 and no
report or export. Native's timestamped filesystem log on stdout is separate
from the setup diagnostic.
