#!/usr/bin/env python3
"""Regenerate tiny-cube.stl: a Native CLI export of the tracked cube10.stl
scaled by 0.00001%, giving near-zero mesh-local coordinates whose JSON
summary uses exponent-form numbers.

    orca-slicer --export-stl --scale 0.00001% --outputdir <out> \
        tests/parity/cube10.stl
    # writes <out>/stl/obj_1_cube10.stl; copy it here as tiny-cube.stl
"""
