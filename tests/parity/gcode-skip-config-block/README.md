# Stock configuration-block fixtures

Both projects are unsliced exports of `../cube10.stl`, using OrcaSlicer
2.5.0 (`40ecc66f78ed72dc368e0c1ebe40d77f00cc8a19`) and its stock
machine, process, and filament presets. Export with `--arrange 1` and
`--export-3mf` after applying these profiles:

| File | Printer | Process | Filament |
| --- | --- | --- | --- |
| `h2s.3mf` | Bambu Lab H2S 0.4 nozzle | 0.20mm Standard @BBL H2S | Bambu PLA Basic @BBL H2S |
| `ender3.3mf` | Creality Ender-3 0.4 nozzle | 0.20mm Standard @Creality Ender3 0.4 | CR-PLA @Ender-3-all |

The exports contain `gcode_skip_config_block=0` and no G-code. The test
sets only that key to `1` in `Metadata/project_settings.config`, keeping
all other archive members byte-identical.
