# Seeds for rotated and uniformly scaled instances in saved unsliced export.
# rotated.3mf / scaled.3mf are orca_cli_ender3.3mf with its single build item
# rotated 45 degrees about Z, resp. uniformly scaled to 150%. The duplicate
# seeds are plater-scale/two-instances.3mf with the second item rotated
# 30 degrees about Z, resp. uniformly scaled to 150%. Scaled items sit at
# Z 7.5: the 10 mm cube mesh spans local Z -5..5, so the scaled mesh spans
# -7.5..7.5 and on-bed placement puts the offset at 7.5. Run with python3
# generate.py from this directory.
import re
import zipfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
PARITY = HERE.parent

ROT45 = "0.7071067811865476 0.7071067811865475 0 -0.7071067811865475 0.7071067811865476 0 0 0 1"
ROT30 = "0.8660254037844386 0.5 0 -0.5 0.8660254037844386 0 0 0 1"
SCALE = "1.5 0 0 0 1.5 0 0 0 1.5"
IDENTITY = "1 0 0 0 1 0 0 0 1"


def rewrite(source: Path, target_name: str, transforms: list[str]) -> None:
    with zipfile.ZipFile(source) as zin:
        files = {name: zin.read(name) for name in zin.namelist()}
    names = [name for name in files if name.endswith("3dmodel.model")]
    assert len(names) == 1, names
    model = files[names[0]].decode()
    values = iter(transforms)

    def replace(match: re.Match[str]) -> str:
        return re.sub(r'transform="[^"]*"', f'transform="{next(values)}"', match.group(0))

    model = re.sub(r"<item [^>]*/>", replace, model)
    files[names[0]] = model.encode()
    with zipfile.ZipFile(HERE / target_name, "w", zipfile.ZIP_DEFLATED) as zout:
        for name, data in files.items():
            zout.writestr(name, data)


rewrite(PARITY / "orca_cli_ender3.3mf", "rotated.3mf", [f"{ROT45} 110 110 5"])
rewrite(PARITY / "orca_cli_ender3.3mf", "scaled.3mf", [f"{SCALE} 110 110 7.5"])
rewrite(
    PARITY / "plater-scale" / "two-instances.3mf",
    "rotated-duplicate.3mf",
    [f"{IDENTITY} 90 110 5", f"{ROT30} 130 110 5"],
)
rewrite(
    PARITY / "plater-scale" / "two-instances.3mf",
    "scaled-duplicate.3mf",
    [f"{IDENTITY} 90 110 5", f"{SCALE} 130 110 7.5"],
)
