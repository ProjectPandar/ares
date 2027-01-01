#!/usr/bin/env python3
"""Seeded random 3MF project generator (seed 20270105).

Builds valid Orca 3MF projects from scratch using the 2.5.5 compiled option
metadata and existing test meshes. Usage: gen_projects_20270105.py [outdir] [count]
"""
import json, math, os, random, re, struct, sys, zipfile
from pathlib import Path
from xml.sax.saxutils import escape

SEED = 20270105
_guess = Path(__file__).resolve().parents[2]
REPO = Path(os.environ.get("ARES_REPO", _guess if (_guess / "crates").exists() else "/tmp/w43-795"))
OUT = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parent
COUNT = int(sys.argv[2]) if len(sys.argv) > 2 else 40
DEFS = REPO / "crates/ares-core/src/options/registry/definitions"

# ---------- option metadata parser (same table as gen_settings.py) ----------
def split_top(s, sep=','):
    parts=[]; cur=''; depth=0; in_str=False; esc=False
    for c in s:
        if in_str:
            cur+=c
            if esc: esc=False
            elif c=='\\': esc=True
            elif c=='"': in_str=False
        else:
            if c=='"': in_str=True; cur+=c
            elif c in '[({': depth+=1; cur+=c
            elif c in '])}': depth-=1; cur+=c
            elif c==sep and depth==0: parts.append(cur.strip()); cur=''
            else: cur+=c
    if cur.strip(): parts.append(cur.strip())
    return parts

def parse_options():
    meta={}
    s=(DEFS/'metadata.rs').read_text(); s=s[s.index('pub(crate) const METADATA'):]
    for m in re.finditer(r'(meta|plain)\(', s):
        start=m.end(); depth=1; i=start; in_str=False; esc=False
        while depth>0:
            c=s[i]
            if in_str:
                if esc: esc=False
                elif c=='\\': esc=True
                elif c=='"': in_str=False
            else:
                if c=='"': in_str=True
                elif c=='(': depth+=1
                elif c==')': depth-=1
            i+=1
        parts=split_top(s[start:i-1],',')
        if not parts or not parts[0].startswith('"'): continue
        key=json.loads(parts[0])
        if m.group(1)=='plain' and len(parts)>=2:
            meta[key]={'enum':[],'min':None,'max':None,'nullable':parts[1]=='true'}
        elif m.group(1)=='meta' and len(parts)>=5:
            en=[json.loads('"'+x+'"') for x in re.findall(r'"((?:[^"\\]|\\.)*)"',parts[1])]
            def num(x):
                x=x.strip()
                if x=='None': return None
                return float(x.replace('Some(','').replace(')',''))
            meta[key]={'enum':en,'min':num(parts[2]),'max':num(parts[3]),'nullable':parts[4]=='true'}
    defs={}
    for f in sorted((DEFS/'table').glob('*.rs')):
        t=f.read_text()
        for m in re.finditer(r'definition!\(',t):
            start=m.end(); depth=1; i=start; in_str=False; esc=False
            while depth>0:
                c=t[i]
                if in_str:
                    if esc: esc=False
                    elif c=='\\': esc=True
                    elif c=='"': in_str=False
                else:
                    if c=='"': in_str=True
                    elif c=='(': depth+=1
                    elif c==')': depth-=1
                i+=1
            semi=split_top(t[start:i-1],';')
            if len(semi)!=2: continue
            head=split_top(semi[0],','); tail=split_top(semi[1],',')
            if len(head)<3 or len(tail)<3 or not head[0].startswith('"'): continue
            key=json.loads(head[0]); kind=head[1]
            try: default=json.loads(head[2])
            except: default=head[2]
            defs[key]={'kind':kind,'default':default,'full':tail[0]=='true','nil':tail[1]=='true','wire':tail[2]}
    return {k:{**d,**meta[k]} for k,d in defs.items() if k in meta}

def option_keys():
    keys=set()
    for name in ['object_fields.rs','region_fields.rs']:
        s=(REPO/'crates/ares-core/src/options'/name).read_text()
        for m in re.finditer(r'(\w+)\s*=>\s*"([^"]+)"',s):
            keys.add(m.group(2))
    return sorted(keys)

