# Slice all engines: pool measurements and engine count

Status: measurement record and engine-count rule for the page's multi-engine
"Slice all" (`sliceAll` in `@ares-slicer/wasm`). The page keeps its own project
and every result; helpers open the project bytes the main session saves, slice
one plate at a time, hand the preview input and window slice snapshot over and
are terminated when the run ends.

## Measurements

All times are wall-clock seconds on CPUs 48-51 in the browser (headless Chrome,
wasm release build). The six-plate project is `web/e2e/fixtures/slicePool/six-plates.3mf`
(3,688,454 B); the 20 MB+ project is an eight-plate copy of `four-equal.3mf`
(20,420,759 B; saved project bytes 21,189,006 B).

Six-plate project, `sliceAll` with 1, 2, 3 and 4 engines:

| engines | wall time | main wasm memory after run | one helper wasm memory after its last plate |
|---:|---:|---:|---:|
| 1 | 66.4 s | 1,175,191,552 (1120.8 MiB) | — |
| 2 | 55.2 s (repeat 81.5 s) | 1,175,191,552 (1120.8 MiB) | 882,180,096 (841.3 MiB) |
| 3 | 61.4 s | 1,175,191,552 (1120.8 MiB) | 856,031,232 (816.4 MiB) |
| 4 | 59.1 s | 1,175,191,552 (1120.8 MiB) | 882,180,096 (841.3 MiB) |

The repeat of 2 engines ran while W36 native jobs shared CPUs 48-51; the
timings vary with host load. The helper memory is the wasm `memory.buffer.byteLength`
read in the helper after its last plate and before termination. The six-plate
helper also waited 20.1 s for the main session's saved project bytes and took
49.7 s from helper start to project open (including that wait); its own open
after the bytes arrived took 29.5 s.

Bunny (`bunny.3mf`, 1,931,972 preview vertices), one helper after its plate:
824,311,808 (786.1 MiB) wasm memory.

20 MB+ project, helper start to project open (`platerCreateWithProfiles`
response, project bytes already saved): **28.7 s**, helper wasm memory after
open 725,614,592 (692.0 MiB). Saving the 21 MB project in the main engine took 40.6 s
before that helper measurement.

## Engine count rule

`sliceEngines(plates, { cores, memoryGb, touch })`:

- touch devices: 1 engine;
- `navigator.deviceMemory` 4 GB or less: 1 engine; below 8 GB: at most 2 engines;
  `undefined` (non-Chromium) or 8 GB and above: no limit from device memory;
- otherwise `floor(cores / 2)` engines, at most 4, and never more than the number
  of plates to slice.

The reasons beside the numbers:

- one helper's wasm memory high-water is 0.77–0.82 GiB (0.77 GiB for the bunny
  preview, 0.82 GiB on the six-plate project) and the main engine reaches
  1.12 GiB on the six-plate project. Two engines therefore need about 2 GiB of
  wasm memory and four need about 3.7 GiB, so a 4 GB device stays at one engine
  and a 6–7 GB device at two; 8 GB and above can hold four;
- opening a project costs the helper about 29 s even when the saved project is
  21 MB (the catalog and project load dominate), and the main session spends
  20–41 s saving the edited project for the helpers. Helpers are therefore
  started only when a plate is waiting, and a single-plate or single-engine run
  keeps today's path without saving or starting a helper;
- halving the core count (`floor(cores / 2)`) leaves half of the cores for the page and
  keeps the measured two-engine gain (66.4 s to 55.2 s) while allowing four
  engines only on 8+ core machines. The measurements show diminishing returns
  beyond two engines on six plates (3 engines 61.4 s, 4 engines 59.1 s), which
  is why the engine count is capped at 4 and by device memory.

## Small selection catalog

The helpers now receive only the selection catalog (about 67 KB for the
six-plate project) instead of the installed catalog, so helper start-to-open
drops from 29.5 s to about 82 ms. Repeating the six-plate `sliceAll` wall time
with that catalog:

| CPUs | 1 engine | 3 engines | change |
| --- | ---: | ---: | ---: |
| 48-51 (4 CPUs) | 109.8 s | 68.1 s | -37.9 % |
| 56-63 (8 CPUs) | 58.7 s | 40.8 s | -30.5 % |

The 4-CPU run started with 48-51 82-90 % idle and ended while W36 native jobs
shared those CPUs; the 8-CPU run used CPUs 56-63, where 60 and 61 were partly
busy. Both runs still show the three-engine gain above 30 %, so the page
multi-engine path is kept.
