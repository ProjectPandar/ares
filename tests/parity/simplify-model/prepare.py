"""Writes the time-cost project with its object replaced by a large open grid mesh.

Usage: prepare.py SIDE TEMPLATE TARGET
The grid has 2*SIDE*SIDE triangles; SIDE 708 gives 1,002,528 triangles for the large-mesh notice.
"""
import sys
from zipfile import ZIP_DEFLATED, ZipFile, ZipInfo

side = int(sys.argv[1])
template, target = sys.argv[2], sys.argv[3]
stride = side + 1
coordinates = [f"{i * 0.25:.2f}" for i in range(stride)]
with ZipFile(template) as source, ZipFile(target, "w", ZIP_DEFLATED) as archive:
    for info in source.infolist():
        data = source.read(info.filename)
        if info.filename.startswith("3D/Objects/") and info.filename.endswith(".model"):
            out = ZipInfo(info.filename, date_time=info.date_time)
            out.compress_type = ZIP_DEFLATED
            with archive.open(out, "w", force_zip64=True) as stream:
                def write(text):
                    stream.write(text.encode("ascii"))
                write(
                    '<?xml version="1.0" encoding="UTF-8"?>\n'
                    '<model unit="millimeter" xml:lang="en-US" '
                    'xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02">\n'
                    '<resources><object id="1" type="model"><mesh><vertices>\n'
                )
                for y in coordinates:
                    write("".join(f'<vertex x="{x}" y="{y}" z="1"/>\n' for x in coordinates))
                write("</vertices><triangles>\n")
                for y in range(side):
                    a0 = y * stride
                    c0 = a0 + stride
                    for x in range(side):
                        a, b, c, d = a0 + x, a0 + x + 1, c0 + x, c0 + x + 1
                        write(
                            f'<triangle v1="{a}" v2="{b}" v3="{c}"/>\n'
                            f'<triangle v1="{b}" v2="{d}" v3="{c}"/>\n'
                        )
                write("</triangles></mesh></object></resources></model>\n")
        else:
            archive.writestr(info, data)
print(f"{target}: {2 * side * side} triangles")