# ---------- geometry ----------
def parse_stl(path):
    data=Path(path).read_bytes()
    if len(data) >= 84:
        n=struct.unpack('<I', data[80:84])[0]
        if 84 + n*50 == len(data):
            verts=[]; tris=[]; off=84; index={}
            for _ in range(n):
                off += 12
                tri=[]
                for _v in range(3):
                    v=struct.unpack('<3f', data[off:off+12]); off+=12
                    key=tuple(round(float(x),5) for x in v)
                    if key not in index:
                        index[key]=len(verts); verts.append(key)
                    tri.append(index[key])
                tris.append(tuple(tri)); off += 2
            return verts, tris
    text=data.decode(errors='replace')
    verts=[]; tris=[]; index={}; cur=[]
    for line in text.splitlines():
        line=line.strip()
        if line.startswith('vertex '):
            parts=line.split()
            v=tuple(round(float(parts[1]),5) for _ in [0]) if False else (round(float(parts[1]),5),round(float(parts[2]),5),round(float(parts[3]),5))
            if v not in index:
                index[v]=len(verts); verts.append(v)
            cur.append(index[v])
            if len(cur)==3:
                tris.append(tuple(cur)); cur=[]
    return verts, tris

def box_mesh(sx=10.0, sy=10.0, sz=10.0, open_top=False, invert=False):
    x=sx/2; y=sy/2; z=sz
    verts=[(-x,-y,0),(x,-y,0),(x,y,0),(-x,y,0),(-x,-y,z),(x,-y,z),(x,y,z),(-x,y,z)]
    faces=[(0,2,1),(0,3,2),(4,5,6),(4,6,7),(0,1,5),(0,5,4),(1,2,6),(1,6,5),(2,3,7),(2,7,6),(3,0,4),(3,4,7)]
    if open_top:
        faces=[f for i,f in enumerate(faces) if i not in (2,3)]
    if invert:
        faces=[(a,c,b) for a,b,c in faces]
    return verts, faces

def prism_mesh(radius=6.0, height=10.0, sides=8):
    verts=[]
    for z in (0.0,height):
        for i in range(sides):
            a=2*math.pi*i/sides
            verts.append((radius*math.cos(a),radius*math.sin(a),z))
    tris=[]
    for i in range(sides):
        j=(i+1)%sides
        tris += [(i,j,sides+j),(i,sides+j,sides+i)]
    return verts, tris

def normalize_mesh(verts, tris):
    xs=[v[0] for v in verts]; ys=[v[1] for v in verts]; zs=[v[2] for v in verts]
    minx,maxx=min(xs),max(xs); miny,maxy=min(ys),max(ys); minz,maxz=min(zs),max(zs)
    cx=(minx+maxx)/2; cy=(miny+maxy)/2; scale=10.0/max(maxx-minx,maxy-miny,maxz-minz,1e-6)
    return [((x-cx)*scale,(y-cy)*scale,(z-minz)*scale) for x,y,z in verts], tris

def mesh_for(rng, kind):
    if kind=='cube': return normalize_mesh(*box_mesh(10,10,10))
    if kind=='thin_wall': return normalize_mesh(*box_mesh(0.15,10,10))
    if kind=='open': return normalize_mesh(*box_mesh(10,10,10,open_top=True))
    if kind=='inverted': return normalize_mesh(*box_mesh(10,10,10,invert=True))
    if kind=='prism': return normalize_mesh(*prism_mesh(6,10))
    files={
      'cube10': 'tests/parity/cube10.stl',
      'cube20': 'tests/parity/stock-rectilinear/cube20.stl',
      'tetra': 'tests/parity/irregular-tetrahedron.stl',
      'overhang': 'tests/parity/overhang.stl',
      'hole': 'tests/parity/arachne/hole.stl',
    }
    path=REPO/files[kind]
    return normalize_mesh(*parse_stl(path))

def matrix_mul(a,b):
    return [[sum(a[i][k]*b[k][j] for k in range(4)) for j in range(4)] for i in range(4)]
def mat_translate(x,y,z):
    return [[1,0,0,x],[0,1,0,y],[0,0,1,z],[0,0,0,1]]
