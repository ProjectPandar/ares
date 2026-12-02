# Address ordinary IMEX heater commands by physical head

OrcaSlicer v2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) converts an
ordinary writer temperature command's logical filament ID to a physical heater
at `GCodeWriter.cpp:359–372`. A single extruder or SEMM suppresses the address
before lookup. `IMEXHelpers.cpp:88–95` passes through the address for non-IMEX
printers and for IDs outside the map. An in-range IMEX ID uses the corresponding
entry. The temperature stays tied to the logical filament.

Use the effective printer map at the Ares ordinary temperature emitter boundary.
Apply the lookup to ordinary layer two (`GCode.cpp:6954`), generated first-layer
and sequential setup (`:4386,4465,4701,5581–5614`), and the addressed
ooze-prevention commands (`:510,519`). Feed the result into the existing
physical-address formatter. Parallel layer two resolves a physical head and
reads its filament slot separately (`GCode.cpp:6906–6942` and
`IMEXHelpers.cpp:556–575`). That path and processor-injected physical addresses
use the formatter directly. Printer templates retain their rendered commands.

Use a Xplorer IDEX Primary two-colour archive with a complete Standard selector
vector and its authored flush matrix. Compare the identity footer map `0,1`
with a variant that changes only the map to `1,0`. Native emits `M104 S198 T0`
and `M104 S213 T1` for identity. The swapped map targets T1 at 198 °C and T0 at
213 °C. Compare the full ordered Native, public API and CLI G-code in the
official and seeded lanes using generator-line normalization. The identity
case passes before the change and the swapped case differs at both heater
addresses. Existing IMEX routing and non-IMEX temperature cases exercise
the other emitter paths.
