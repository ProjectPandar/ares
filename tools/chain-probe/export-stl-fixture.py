#!/usr/bin/env python3
"""Build deterministic 3MF inputs for the window STL export probe."""

from __future__ import annotations

import sys
from pathlib import Path
from zipfile import ZIP_DEFLATED, ZipFile

ROOT = Path(__file__).resolve().parents[2]
CLONE_SINGLE = ROOT / "tests/parity/planar-cut/clone-single.3mf"


def read_members(source: Path) -> dict[str, bytes]:
    with ZipFile(source) as archive:
        return {name: archive.read(name) for name in archive.namelist()}


def write_members(target: Path, members: dict[str, bytes]) -> None:
    with ZipFile(target, "w", ZIP_DEFLATED) as archive:
        for name, data in members.items():
            archive.writestr(name, data)


def replace_once(text: str, old: str, new: str) -> str:
    if old not in text:
        raise SystemExit(f"fixture pattern not found: {old[:80]!r}")
    return text.replace(old, new, 1)


def open_submodel(members: dict[str, bytes], source_name: str, target_name: str) -> None:
    xml = members[source_name].decode()
    start = xml.index("    <triangle ")
    end = xml.index("</triangles>", start)
    xml = xml[:start] + xml[end:]
    members[target_name] = xml.encode()


def add_relationship(rels: str, target: str, index: int) -> str:
    if f'Target="{target}"' in rels:
        return rels
    entry = (
        f' <Relationship Target="{target}" Id="rel-{index}" '
        'Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/>\n'
    )
    return replace_once(rels, "</Relationships>", entry + "</Relationships>")


def add_part(settings: str, part: str) -> str:
    return replace_once(settings, "  </object>", part + "\n  </object>")


def make_nonordinary(out: Path) -> None:
    members = read_members(CLONE_SINGLE)
    submodel = members["3D/Objects/cut-prism.stl_1.model"]
    members["3D/Objects/modifier.model"] = submodel
    members["3D/Objects/blocker.model"] = submodel
    open_submodel(members, "3D/Objects/cut-prism.stl_1.model", "3D/Objects/negative-open.model")

    model = members["3D/3dmodel.model"].decode()
    rels = members["3D/_rels/3dmodel.model.rels"].decode()
    components = [
        ("/3D/Objects/modifier.model", "00010010-b206-40ff-9872-83e8017abed1"),
        ("/3D/Objects/blocker.model", "00010020-b206-40ff-9872-83e8017abed1"),
        ("/3D/Objects/negative-open.model", "00010030-b206-40ff-9872-83e8017abed1"),
    ]
    for index, (path, uuid) in enumerate(components, start=1):
        spec = (
            f'<component p:path="{path}" objectid="1" p:UUID="{uuid}" '
            'transform="1 0 0 0 1 0 0 0 1 0 0 0"/>'
        )
        model = replace_once(model, "   </components>", f"    {spec}\n   </components>")
        rels = add_relationship(rels, path, index)
    members["3D/3dmodel.model"] = model.encode()
    members["3D/_rels/3dmodel.model.rels"] = rels.encode()

    settings = members["Metadata/model_settings.config"].decode()
    part_template = """    <part id="{id}" subtype="{subtype}">
      <metadata key="name" value="{name}"/>
      <metadata key="matrix" value="1 0 0 0 0 1 0 0 0 0 1 0 0 0 0 1"/>
      <metadata key="source_file" value="{name}.stl"/>
      <metadata key="source_object_id" value="0"/>
      <metadata key="source_volume_id" value="{volume}"/>
      <metadata key="source_offset_x" value="0"/>
      <metadata key="source_offset_y" value="0"/>
      <metadata key="source_offset_z" value="0"/>
    </part>"""
    for part_id, subtype, name, volume in [
        (2, "modifier_part", "modifier", 1),
        (3, "support_blocker", "blocker", 2),
        (4, "negative_part", "negative", 3),
    ]:
        settings = add_part(
            settings,
            part_template.format(id=part_id, subtype=subtype, name=name, volume=volume),
        )
    members["Metadata/model_settings.config"] = settings.encode()
    write_members(out / "nonordinary.3mf", members)


def make_mirrored_instance(out: Path) -> None:
    members = read_members(CLONE_SINGLE)
    model = members["3D/3dmodel.model"].decode()
    model = replace_once(
        model,
        'transform="1 0 0 0 1 0 0 0 1 80 50 6"',
        'transform="-1 0 0 0 1 0 0 0 1 80 50 6"',
    )
    members["3D/3dmodel.model"] = model.encode()
    write_members(out / "mirrored-instance.3mf", members)


def make_mirrored_volume(out: Path) -> None:
    members = read_members(CLONE_SINGLE)
    model = members["3D/3dmodel.model"].decode()
    model = replace_once(
        model,
        'transform="1 0 0 0 1 0 0 0 1 0 0 0"',
        'transform="-1 0 0 0 1 0 0 0 1 0 0 0"',
    )
    members["3D/3dmodel.model"] = model.encode()
    settings = members["Metadata/model_settings.config"].decode()
    settings = settings.replace(
        "1 0 0 0 0 1 0 0 0 0 1 0 0 0 0 1",
        "-1 0 0 0 0 1 0 0 0 0 1 0 0 0 0 1",
    )
    members["Metadata/model_settings.config"] = settings.encode()
    write_members(out / "mirrored-volume.3mf", members)


def make_named(out: Path, filename: str, object_name: str) -> None:
    members = read_members(CLONE_SINGLE)
    settings = members["Metadata/model_settings.config"].decode()
    settings = replace_once(
        settings,
        '<metadata key="name" value="cut-prism.stl"/>',
        f'<metadata key="name" value="{object_name}"/>',
    )
    members["Metadata/model_settings.config"] = settings.encode()
    write_members(out / filename, members)


def make_several_parts(out: Path) -> None:
    source = ROOT / "tests/parity/planar-cut/clone-multivolume.3mf"
    members = read_members(source)
    settings = members["Metadata/model_settings.config"].decode()
    settings = settings.replace(
        '<part id="2" subtype="negative_part">',
        '<part id="2" subtype="normal_part">',
    )
    members["Metadata/model_settings.config"] = settings.encode()
    write_members(out / "several-parts.3mf", members)


def main() -> None:
    if len(sys.argv) != 2:
        raise SystemExit("usage: export-stl-fixture.py <output-directory>")
    out = Path(sys.argv[1])
    out.mkdir(parents=True, exist_ok=True)
    write_members(out / "one-part.3mf", read_members(CLONE_SINGLE))
    make_nonordinary(out)
    make_several_parts(out)
    make_mirrored_instance(out)
    make_mirrored_volume(out)
    make_named(out, "name-dots.3mf", "dots.trailing.stl...")
    make_named(out, "name-refused.3mf", "bad/name:copy")


if __name__ == "__main__":
    main()