def mat_rot(ax,ay,az):
    cx,sx=math.cos(ax),math.sin(ax); cy,sy=math.cos(ay),math.sin(ay); cz,sz=math.cos(az),math.sin(az)
    rx=[[1,0,0,0],[0,cx,-sx,0],[0,sx,cx,0],[0,0,0,1]]
    ry=[[cy,0,sy,0],[0,1,0,0],[-sy,0,cy,0],[0,0,0,1]]
    rz=[[cz,-sz,0,0],[sz,cz,0,0],[0,0,1,0],[0,0,0,1]]
    return matrix_mul(matrix_mul(rz,ry),rx)
def mat_scale(sx,sy,sz):
    return [[sx,0,0,0],[0,sy,0,0],[0,0,sz,0],[0,0,0,1]]
def mat_12(m):
    return ' '.join(fmt(m[i][j]) for i in range(3) for j in range(3)) + ' ' + ' '.join(fmt(m[i][3]) for i in range(3))
def mat_16(m):
    return ' '.join(fmt(m[i][j]) for i in range(4) for j in range(4))
def fmt(x):
    if abs(x-round(x))<1e-9: return str(int(round(x)))
    return f"{x:.6g}"
def uid(prefix, n):
    return f"{prefix:08x}-{n:04x}-4000-8000-{n:012x}"

# ---------- XML builders ----------
def xml_header():
    return '<?xml version="1.0" encoding="UTF-8"?>\n'
NS='xmlns="http://schemas.microsoft.com/3dmanufacturing/core/2015/02" xmlns:BambuStudio="http://schemas.bambulab.com/package/2021" xmlns:p="http://schemas.microsoft.com/3dmanufacturing/production/2015/06" requiredextensions="p"'
def model_xml(verts, tris, object_id, paints=None):
    v=''.join(f'<vertex x="{fmt(x)}" y="{fmt(y)}" z="{fmt(z)}"/>\n' for x,y,z in verts)
    t=[]
    for i,(a,b,c) in enumerate(tris):
        attrs=f'v1="{a}" v2="{b}" v3="{c}"'
        if paints and i < len(paints):
            for k,val in paints[i].items(): attrs+=f' {k}="{val}"'
        t.append(f'<triangle {attrs}/>\n')
    return xml_header()+f'<model unit="millimeter" xml:lang="en-US" {NS}>\n <metadata name="BambuStudio:3mfVersion">1</metadata>\n <resources>\n  <object id="{object_id}" p:UUID="{uid(0x10000, object_id)}" type="model">\n   <mesh>\n    <vertices>\n{v}    </vertices>\n    <triangles>\n{"".join(t)}    </triangles>\n   </mesh>\n  </object>\n </resources>\n <build/>\n</model>\n'

