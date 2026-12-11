#!/usr/bin/env python3
"""Writes the Center probe fixture: the split fixture with its build-item
instance translation moved off centre, so centering moves it measurably.

Usage: center-fixture.py <split-disconnected.3mf> <center-offcenter.3mf>
"""
import shutil
import sys
import zipfile

CENTERED = 'transform="1 0 0 0 1 0 0 0 1 135.5 136 6"'
OFFCENTER = 'transform="1 0 0 0 1 0 0 0 1 60 50 6"'


def main() -> None:
    src, dst = sys.argv[1], sys.argv[2]
    zin = zipfile.ZipFile(src)
    zout = zipfile.ZipFile(dst, "w", zipfile.ZIP_DEFLATED)
    for item in zin.infolist():
        data = zin.read(item.filename)
        if item.filename == "3D/3dmodel.model":
            text = data.decode()
            assert CENTERED in text, "centered build transform not found"
            data = text.replace(CENTERED, OFFCENTER).encode()
        zout.writestr(item, data)
    zout.close()
    zin.close()
    print(f"wrote {dst}")


if __name__ == "__main__":
    main()
