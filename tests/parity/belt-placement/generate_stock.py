#!/usr/bin/env python3
"""Build the stock IdeaFormer variant of the synthetic across-belt project."""
import json
import sys
from pathlib import Path
from zipfile import ZipFile


project_settings = "Metadata/project_settings.config"
fixtures = Path(__file__).resolve().parent
profiles = Path(sys.argv[1]) / "resources/profiles/IdeaFormer"
machine = "IdeaFormer IR3 V2 0.4 nozzle"
process = "0.20mm Standard @IdeaFormer IR3 V2"
preset_metadata = ("type", "name", "inherits", "from", "setting_id", "instantiation")


def preset(group, name, omit=()):
    return {
        key: value
        for key, value in json.loads((profiles / group / f"{name}.json").read_bytes()).items()
        if key not in (*preset_metadata, *omit)
    }


stock = {}
for name in ("fdm_machine_common", "fdm_klipper_common", "fdm_belt_common", machine):
    stock.update(preset("machine", name))
for name in ("fdm_process_common", process):
    stock.update(preset("process", name, ("compatible_printers",)))
stock.update(
    printer_settings_id=machine,
    print_settings_id=process,
    print_compatible_printers=[machine],
    filament_settings_id=["Generic PLA @IdeaFormer IR3 V2"],
)

with ZipFile(fixtures / "across.3mf") as source, ZipFile(fixtures / "across-stock.3mf", "w") as output:
    for member in source.infolist():
        data = source.read(member.filename)
        if member.filename == project_settings:
            config = json.loads(data)
            for key in ("enable_support", "support_type", "support_style", "brim_type", "brim_width"):
                if key in config:
                    stock[key] = config[key]
            data = json.dumps(config | stock).encode()
        output.writestr(member, data)
