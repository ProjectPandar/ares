#!/usr/bin/env python3
import pathlib, sys
src = pathlib.Path(sys.argv[1]).read_text()
def block(marker):
    start = src.index(marker); brace = src.index('{', start); depth = 0; j = brace; quote=None; line=False; blockc=False
    while j < len(src):
        c=src[j]; n=src[j+1] if j+1<len(src) else ''
        if line:
            if c=='\n': line=False
        elif blockc:
            if c=='*' and n=='/': blockc=False; j+=1
        elif quote:
            if c=='\\': j+=1
            elif c==quote: quote=None
        elif c=='/' and n=='/': line=True; j+=1
        elif c=='/' and n=='*': blockc=True; j+=1
        elif c in '"\'': quote=c
        elif c=='{': depth+=1
        elif c=='}':
            depth-=1
            if depth==0: return src[start:j+1]
        j+=1
    raise RuntimeError(marker)
print(block('static float my_stof('))
print(block('wxArrayString CreatePrinterPresetDialog::printer_preset_sort_with_nozzle_diameter('))