def build_3mf(rng, opts, object_keys, base_project, base_printer_name, feature):
    n_fil = feature['filaments']
    settings = json.loads(json.dumps(base_project))
    # filament key list from key_lists.rs
    key_lists=(REPO/'crates/ares-core/src/options/registry/key_lists.rs').read_text()
    m=re.search(r'const FILAMENT_OPTION_KEYS: &\[&str\] = &\[([\s\S]*?)\];',key_lists)
    fil_keys=set(re.findall(r'"([^"]+)"',m.group(1))) if m else set()
    fil_keys |= {k for k in settings if k.startswith('filament_')}
    for k in list(settings):
        if k in fil_keys and k != 'flush_multiplier' and isinstance(settings[k], list):
            old=settings[k]
            if not old: continue
            settings[k]=[old[i % len(old)] for i in range(n_fil)]
    if 'inherits_group' in settings: settings['inherits_group']=['']*(n_fil+2)
    if 'different_settings_to_system' in settings: settings['different_settings_to_system']=['']*(n_fil+2)
    settings['flush_volumes_matrix']=['0']*(n_fil*n_fil*max(1,len(settings.get('flush_multiplier',[1]))))
    settings['flush_volumes_vector']=['140']*(2*n_fil)
    if 'nozzle_flush_dataset' in settings: settings['nozzle_flush_dataset']=['0']*n_fil
    settings['enable_prime_tower']='0'
    colours=['#F2754E','#00FF00','#0000FF','#FFFF00','#FF00FF','#00FFFF']
    settings['filament_colour']=[colours[i%len(colours)] for i in range(n_fil)]
    settings['filament_self_index']=[str(i+1) for i in range(n_fil)]
    settings['filament_map']=['1']*n_fil
    if 'filament_nozzle_map' in settings: settings['filament_nozzle_map']=['1']*n_fil
    if 'filament_volume_map' in settings: settings['filament_volume_map']=['0']*n_fil
    if 'filament_extruder_variant' in settings and isinstance(settings['filament_extruder_variant'],list):
        v=settings['filament_extruder_variant'][0] if settings['filament_extruder_variant'] else 'Direct Drive Standard'
        settings['filament_extruder_variant']=[v]*n_fil
    if feature.get('spiral'):
        settings['sparse_infill_density']='0%'
        settings['top_shell_layers']='0'
        settings['print_sequence']='by object'
    # bed size from printable_area
    area=settings.get('printable_area') or ['0x0','220x0','220x220','0x220']
    xs=[]; ys=[]
    for p in area:
        if isinstance(p,str) and 'x' in p:
            a,b=p.split('x',1)
            try: xs.append(float(a)); ys.append(float(b))
            except: pass
    cx=(min(xs)+max(xs))/2 if xs else 110.0
    cy=(min(ys)+max(ys))/2 if ys else 110.0
    bed_w=(max(xs)-min(xs)) if xs else 220.0
    bed_h=(max(ys)-min(ys)) if ys else 220.0

    n_obj=feature['objects']; n_plates=min(feature['plates'], n_obj)
    by_object = feature.get('by_object', False)
    if by_object:
        n_obj=min(n_obj,2); n_plates=min(n_plates,n_obj)
    instance_counts=[1 if by_object else rng.randint(1,3) for _ in range(n_obj)]
    if feature.get('spiral'):
        n_obj=1; n_plates=1; instance_counts=[1]
    objects=[]
    part_id=1
    model_files={}
    rels=[]
    build_items=[]
    plate_instances={p: [] for p in range(1,n_plates+1)}
    identify=100
    obj_id=2
    slot_counters={p: 0 for p in range(1,n_plates+1)}
    for oi in range(n_obj):
        kind=feature['geometry'][oi]
        verts,tris=mesh_for(rng, kind)
        n_inst=instance_counts[oi]
        n_parts=rng.randint(0,3) if 'parts' in feature['cats'] else 0
        part_defs=[]
        # normal base part
        base_part_id=part_id; part_id+=2
        paints=None
        if 'painting' in feature['cats']:
            attrs=rng.choice([{'paint_supports':'4'},{'paint_seam':'4'},{'paint_color':'4'},{'paint_fuzzy_skin':'4'}])
            if rng.random()<0.5:
                attrs={k:v for k,v in attrs.items()}
                paints=[attrs if rng.random()<0.4 else {} for _ in tris]
            else:
                paints=[attrs if i%3==0 else {} for i in range(len(tris))]
        model_files[f'3D/Objects/obj_{oi}_part_{base_part_id}.model']=model_xml(verts,tris,base_part_id,paints)
        rels.append(f'/3D/Objects/obj_{oi}_part_{base_part_id}.model')
        base_matrix=mat_16(mat_translate(rng.choice([0,0,0,2]),0,0))
        part_defs.append({'id':base_part_id,'subtype':'normal_part','name':f'obj{oi}_base','matrix':base_matrix,'mesh_stat':True})
        # extra parts
        for pi in range(n_parts):
            subtype=rng.choice(['normal_part','negative_part','modifier_part','support_blocker','support_enforcer'])
            pv,pt=mesh_for(rng, rng.choice(['cube','prism','tetra']))
            pid=part_id; part_id+=2
            if 'painting' in feature['cats'] and subtype in ('normal_part',):
                pa=[{'paint_color':'4'} if rng.random()<0.3 else {} for _ in pt]
            else: pa=None
            model_files[f'3D/Objects/obj_{oi}_part_{pid}.model']=model_xml(pv,pt,pid,pa)
            rels.append(f'/3D/Objects/obj_{oi}_part_{pid}.model')
            placement=rng.choice(['overlap','offset'] if subtype=='normal_part' else ['overlap','outside','offset','below'])
            if placement=='overlap':
                pm=matrix_mul(mat_translate(2,2,0), mat_scale(0.5,0.5,0.5)) if subtype=='negative_part' else mat_translate(0,0,0)
            elif placement=='outside': pm=mat_translate(14,0,0)
            elif placement=='below': pm=mat_translate(0,0,-3)
            else: pm=mat_translate(rng.uniform(-4,4),rng.uniform(-4,4),rng.uniform(0 if subtype=='normal_part' else -2,2))
            part_defs.append({'id':pid,'subtype':subtype,'name':f'obj{oi}_part{pi}','matrix':mat_16(pm),'mesh_stat':False})
        # object metadata
        obj_meta={'name':f'obj{oi}','extruder':str(rng.randint(1,n_fil))}
        if 'filament_assign' in feature['cats']:
            for key in ['wall_filament','sparse_infill_filament','solid_infill_filament','support_filament','support_interface_filament','outer_wall_filament','inner_wall_filament']:
                if key in object_keys:
                    obj_meta[key]=str(rng.randint(1,n_fil))
        if 'object_settings' in feature['cats']:
            for key in rng.sample(object_keys, min(len(object_keys), rng.randint(1,5))):
                val=gen_setting_value(opts, key, rng, n_fil)
                if val is not None: obj_meta[key]=val
        if 'brim_ears' in feature['cats']:
            obj_meta['brim_type']='painted'
        objects.append({'id':obj_id,'meta':obj_meta,'parts':part_defs,'instances':[]})
        # instances
        for ii in range(n_inst):
            plate=(oi % n_plates)+1
            angle=[rng.uniform(-math.pi,math.pi) for _ in range(3)] if 'transforms' in feature['cats'] else [0,0,0]
            scale=[rng.choice([0.7,0.85,1.0,1.2]),rng.choice([0.7,0.9,1.0,1.15]),rng.choice([0.7,0.9,1.0,1.1])] if 'transforms' in feature['cats'] else [1,1,1]
            mirror=-1 if ('transforms' in feature['cats'] and rng.random()<0.35) else 1
            # distinct grid slot per plate avoids overlapping object paths
            slot=slot_counters[plate]; slot_counters[plate]+=1
            cols=math.ceil(math.sqrt(n_plates))
            pidx=plate-1; prow=pidx//cols; pcol=pidx%cols
            if by_object:
                tx=pcol*bed_w*1.2 + min(xs) + (40 if slot%2==0 else max(0, bed_w-40))
                ty=-prow*bed_h*1.2 + cy
            else:
                tx=pcol*bed_w*1.2 + cx + ((slot%4)-1.5)*45
                ty=-prow*bed_h*1.2 + cy + ((slot//4)-1)*45
            rot_scale=matrix_mul(mat_rot(*angle), mat_scale(scale[0]*mirror,scale[1],scale[2]))
            min_z=min((rot_scale[0][2]*vx+rot_scale[1][2]*vy+rot_scale[2][2]*vz) for vx,vy,vz in verts)
            rotated=abs(angle[0])>1e-9 or abs(angle[1])>1e-9
            sink=1.0 if rotated else (0.5 if ('below_bed' in feature['cats'] and rng.random()<0.5) else 0.0)
            tz=-min_z - sink
            m=matrix_mul(mat_translate(tx,ty,tz), rot_scale)
            inst={'id':ii,'plate':plate,'transform':mat_12(m),'identify':identify}
            identify+=1
            objects[-1]['instances'].append(inst)
        obj_id+=2
    # distribute instances so every plate has at least one if possible
    all_inst=[]
    for oi,o in enumerate(objects):
        for inst in o['instances']:
            all_inst.append((oi,inst))
    plate_instances={p: [] for p in range(1,n_plates+1)}
    for oi,inst in all_inst:
        plate_instances[inst['plate']].append((objects[oi]['id'],inst))
    # plate XML
    plate_xml=[]
    for p in range(1,n_plates+1):
        meta={'plater_id':str(p),'plater_name':f'plate{p}','locked':'false','filament_map_mode':'Auto For Flush','gcode_file':''}
        if 'plate_options' in feature['cats']:
            if rng.random()<0.7: meta['bed_type']=rng.choice(['Cool Plate','High Temp Plate','Textured PEI Plate'])
            meta['print_sequence']='by object' if by_object else 'by layer'
            if rng.random()<0.4: meta['first_layer_print_sequence']=' '.join(str(x) for x in rng.sample(range(1,n_fil+1),n_fil))
            if 'spiral' in feature['cats'] and len(plate_instances[p])==1:
                meta['spiral_mode']='true'
                meta['print_sequence']='by object'
        if 'spiral' in feature['cats'] and len(plate_instances[p])==1:
            meta['spiral_mode']='true'
            meta['print_sequence']='by object'
        if 'first_layer_order' in feature['cats']:
            meta['first_layer_print_sequence']=' '.join(str(x) for x in rng.sample(range(1,n_fil+1),n_fil))
        body=''.join(f'    <metadata key="{escape(k)}" value="{escape(v)}"/>\n' for k,v in meta.items())
        for objid,inst in plate_instances[p]:
            body+=f'    <model_instance>\n      <metadata key="object_id" value="{objid}"/>\n      <metadata key="instance_id" value="{inst["id"]}"/>\n      <metadata key="identify_id" value="{inst["identify"]}"/>\n    </model_instance>\n'
        plate_xml.append(f'  <plate>\n{body}  </plate>\n')
    # object model main
    resources=''; build=''
    for o in objects:
        comps=''
        for part in o['parts']:
            comps+=f'    <component p:path="/3D/Objects/obj_{objects.index(o)}_part_{part["id"]}.model" objectid="{part["id"]}" p:UUID="{uid(0x20000, part["id"])}" transform="{mat_12([[float(x) for x in part["matrix"].split()[i*4:(i+1)*4]] for i in range(4)])}"/>\n'
        resources+=f'  <object id="{o["id"]}" p:UUID="{uid(0x30000, o["id"])}" type="model">\n   <components>\n{comps}   </components>\n  </object>\n'
        for inst in o['instances']:
            build+=f'  <item objectid="{o["id"]}" p:UUID="{uid(0x40000, inst["identify"])}" transform="{inst["transform"]}" printable="1" auto_drop="1"/>\n'
    main_model=xml_header()+f'<model unit="millimeter" xml:lang="en-US" {NS}>\n <metadata name="Application">BambuStudio-02.06.00.51</metadata>\n <metadata name="OrcaSlicer">2.4.2</metadata>\n <metadata name="BambuStudio:3mfVersion">1</metadata>\n <resources>\n{resources} </resources>\n <build p:UUID="2c7c17d8-22b5-4d84-8835-1976022ea369">\n{build} </build>\n</model>\n'
    rel_xml=xml_header()+'<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">\n'+''.join(f' <Relationship Target="{escape(p)}" Id="rel-{i+1}" Type="http://schemas.microsoft.com/3dmanufacturing/2013/01/3dmodel"/>\n' for i,p in enumerate(rels))+'</Relationships>\n'
    # model_settings
    obj_xml=''
    for o in objects:
        meta=''.join(f'    <metadata key="{escape(k)}" value="{escape(v)}"/>\n' for k,v in o['meta'].items())
        parts=''
        for part in o['parts']:
            pm=''.join(f'      <metadata key="{escape(k)}" value="{escape(v)}"/>\n' for k,v in {
                'name':part['name'],'matrix':part['matrix'],
                'source_file':part['name']+'.stl','source_object_id':'0','source_volume_id':'0',
                'source_offset_x':'0','source_offset_y':'0','source_offset_z':'0'}.items())
            if 'object_settings' in feature['cats'] and part['subtype']=='normal_part':
                for key in rng.sample(object_keys, min(len(object_keys), rng.randint(0,3))):
                    val=gen_setting_value(opts,key,rng,n_fil)
                    if val is not None: pm+=f'      <metadata key="{escape(key)}" value="{escape(val)}"/>\n'
            if 'filament_assign' in feature['cats']:
                pm+=f'      <metadata key="extruder" value="{rng.randint(1,n_fil)}"/>\n'
            if part['mesh_stat']:
                pm+='      <mesh_stat edges_fixed="0" degenerate_facets="0" facets_removed="0" facets_reversed="0" backwards_edges="0"/>\n'
            parts+=f'    <part id="{part["id"]}" subtype="{part["subtype"]}">\n{pm}    </part>\n'
        obj_xml+=f'  <object id="{o["id"]}">\n{meta}{parts}  </object>\n'
    model_settings=xml_header()+'<config>\n'+obj_xml+''.join(plate_xml)+'  <assemble>\n  </assemble>\n</config>\n'
    # extra feature files
    extra={}
    if 'height_ranges' in feature['cats']:
        oid=rng.randint(1,n_obj); zmin=rng.uniform(0.2,2); zmax=zmin+rng.uniform(1,4)
        extra['Metadata/layer_config_ranges.xml']=xml_header()+f'<objects><object id="{oid}"><range min_z="{fmt(zmin)}" max_z="{fmt(zmax)}"><option opt_key="layer_height">{rng.choice(["0.12","0.16","0.2"])}</option><option opt_key="sparse_infill_density">{rng.choice(["15%","25%","40%"])}</option></range></object></objects>'
    if 'variable_layer' in feature['cats']:
        extra['Metadata/layer_heights_profile.txt']=''.join(f'object_id={i}|0;0.2;0.2;0.2;0.4;0.2\n' for i in range(1,n_obj+1))
    if 'brim_ears' in feature['cats']:
        extra['Metadata/brim_ear_points.txt']=f'brim_points_format_version=0\nobject_id=1|-5.0 -5.0 -7.5 5.0\n'
    if 'custom_gcode' in feature['cats']:
        layers=[]
        if rng.random()<0.7: layers.append('<layer top_z="1.0" type="0" extruder="1" color="#F2754E" extra="" gcode=""/>')
        if rng.random()<0.7: layers.append('<layer top_z="2.0" type="1" extruder="1" color="" extra="" gcode="M601"/>')
        if layers:
            extra['Metadata/custom_gcode_per_layer.xml']=xml_header()+'<custom_gcodes_per_layer><plate><plate_info id="1"/>'+''.join(layers)+'<mode value="SingleExtruder"/></plate></custom_gcodes_per_layer>'
    # base skeleton files from floor
    zfloor=zipfile.ZipFile(REPO/'tests/parity/placeholder-rounding-results/floor.3mf')
    skeleton={n:zfloor.read(n) for n in ['[Content_Types].xml','_rels/.rels','Metadata/slice_info.config','Metadata/filament_sequence.json'] if n in zfloor.namelist()}
    out=OUT/feature['filename']
    with zipfile.ZipFile(out,'w',zipfile.ZIP_DEFLATED) as z:
        for n,b in skeleton.items(): z.writestr(n,b)
        z.writestr('3D/3dmodel.model', main_model)
        z.writestr('3D/_rels/3dmodel.model.rels', rel_xml)
        for n,b in model_files.items(): z.writestr(n,b)
        z.writestr('Metadata/model_settings.config', model_settings)
        z.writestr('Metadata/project_settings.config', json.dumps(settings,indent=1))
        for n,b in extra.items(): z.writestr(n,b)
    return out

def gen_setting_value(opts, key, rng, n_fil):
    o=opts.get(key)
    if not o: return None
    kind=o['kind']
    if key in ('extruder','wall_filament','sparse_infill_filament','solid_infill_filament','support_filament','support_interface_filament','outer_wall_filament','inner_wall_filament','top_surface_filament','bottom_surface_filament'):
        return str(rng.randint(1,n_fil))
    if key=='layer_height': return rng.choice(['0.12','0.16','0.2','0.24'])
    if 'line_width' in key: return rng.choice(['0.3','0.35','0.4'])
    if key=='initial_layer_print_height': return rng.choice(['0.15','0.2','0.25'])
    if kind in ('Bool','Bools','BoolsNullable'):
        return rng.choice(['0','1'])
    if kind in ('Enum','Enums','EnumsNullable'):
        if o['enum']: return rng.choice(o['enum'])
        return None
    if kind in ('Int','Ints','IntsNullable'):
        lo=0 if o['min'] is None else int(round(o['min']))
        hi=(lo+5) if o['max'] is None else int(round(o['max']))
        if key=='wall_loops': lo,hi=1,4
        if key=='top_shell_layers' or key=='bottom_shell_layers': lo,hi=0,4
        return str(rng.randint(lo,max(lo,min(hi,lo+5))))
    if kind in ('Float','Floats','FloatsNullable','Percent','Percents','PercentsNullable','FloatOrPercent','FloatsOrPercents'):
        lo=o['min']; hi=o['max']
        if lo is None and hi is None:
            base=o.get('default','0')
            try: base=float(str(base).rstrip('%'))
            except: base=0.0
            v=base*rng.choice([0.8,1.0,1.2]) if base!=0 else rng.choice([0.0,1.0,2.0])
        else:
            lo=0.0 if lo is None else float(lo)
            hi=(lo+10.0) if hi is None else float(hi)
            v=lo+(hi-lo)*rng.random()
        if kind in ('Percent','Percents','PercentsNullable'):
            return f"{v:.3f}%"
        if kind in ('FloatOrPercent','FloatsOrPercents'):
            return f"{v:.3f}%" if rng.random()<0.5 else f"{v:.3f}"
        return f"{v:.3f}".rstrip('0').rstrip('.') or '0'
    return None

def find_base_projects():
    wanted={'Creality Ender-3','Bambu Lab X1 Carbon','Bambu Lab H2D','Voron 2.4 250','Prusa MK4','Snapmaker U1'}
    found={}
    for p in sorted((REPO/'tests/parity').glob('**/*.3mf')):
        try:
            z=zipfile.ZipFile(p)
            if 'Metadata/project_settings.config' not in z.namelist(): continue
            c=json.loads(z.read('Metadata/project_settings.config'))
            model=c.get('printer_model')
            if model in wanted and model not in found:
                found[model]=(p,c)
                if len(found)==len(wanted): break
        except Exception: pass
    return found

def main():
    rng=random.Random(SEED)
    opts=parse_options()
    keys=[k for k in option_keys() if k in opts and k not in ('spiral_mode','print_sequence')]
    bases=find_base_projects()
    if len(bases)<6:
        raise SystemExit(f"missing base printers: {sorted(set(['Creality Ender-3','Bambu Lab X1 Carbon','Bambu Lab H2D','Voron 2.4 250','Prusa MK4','Snapmaker U1'])-set(bases))}")
    printers=['Creality Ender-3','Bambu Lab X1 Carbon','Bambu Lab H2D','Voron 2.4 250','Prusa MK4','Snapmaker U1']
    geom_pool=['cube','prism','open','inverted','cube10','cube20','tetra','overhang','hole']
    manifest=[]
    cats_pool=['transforms','below_bed','parts','object_settings','height_ranges','variable_layer','painting','brim_ears','filament_assign','plate_options','spiral','first_layer_order','custom_gcode']
    n=0; tries=0
    while n<COUNT and tries<100000:
        tries+=1
        cats=set(c for c in cats_pool if rng.random()<0.34)
        if 'spiral' in cats:
            if n < 2: continue
            cats = {'spiral'} | (cats & {'plate_options','first_layer_order','custom_gcode'})
            for extra in ['plate_options','first_layer_order','custom_gcode']:
                if n < 26 and len(cats) < 3: cats.add(extra)
        if n < 2 and 'spiral' in cats: continue
        need_three = n < 26
        if need_three and len(cats)<3: continue
        if not need_three and len(cats)>=3: continue
        by_object = ('plate_options' in cats and 'spiral' not in cats and rng.random()<0.45)
        objects=rng.randint(1,4); plates=rng.randint(1,3)
        if by_object:
            objects=min(objects,2); plates=min(plates,2)
        geometry=[rng.choice(geom_pool) for _ in range(4)]
        if n < 2:
            geometry[0]='thin_wall'
        elif 'spiral' in cats:
            geometry[0]=rng.choice(['cube','prism'])
        if 'transforms' in cats and geometry[0] in ('open','inverted'):
            geometry[0]=rng.choice(['cube','prism','cube10','tetra','overhang','hole'])
        feature={
            'seed':SEED,'index':n+1,
            'filename':f'project_{SEED}_{n+1:03d}.3mf',
            'printer':rng.choice(printers),
            'filaments':1 if 'spiral' in cats else rng.randint(1,4),
            'objects':objects,
            'plates':plates,
            'cats':sorted(cats),
            'geometry':geometry,
            'painting':'painting' in cats,
            'brim_ears':'brim_ears' in cats,
            'spiral':'spiral' in cats,
            'by_object':by_object,
        }
        base_path,base_cfg=bases[feature['printer']]
        out=build_3mf(rng,opts,keys,base_cfg,feature['printer'],feature)
        manifest.append(feature)
        print('wrote',out.name,feature['printer'],'objects',feature['objects'],'plates',feature['plates'],'filaments',feature['filaments'],'cats',feature['cats'])
        n+=1
    (OUT/f'manifest_{SEED}.json').write_text(json.dumps({'seed':SEED,'projects':manifest},indent=2))

if __name__=='__main__':
    main()
