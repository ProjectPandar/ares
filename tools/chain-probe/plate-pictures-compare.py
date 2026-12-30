import zipfile,zlib,struct,re,sys,os
def png_decode(data):
    assert data[:8]==b'\x89PNG\r\n\x1a\n'
    pos=8; idat=b''; w=h=ct=bd=None
    while pos<len(data):
        n=struct.unpack('>I',data[pos:pos+4])[0]; tag=data[pos+4:pos+8]; chunk=data[pos+8:pos+8+n]; pos+=12+n
        if tag==b'IHDR':
            w,h,bd,ct,_,_,inter=struct.unpack('>IIBBBBB',chunk); assert bd==8 and inter==0
        elif tag==b'IDAT': idat+=chunk
        elif tag==b'IEND': break
    bpp={2:3,6:4,0:1,4:2}[ct]
    raw=zlib.decompress(idat); stride=w*bpp; out=bytearray(); prev=bytearray(stride); p=0
    for y in range(h):
        f=raw[p]; p+=1; row=bytearray(raw[p:p+stride]); p+=stride
        for x in range(stride):
            a=row[x-bpp] if x>=bpp else 0; b=prev[x]; c=prev[x-bpp] if x>=bpp else 0
            if f==1: row[x]=(row[x]+a)&255
            elif f==2: row[x]=(row[x]+b)&255
            elif f==3: row[x]=(row[x]+((a+b)//2))&255
            elif f==4:
                pp=a+b-c; pa=abs(pp-a); pb=abs(pp-b); pc=abs(pp-c)
                pr=a if pa<=pb and pa<=pc else (b if pb<=pc else c)
                row[x]=(row[x]+pr)&255
        out+=row; prev=row
    if bpp==3: # expand to rgba
        rgba=bytearray()
        for i in range(0,len(out),3): rgba+=out[i:i+3]+b'\xff'
        out=rgba
    return w,h,ct,bytes(out)
def picture_names(z):
    names=[n for n in z.namelist() if re.match(r'Metadata/(plate_\d+(_small)?|plate_no_light_\d+|top_\d+|pick_\d+)\.png$',n)]
    return names
def entries(z):
    res={}
    for name in ['[Content_Types].xml','_rels/.rels','Metadata/model_settings.config']:
        if name in z.namelist():
            t=z.read(name).decode('utf-8','replace')
            if name=='[Content_Types].xml': res[name]=sorted(set(re.findall(r'<[^>]*(?:plate|pick|top|png)[^>]*>',t)))
            elif name=='_rels/.rels': res[name]=sorted(set(re.findall(r'<Relationship[^>]*(?:plate|pick|top|png)[^>]*/>',t)))
            else: res[name]=[l.strip() for l in t.splitlines() if re.search(r'plate_\d+\.png|plate_no_light|pick_|top_|thumbnail_file|no_light_thumbnail_file|top_file|pick_file',l)]
    return res
rows=[]
for proj in ['a-one-color','b-painted','c-edge','d-two-plates']:
    nat=zipfile.ZipFile(f'../../ares-evidence/worker44/todo672-native-window/{proj}/saved-by-orca-2.5.5.3mf')
    ours=zipfile.ZipFile(f'../../ares-evidence/worker44/todo672-native-window/ares/{proj}.3mf')
    nn=picture_names(nat); on=picture_names(ours)
    rows.append((proj,'members',nn==on,','.join(n.split('/')[-1] for n in nn),','.join(n.split('/')[-1] for n in on)))
    for name in sorted(set(nn)|set(on)):
        if name not in nat.namelist() or name not in ours.namelist():
            rows.append((proj,name,'MISSING',name in nat.namelist(),name in ours.namelist())); continue
        wn,hn,ctn,pn=png_decode(nat.read(name)); wo,ho,cto,po=png_decode(ours.read(name))
        if 'pick_' in name:
            sn=set(tuple(pn[i:i+3]) for i in range(0,len(pn),4) if pn[i+3]>0)
            so=set(tuple(po[i:i+3]) for i in range(0,len(po),4) if po[i+3]>0)
            diff=sum(1 for i in range(0,min(len(pn),len(po)),4) if pn[i:i+4]!=po[i:i+4])
            rows.append((proj,name,'pick',f'{wn}x{hn} ct{ctn}',f'{wo}x{ho} ct{cto}',f'colors_eq={sn==so} n={len(sn)}/{len(so)} diff_px={diff}'))
        else:
            diff=0; maxd=0; out_same=True
            for i in range(0,min(len(pn),len(po)),4):
                a=pn[i:i+4]; b=po[i:i+4]
                if a!=b: diff+=1
                maxd=max(maxd,max(abs(x-y) for x,y in zip(a,b)))
                if (a[3]>0)!=(b[3]>0): out_same=False
            rows.append((proj,name,'img',f'{wn}x{hn} ct{ctn}',f'{wo}x{ho} ct{cto}',f'diff_px={diff} max_ch={maxd} outline_same={out_same}'))
    en=entries(nat); eo=entries(ours)
    for key in en:
        rows.append((proj,key,'entries',en[key]==eo.get(key),str(en[key]),str(eo.get(key))))
for r in rows: print('\t'.join(str(x) for x in r))
