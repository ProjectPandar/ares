"""A closed, regular lattice mesh: a thin flat tile with densely tessellated faces."""
import sys
from pathlib import Path
from zipfile import ZIP_DEFLATED, ZipFile, ZipInfo

size, target, *template = sys.argv[1:]
side, lower, upper = {"dense": (540, 70, 100), "large": (1050, 256, 300)}[size]
core = 'http://schemas.microsoft.com/3dmanufacturing/core/2015/02'
production = 'http://schemas.microsoft.com/3dmanufacturing/production/2015/06'
package = 'http://schemas.openxmlformats.org/package/2006'
model_type = 'application/vnd.ms-package.3dmanufacturing-3dmodel+xml'
relationship = 'http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel'
model_open = f'<model unit="millimeter" xmlns="{core}" xmlns:p="{production}" requiredextensions="p">\n'
mesh_path = '3D/Objects/tile.model'
archive_path = Path(target)

def member(name):
    info = ZipInfo(name)
    info.compress_type = ZIP_DEFLATED
    return info

def rels(target):
    return f'<Relationships xmlns="{package}/relationships"><Relationship Id="rel0" Type="{relationship}" Target="/{target}"/></Relationships>'

stride = side + 1
face_vertices = stride**2
with ZipFile(archive_path, 'w') as archive:
    archive.writestr(member('[Content_Types].xml'), f'''<Types xmlns="{package}/content-types">
<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
<Default Extension="model" ContentType="{model_type}"/>
<Default Extension="png" ContentType="image/png"/>
</Types>''')
    archive.writestr(member('_rels/.rels'), rels('3D/3dmodel.model'))
    archive.writestr(member('3D/_rels/3dmodel.model.rels'), rels(mesh_path))
    archive.writestr(member('3D/3dmodel.model'), model_open + f'''<metadata xmlns:BambuStudio="http://schemas.bambulab.com/package/2021" name="BambuStudio:3mfVersion">1</metadata>
<resources><object id="2" name="Finely tessellated tile" type="model" p:UUID="00020000-81cb-4c03-9d28-80fed5dfa1dc"><components>
<component objectid="1" p:path="/{mesh_path}" p:UUID="00010000-b206-40ff-9872-83e8017abed1"/>
</components></object></resources>
<build p:UUID="00000000-3c63-482d-9431-d8c23d7d7908"><item objectid="2" p:UUID="00020000-b206-40ff-9872-83e8017abed1" transform="1 0 0 0 1 0 0 0 1 42 42 0" printable="1"/></build>
</model>''')
    if template:
        (project_template,) = template
        settings = 'Metadata/project_settings.config'
        with ZipFile(project_template) as project:
            archive.writestr(member(settings), project.read(settings))
    with archive.open(member(mesh_path), 'w') as mesh:
        def write(value):
            mesh.write(value.encode('ascii'))
        def triangle(a, b, c):
            return f'<triangle v1="{a}" v2="{b}" v3="{c}"/>\n'
        write(model_open + '<resources><object id="1" type="model" p:UUID="00010000-81cb-4c03-9d28-80fed5dfa1dc"><mesh><vertices>\n')
        coordinates = [f'{i // 10}.{i % 10}' for i in range(stride)]
        for z in (0, 2):
            for y in coordinates:
                write(''.join(f'<vertex x="{x}" y="{y}" z="{z}"/>\n' for x in coordinates))
        write('</vertices><triangles>\n')
        for offset, top in ((0, False), (face_vertices, True)):
            for y in range(side):
                row = []
                for x in range(side):
                    a = offset + y * stride + x
                    b, d = a + 1, a + stride
                    c = d + 1
                    row.extend((triangle(a, b, c), triangle(a, c, d)) if top else (triangle(a, c, b), triangle(a, d, c)))
                write(''.join(row))
        perimeter = ([x for x in range(side)] + [y * stride + side for y in range(side)]
                     + [side * stride + x for x in range(side, 0, -1)]
                     + [y * stride for y in range(side, 0, -1)])
        write(''.join(triangle(a, b, b + face_vertices) + triangle(a, b + face_vertices, a + face_vertices)
                      for a, b in zip(perimeter, perimeter[1:] + perimeter[:1])))
        write('</triangles></mesh></object></resources><build/></model>\n')
    info = archive.getinfo(mesh_path)
    assert lower * 2**20 < info.file_size < upper * 2**20, info.file_size
    print(f"{mesh_path}: {info.file_size} bytes ({info.compress_size} compressed)")
