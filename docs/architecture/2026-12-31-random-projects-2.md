# Random projects 2 (seed 20280107)

Generator: `tools/random-projects/gen_projects_20280107.py`. All 40 projects
were sliced with `--slice 0` against the v2.5.5 **seeded** reference
(`ORCA_REPLAY_SEED=0`; it differs from the official program only in the fixed
random stream). Every reference output was produced twice before comparing
with Ares: all 40 reference pairs were identical, so no project was counted as
reference randomness. The comparison checked exit code, stdout, stderr,
`00000.log`, `result.json` and every file in the output folder (G-code compared
after removing only the generator timestamp; result times normalized).

| Seed | Projects | Identical | Refused by both | Different | Reference randomness | Timeouts |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 20280107 | 40 | 38 | 2 | 0 | 0 | 0 |

The two identical refusals are projects 1 and 2, the intentional thin-wall
first-layer refusals (both rc 156).

| Group | Count | Shortest project | Native | Ares | Cause and source |
| --- | ---: | --- | --- | --- | --- |
| 1. None | 0 | — | — | — | No difference was observed; all 38 sliced projects matched the seeded reference byte for byte. |

Coverage of the requested weights:

- Printers: H2D 8, Elegoo Neptune 4 6, Prusa MK4 6, Snapmaker U1 5,
  Voron 2.4 250 5, X1 Carbon 4, Creality Ender-3 4, Creality K1 2. Each base
  project carries its own vendor process preset.
- Special features: 10 projects with several plates (2–3 plates, 11 projects
  with plates ≥ 2); 7 prime-tower projects with 3–4 filaments (tower present in
  all 7); 7 tree-support projects with `support_filament = 1` and
  `support_interface_filament = 2` (Support/Support interface present in 5);
  7 sequential by-object projects with 2 objects on one plate; 5 H2D dual-nozzle
  projects (both `T0` and `T1` used in all 5).
- Other weighted features: 14 height ranges with a layer height different from
  the global layer height (e.g. project 3 uses 0.16/0.2 layer heights); 20
  modifier parts crossing the base-part border; 13 painted projects; 17 part
  projects; 8 variable layer height profiles; 12 brim-ear projects; 15 filament
  assignment projects; 16 plate-option projects; 1 spiral vase; 21 custom-gcode
  projects; 3 transformed projects; 38 of 40 projects have ≥ 3 feature
  categories and 20 have ≥ 3 filaments.

Evidence: `~/ares-evidence/w43/random-projects-2/` (`gen_projects_20280107.py`,
`run_projects_20280107.py`, `projects_20280107/`,
`projects_20280107/manifest_20280107.json`, `results_20280107.jsonl`).
